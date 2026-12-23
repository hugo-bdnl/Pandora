//! Une tranche de production du fil de simulation, et la cadence de présentation.
//!
//! Aucune lecture d'horloge ici : l'heure murale et le monde passent par [`PacedWorld`], que les tests simulent.

use std::time::Duration;

use pandora_sim::runner::LEAD_S;

use super::{MAX_LEAD_S, SLICE_MAX_S, reached_range_end};
use crate::time::{RANGE_MAX_TDB_S, SimClock};

/// Ce qu'une tranche de production lit et écrit : le monde, l'horloge de l'hôte et la publication.
pub(super) trait PacedWorld {
    fn wall_s(&self) -> f64;
    fn clock(&self) -> SimClock;
    fn set_clock(&mut self, clock: SimClock);
    fn time_tdb_s(&self) -> f64;
    /// Un événement du journal attend-il à l'instant du monde ou avant ?
    fn event_due(&self) -> bool;
    fn earliest_readable_tdb_s(&self) -> Option<f64>;
    /// Plus petite fenêtre de sortie dense des régions (`RegionPropagator::sweep_window_s`), s ; `None` : sans borne.
    fn sweep_window_s(&self) -> Option<f64>;
    /// Avance le monde à `t_tdb_s` ; faux : l'avance a échoué (signalé par l'implémentation).
    fn advance(&mut self, t_tdb_s: f64) -> bool;
    /// Publie la vue du journal et la vue de publication.
    fn publish(&mut self);
    /// Annonce ce que la dernière avance a appliqué.
    fn announce(&mut self);
    /// Une avance a échoué : plus rien ne se produit.
    fn halted(&self) -> bool;
}

/// Comment le fil de simulation attend quand il n'a rien à produire.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Wait {
    /// `thread::sleep` : précis, mais un ordre n'est lu qu'au réveil.
    Nap(Duration),
    /// `recv_timeout` : un ordre réveille aussitôt, mais l'échéance peut déborder d'une période du système.
    Command(Duration),
}

/// Instant à échantillonner pour une demande d'image (`pandora-sampler`, D95). La demande est lue une image plus tôt et
/// la vue plus tard : après un bond (synchronisation dure, ADR-0022), la demande peut précéder le premier instant
/// lisible de la vue. Si la date présentée l'a déjà atteint, c'est elle qu'on échantillonne : montrer l'instant du monde
/// serait suivi d'un recul à l'image d'après.
pub(super) fn sampled_tdb_s(
    requested_tdb_s: f64,
    now_tdb_s: f64,
    earliest_readable_tdb_s: Option<f64>,
) -> f64 {
    match earliest_readable_tdb_s {
        Some(earliest) if requested_tdb_s < earliest && now_tdb_s >= earliest => now_tdb_s,
        _ => requested_tdb_s,
    }
}

/// Ce qu'une commande de l'hôte a changé pour la vitesse mesurée.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Change {
    /// Facteur demandé changé.
    Warp,
    /// Nouvelle ligne du temps (saut, retour arrière, import, chargement).
    Timeline,
    Other,
}

/// Avance maximale du monde sur la date présentée, en fraction de la fenêtre relisible (3 blocs de `dt_max`). Une
/// demi-fenêtre vaut 1,5 bloc : au-dessus d'un bloc (le temps présenté a de quoi avancer pendant que le suivant se
/// calcule) et sous les 2 blocs toujours relisibles derrière le monde (il reste un demi-bloc pour l'image demandée
/// avant la publication). Le plafond `MAX_LEAD_S` (32 j) l'emporte : à `dt_max` = 32 j il ne laisse qu'UN bloc
/// d'avance (le produit, avec Mercure, a `dt_max` <= 16 j : 24 j d'avance au plus).
const LEAD_FRACTION_OF_WINDOW: f64 = 0.5;
/// Tranche de production, en fraction de l'avance. Bornée par le haut : la partie déjà calculée d'un bloc doit être
/// publiée avant que le bloc suivant ne commence, sinon le temps présenté n'a pas de quoi avancer pendant son calcul.
/// Bornée par le bas (on attend d'avoir une tranche entière à faire) : quelques publications par bloc, pas davantage.
const SLICE_FRACTION_OF_LEAD: f64 = 0.25;
/// Réserve (monde - présent), en fraction de l'avance, sous laquelle le temps présenté ralentit en proportion. Avec
/// une avance de 1,5 bloc, trois quarts valent 1,125 bloc : le temps présenté ne peut pas épuiser la réserve pendant
/// le calcul d'un bloc tant que le débit estimé ne dépasse pas le débit réel de plus de 12 %. (Avance plafonnée à un
/// bloc : 0,75 bloc, suffisant seulement si le calcul a 33 % de marge sur la demande.) La réserve ordinaire avant un
/// calcul est `1 - SLICE_FRACTION_OF_LEAD`, la même valeur : aucun ralentissement quand le calcul suit.
const FULL_SPEED_BUFFER_FRACTION: f64 = 0.75;
/// Blocs de `dt_max` que couvre la fenêtre relisible (`TestMassConfig::retained_spans`).
const BLOCKS_PER_WINDOW: f64 = 3.0;
/// En retard, plus petite tranche faite, en fraction de la tranche : sans cela le monde dort en butant sur l'avance,
/// juste au point d'équilibre, et ce sommeil est du calcul perdu.
const LATE_SMALLEST_SLICE_FRACTION: f64 = 0.25;
/// Mémoire de la moyenne du débit, en fenêtres relisibles de temps SIMULÉ (12 blocs). Le calcul se paie par bloc
/// entier : une moyenne plus courte qu'un bloc ne verrait que la tranche qui le paie (débit sous-estimé, et le
/// ralentissement s'entretiendrait), et l'oscillation restante vaut au plus un bloc sur 12.
const RATE_MEMORY_WINDOWS: f64 = 4.0;
/// Une tranche est anormale quand son temps de calcul dépasse de moitié le plus cher compté récemment (ce repère ne
/// descend pas sous [`COUNTED_COST_FLOOR_S`]). La première anormale compte comme le repère : un à-coup (mise en veille,
/// système chargé) isolé n'est pas un coût de calcul et ne change rien. Si le bloc suivant l'est aussi, le calcul est
/// devenu plus lent : chaque anormale compte alors jusqu'au double du repère, qui le rejoint en quelques blocs.
const UNUSUAL_COST_RATIO: f64 = 1.5;
const COUNTED_COST_GROWTH: f64 = 2.0;
/// Plancher du repère : un bloc de la scène serrée.
const COUNTED_COST_FLOOR_S: f64 = 0.015;
/// Plafond de la toute première tranche, sans rien à quoi la comparer : au-dessus d'un bloc lent (0,8 s en scène de
/// charge).
const FIRST_COUNTED_COST_S: f64 = 1.0;
/// Le temps présenté peut dépasser de 15 % le débit estimé quand la réserve déborde : sans cela le monde, en avance,
/// attendrait et ce temps de calcul serait perdu. Au plus haut de l'avance (1,5 bloc), 1,15 fois le débit consomme
/// moins que la réserve pendant un bloc.
const LARGEST_FILL: f64 = 1.15;
/// Constante de temps (réelle) de la vitesse présentée affichée.
const SHOWN_SPEED_MEMORY_S: f64 = 0.5;
/// Poids (réel) de l'estimation de départ de la vitesse présentée, avant toute mesure.
const SHOWN_SPEED_PRIOR_S: f64 = 0.05;
/// Vitesse présentée, en fraction de la demande, à partir de laquelle la demande est tenue.
const KEPT_FRACTION: f64 = 0.99;
/// Attente en retard : courte, le prochain bloc est dû.
const LATE_NAP: Duration = Duration::from_micros(200);
/// Attente la plus longue en `thread::sleep` : un ordre envoyé pendant elle est lu à son terme.
const LONGEST_NAP: Duration = Duration::from_millis(1);
/// Débordement possible de `recv_timeout` : une période de l'horloge système (15,6 ms sous Windows ; 15,1 ms mesurées
/// pour 1 ms demandée).
const RECV_SLACK_S: f64 = 0.016;
/// Attente à l'arrêt (pause, erreur) : un ordre réveille aussitôt.
const AT_REST: Duration = Duration::from_millis(1);
/// Plus longue attente d'une échéance lointaine.
const LONGEST_IDLE_S: f64 = 0.1;

/// Cadence de présentation : le débit que le calcul tient, mesuré sur le seul temps passé à produire (une attente ne le
/// fait pas baisser, donc le ralentissement ne s'entretient pas lui-même), et la vitesse effectivement présentée.
#[derive(Debug, Default)]
pub(super) struct Pacer {
    /// Temps simulé produit et temps de calcul, avec le même oubli en temps simulé. Jamais remis à zéro : après un
    /// saut ou un changement de vitesse, l'ancienne estimation reste la borne prudente tant qu'aucun bloc n'est payé.
    sim_s: f64,
    busy_s: f64,
    /// Plus cher coût compté récemment, même oubli.
    peak_cost_s: f64,
    /// La dernière tranche coûteuse était anormale.
    unusual: bool,
    /// Temps présenté et temps réel, avec le même oubli en temps réel.
    shown_sim_s: f64,
    shown_wall_s: f64,
    /// Dernière lecture (heure, date présentée) ; `None` après un ordre ou un bond, qui ne sont pas du mouvement.
    last_shown: Option<(f64, f64)>,
}

impl Pacer {
    fn production_s_per_s(&self) -> Option<f64> {
        (self.busy_s > 0.0).then(|| self.sim_s / self.busy_s)
    }

    fn record(&mut self, sim_s: f64, busy_s: f64, window_s: Option<f64>) {
        let memory_s = window_s.unwrap_or(MAX_LEAD_S) * RATE_MEMORY_WINDOWS;
        // Oubli linéaire borné : sert la présentation seule, sans transcendante (D3).
        let keep = memory_s / (memory_s + sim_s.max(0.0));
        let counted_s = self.counted_cost_s(busy_s);
        self.peak_cost_s = (self.peak_cost_s * keep).max(counted_s);
        self.sim_s = self.sim_s * keep + sim_s;
        self.busy_s = self.busy_s * keep + counted_s;
    }

    /// Temps de calcul que la tranche compte dans l'estimation (voir [`UNUSUAL_COST_RATIO`]).
    fn counted_cost_s(&mut self, busy_s: f64) -> f64 {
        if self.busy_s <= 0.0 {
            return busy_s.min(FIRST_COUNTED_COST_S);
        }
        let usual_s = self.peak_cost_s.max(COUNTED_COST_FLOOR_S);
        if busy_s > usual_s * UNUSUAL_COST_RATIO {
            let cap_s = if self.unusual {
                usual_s * COUNTED_COST_GROWTH
            } else {
                usual_s
            };
            self.unusual = true;
            return busy_s.min(cap_s);
        }
        // Les tranches gratuites (partie déjà calculée d'un bloc) ne disent rien du coût d'un bloc.
        if busy_s > usual_s / COUNTED_COST_GROWTH {
            self.unusual = false;
        }
        busy_s
    }

    /// Vrai si l'estimation du calcul est sous `warp` : elle bride alors le temps présenté.
    fn is_late(&self, warp_s_per_s: f64) -> bool {
        self.production_s_per_s()
            .is_some_and(|rate| rate < warp_s_per_s)
    }

    /// Vitesse présentée à afficher, après avoir compté le mouvement depuis la dernière lecture.
    fn shown_speed(&mut self, wall_s: f64, present_tdb_s: f64, warp: f64) -> f64 {
        if self.shown_wall_s <= 0.0 {
            let prior = self.production_s_per_s().unwrap_or(warp).min(warp);
            self.shown_sim_s = prior * SHOWN_SPEED_PRIOR_S;
            self.shown_wall_s = SHOWN_SPEED_PRIOR_S;
        }
        if let Some((then_s, was_tdb_s)) = self.last_shown {
            let mut wall = (wall_s - then_s).max(0.0);
            let mut sim = (present_tdb_s - was_tdb_s).max(0.0);
            // Un long intervalle pèse au plus une mémoire : il ne masque pas ce qui suit.
            if wall > SHOWN_SPEED_MEMORY_S {
                sim *= SHOWN_SPEED_MEMORY_S / wall;
                wall = SHOWN_SPEED_MEMORY_S;
            }
            let keep = SHOWN_SPEED_MEMORY_S / (SHOWN_SPEED_MEMORY_S + wall);
            self.shown_sim_s = self.shown_sim_s * keep + sim;
            self.shown_wall_s = self.shown_wall_s * keep + wall;
        }
        self.last_shown = Some((wall_s, present_tdb_s));
        let speed = self.shown_sim_s / self.shown_wall_s;
        if speed >= KEPT_FRACTION * warp {
            warp
        } else {
            speed
        }
    }

    /// Avance visée du monde sur la date présentée, s.
    fn lead_s(clock: SimClock, window_s: Option<f64>) -> f64 {
        if clock.is_paused() {
            return 0.0;
        }
        let lead = (clock.warp_s_per_s() * LEAD_S).min(MAX_LEAD_S);
        window_s.map_or(lead, |w| lead.min(w * LEAD_FRACTION_OF_WINDOW))
    }

    /// Longueur d'une tranche pour une avance `lead_s`.
    fn slice_s(lead_s: f64) -> f64 {
        if lead_s > 0.0 {
            (lead_s * SLICE_FRACTION_OF_LEAD).min(SLICE_MAX_S)
        } else {
            SLICE_MAX_S
        }
    }

    /// Fin de la tranche qui part de `from_tdb_s`, arrêtée à la frontière de bloc suivante : toute la partie déjà
    /// calculée d'un bloc est publiée avant que le suivant ne se calcule, donc la réserve est la même à chaque bloc et
    /// la vitesse n'oscille pas. Les frontières se lisent sur le premier instant lisible (le début d'un bloc retenu) ;
    /// juste après une synchronisation dure il n'en est pas une, et l'alignement revient en trois blocs.
    fn slice_end_tdb_s(
        from_tdb_s: f64,
        end_tdb_s: f64,
        earliest_tdb_s: Option<f64>,
        window_s: Option<f64>,
    ) -> f64 {
        let (Some(earliest), Some(window)) = (earliest_tdb_s, window_s) else {
            return end_tdb_s;
        };
        let block_s = window / BLOCKS_PER_WINDOW;
        // Le millième : un instant posé sur une frontière, à l'arrondi près, vise la suivante.
        let done = ((from_tdb_s - earliest) / block_s + 1.0e-3).floor();
        end_tdb_s.min(earliest + (done + 1.0) * block_s)
    }

    /// Comment attendre, rien n'étant à produire : jusqu'à ce que la prochaine tranche soit due.
    pub(super) fn wait(&self, io: &impl PacedWorld) -> Wait {
        let clock = io.clock();
        if io.halted() || clock.is_paused() {
            return Wait::Command(AT_REST);
        }
        if self.is_late(clock.warp_s_per_s()) {
            return Wait::Nap(LATE_NAP);
        }
        let lead_s = Self::lead_s(clock, io.sweep_window_s());
        let (present_tdb_s, _) = clock.bounded_target_tdb_s(io.wall_s());
        let missing_s = Self::slice_s(lead_s) - (present_tdb_s + lead_s - io.time_tdb_s());
        let due_s = missing_s / clock.rate_s_per_s().max(f64::MIN_POSITIVE);
        if due_s > RECV_SLACK_S + LONGEST_NAP.as_secs_f64() {
            // Loin de l'échéance : `recv_timeout`, qu'un ordre réveille aussitôt, sans pouvoir la dépasser.
            let timeout = (due_s - RECV_SLACK_S).min(LONGEST_IDLE_S);
            return Wait::Command(Duration::from_secs_f64(timeout));
        }
        Wait::Nap(
            Duration::try_from_secs_f64(due_s)
                .unwrap_or(LATE_NAP)
                .clamp(LATE_NAP, LONGEST_NAP),
        )
    }

    /// Repose l'horloge sur ce qui est produit et publié : vitesse tenue et plafond.
    fn pace(&mut self, io: &mut impl PacedWorld) {
        let clock = io.clock();
        let halted = io.halted();
        // En pause la date est figée : l'horloge n'est pas retouchée (un ordre refusé la laisse au bit près).
        if clock.is_paused() && !halted {
            return;
        }
        let wall_s = io.wall_s();
        let world_tdb_s = io.time_tdb_s();
        let warp = clock.warp_s_per_s();
        let production = self.production_s_per_s().unwrap_or(warp);
        let lead_s = Self::lead_s(clock, io.sweep_window_s());
        let (present_tdb_s, _) = clock.bounded_target_tdb_s(wall_s);
        // Au bout de la plage il n'y a plus rien à attendre : pas de ralentissement, la borne doit être atteinte.
        let fill = if world_tdb_s >= RANGE_MAX_TDB_S || lead_s <= 0.0 {
            1.0
        } else {
            ((world_tdb_s - present_tdb_s) / (lead_s * FULL_SPEED_BUFFER_FRACTION))
                .clamp(0.0, LARGEST_FILL)
        };
        let actual = if halted {
            0.0
        } else {
            self.shown_speed(wall_s, present_tdb_s, warp)
        };
        io.set_clock(clock.paced(wall_s, warp.min(production * fill), world_tdb_s, actual));
    }

    /// Bond en avant, jamais en arrière, quand la date présentée n'est plus lisible (anneau vidé par une synchronisation
    /// dure, ADR-0022 « Effets »). La date comparée est celle de MAINTENANT, et l'horloge est tenue sur l'instant
    /// d'arrivée jusqu'à la publication : une image demandée entre les deux ne peut pas dépasser l'ancienne vue.
    pub(super) fn catch_up_to_readable(&mut self, io: &mut impl PacedWorld) {
        let clock = io.clock();
        let wall_s = io.wall_s();
        let (present_tdb_s, _) = clock.bounded_target_tdb_s(wall_s);
        if let Some(earliest) = io.earliest_readable_tdb_s()
            && present_tdb_s < earliest
        {
            self.last_shown = None;
            io.set_clock(clock.jumped_to(wall_s, earliest).paced(
                wall_s,
                0.0,
                earliest,
                clock.actual_warp_s_per_s(),
            ));
        }
    }

    /// À la fin d'une commande, sur le monde publié.
    pub(super) fn settle(&mut self, io: &mut impl PacedWorld, change: Change) {
        // Autre vitesse demandée ou autre ligne du temps : la vitesse présentée se mesure à neuf.
        if change != Change::Other {
            self.shown_wall_s = 0.0;
        }
        self.last_shown = None;
        self.catch_up_to_readable(io);
        self.pace(io);
    }

    /// Une tranche de production si le monde est en retard sur l'horloge plus l'avance voulue. Rend vrai si une tranche a
    /// été calculée.
    pub(super) fn step(&mut self, io: &mut impl PacedWorld) -> bool {
        let clock = io.clock();
        let (present_tdb_s, _) = clock.bounded_target_tdb_s(io.wall_s());
        // CA-138 : horloge en marche, instant présenté à la borne ET monde arrivé à la borne : l'horloge est reposée sur la
        // borne et mise en pause, sur CE fil (aucune commande, donc jamais d'empilement avec un retour arrière ou un
        // chargement). Un monde en retard ou figé (`halted`) n'y arrive pas : la pause ne se déclenche jamais trop tôt.
        if !clock.is_paused() && reached_range_end(present_tdb_s, io.time_tdb_s()) {
            let wall_s = io.wall_s();
            io.set_clock(
                clock
                    .paused(wall_s, true)
                    .jumped_to(wall_s, RANGE_MAX_TDB_S),
            );
        }
        let lead_s = Self::lead_s(io.clock(), io.sweep_window_s());
        let target_tdb_s = (present_tdb_s + lead_s).min(RANGE_MAX_TDB_S);
        let before_tdb_s = io.time_tdb_s();
        let slice_s = Self::slice_s(lead_s);
        let smallest_s = if self.is_late(io.clock().warp_s_per_s()) {
            slice_s * LATE_SMALLEST_SLICE_FRACTION
        } else {
            slice_s
        };
        // En pause (avance nulle) ou au bout de la plage, la dernière tranche est faite quelle que soit sa longueur.
        let worth_it = lead_s <= 0.0
            || target_tdb_s - before_tdb_s >= smallest_s
            || target_tdb_s >= RANGE_MAX_TDB_S;
        // En pause sans avance (partie neuve, sautée ou chargée), un événement posé à la date présentée n'est ni rejoué ni
        // atteint par une avance : la tranche vide l'applique.
        let due = lead_s <= 0.0 && before_tdb_s == target_tdb_s && io.event_due();
        if !due && (before_tdb_s >= target_tdb_s || !worth_it) {
            return false;
        }
        let begun_s = io.wall_s();
        let end_tdb_s = Self::slice_end_tdb_s(
            before_tdb_s,
            target_tdb_s.min(before_tdb_s + slice_s),
            io.earliest_readable_tdb_s(),
            io.sweep_window_s(),
        );
        if !io.advance(end_tdb_s) {
            io.publish();
            self.pace(io);
            return true;
        }
        self.catch_up_to_readable(io);
        // La vue d'abord : une notice annoncée ne doit jamais précéder le statut ni l'état qu'elle décrit.
        io.publish();
        let window_s = io.sweep_window_s();
        self.record(
            io.time_tdb_s() - before_tdb_s,
            io.wall_s() - begun_s,
            window_s,
        );
        self.pace(io);
        io.announce();
        true
    }
}

#[cfg(test)]
#[path = "pacing_tests.rs"]
mod tests;
