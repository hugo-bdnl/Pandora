//! Région N-corps : massif `I` + masses-tests (lot P3 ; ADR-0009, ADR-0013 ; modele-dynamique.md règles du primaire).
//!
//! Le côté massif est un intégrateur `I` (corps 0 = étoile primaire, 1PN solaire) qui avance par pas NATURELS, jamais
//! coupés par la cible, les blocs ou les images : la trajectoire massive est donc la même avec ou sans masse-test et
//! quelle que soit la cadence des demandes (EF-03, ENF-08). Chaque pas accepté est copié dans l'anneau du
//! `TestMassPropagator`, qui avance les masses-tests par blocs de 32 j (ADR-0009). Pour valider un instant `t`, le
//! massif est produit jusqu'à la fin du bloc qui le contient (`TestMassPropagator::coverage_needed_tdb_s`).
//!
//! Convention des indices locaux : rang dans `RegionBuild::bodies` (le primaire est à l'indice 0). Les corps massifs
//! forment l'état de l'intégrateur dans l'ordre de `bodies` (le primaire d'abord), les masses-tests le jeu du
//! propagateur dans l'ordre de `bodies`. Une masse-test n'est jamais dans l'état massif.
//!
//! Construction : les états de `RegionBuild` sont à `grid_epoch_tdb_s` ; le massif est intégré jusqu'à `t0_tdb_s`
//! (dernier pas coupé à `t0`, EF-14), les masses-tests le sont sur les polynômes de ce même massif avec une coupe à
//! `t0`, puis la grille est ré-ancrée en `t0` (`T_a = T0`, ADR-0009 règle 2).
//!
//! État de reprise (ADR-0009 règle 7) : pris à l'état commun qui commence le bloc contenant l'instant courant ;
//! l'état massif est celui du début du pas qui le contient (un instantané de l'intégrateur est gardé avant chaque pas
//! de la fenêtre retenue). Restaurer puis rejouer reproduit les mêmes bits.
//!
//! Événements (lot P5a) : sur une masse-test, `apply` ajoute, retire ou remplace un état SANS couper les autres
//! masses-tests (indépendance, D5), ou change une propriété (magasin seul, aucun effet sur le propagateur). Un
//! événement qui modifie le champ massif est une synchronisation dure ([`NBodyRegion::hard_sync`]) : `apply` le
//! refuse, il passe par [`NBodyRegion::apply_massive`] (lot P5b, `nbody_massive.rs`, evenements-corps-massifs.md § 2).
//!
//! Contacts (lot P6c1, `nbody_contacts.rs`) : la production massive détecte le contact massif–massif et s'arrête à son
//! pas ; `occurrences_until` rend les survenues sans changer l'instant, `resolve_contact` les confirme à l'instant exact
//! (règle 5 d'ADR-0009, ADR-0023 points 1 à 3). Les conséquences (impact, fusion) sont celles du monde (lot P6c2).
//!
//! Limite de Roche (lot P6e2, `nbody_tidal.rs`) : la région tient la liste des entrées à rendre (paires massives et
//! masses-tests), relevée après chaque bloc validé, chaque coupe et chaque événement, et portée par le snapshot.

use std::collections::VecDeque;

use pandora_events::Change;
use pandora_model::{CategoryId, DynamicsRole, Fidelity, ModelId, StateVector};
use pandora_sim::constants::{
    CORRECTOR_MAX_ITERATIONS, CORRECTOR_THRESHOLD, ENCOUNTER_ETA, JULIAN_YEAR_S,
    STEP_SAFETY_FACTOR, TEST_MASS_DT_MAX_S, TEST_MASS_LEVEL_MAX,
};
use pandora_sim::integrator::step_natural;
use pandora_sim::{
    BodyState, Contact, ForceModel, Integrator, SimError, State, StepParams, TestMassConfig,
    TestMassField, TestMassPropagator, TestMassSet, earliest_contact,
};

use super::{
    ContactResolution, FieldReport, MassiveApplied, MassiveEdit, Occurrence, OccurrenceScan,
    PropagatorSnapshot, RegionPropagator, check_advance, check_finite_state, contact_props_of,
    hash_f64, hash_state, hash_u64, invalid,
};
use crate::error::WorldError;
use crate::world::RegionBuild;

#[path = "nbody_codec.rs"]
mod codec;
#[path = "nbody_contacts.rs"]
mod contacts;
#[path = "nbody_load_check.rs"]
mod load_check;
#[path = "nbody_massive.rs"]
mod massive;
#[path = "nbody_snapshot.rs"]
mod snapshot;
#[cfg(test)]
#[path = "nbody_tests.rs"]
mod tests;
#[path = "nbody_tidal.rs"]
mod tidal;

/// Identifiant de modèle publié dans `SelectedState::model` (badge « dérivé » des états calculés).
pub const MODEL_ID: &str = "ias15-nbody";

/// Paramètres de pas de production (masses-tests-pas-decouples.md § 2) pour une origine de grille donnée.
/// `dt_max_massive_s` est le plafond réel de l'IAS15 massif (une année julienne, jamais contraignant).
pub fn default_step_params(grid_origin_tdb_s: f64, epsilon: f64) -> StepParams {
    StepParams {
        dt_max_massive_s: JULIAN_YEAR_S,
        dt_max_test_mass_s: TEST_MASS_DT_MAX_S,
        epsilon,
        safety_factor: STEP_SAFETY_FACTOR,
        corrector_threshold: CORRECTOR_THRESHOLD,
        corrector_max_iterations: CORRECTOR_MAX_ITERATIONS,
        level_max: TEST_MASS_LEVEL_MAX,
        limiter_eta: ENCOUNTER_ETA,
        grid_origin_tdb_s,
    }
}

pub use snapshot::{NBodySnapshot, RebuildableIntegrator};

pub(crate) use codec::{CODEC, VERSION as CODEC_VERSION};

/// Décode un `NBodySnapshot<Ias15>` (codec "nbody-ias15", version déjà contrôlée par l'appelant).
pub(crate) fn decode_snapshot(
    r: &mut pandora_sim::codec::ByteReader<'_>,
) -> Result<Box<dyn PropagatorSnapshot>, SimError> {
    Ok(Box::new(NBodySnapshot::<pandora_sim::Ias15>::decode_ias15(
        r,
    )?))
}

/// Ce que désigne un indice local.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Local {
    /// Indice dans l'état de l'intégrateur massif.
    Massive(usize),
    /// Indice dans le jeu du propagateur de masses-tests.
    TestMass(usize),
}

/// Massif `I` + `TestMassPropagator` + `StepParams`.
pub struct NBodyRegion<I: Integrator> {
    massive: I,
    forces: ForceModel,
    time_tdb_s: f64,
    locals: Vec<Local>,
    /// Copie des constantes des corps massifs (modèle de l'état de l'intégrateur lors d'une resynchronisation).
    massive_template: Vec<BodyState>,
    /// Catégories à rôle de masse-test : seules admises par `AddObject` (lots P5 et P6 pour les autres).
    test_mass_categories: Vec<CategoryId>,
    propagator: TestMassPropagator,
    /// Instantané de l'intégrateur avant chaque pas dont le polynôme est dans l'anneau : `(début du pas, état)`.
    resume: VecDeque<(f64, I::Snapshot)>,
    /// Contact massif–massif le plus précoce du dernier pas produit qui en contient un, en indices de l'état massif
    /// (lot P6c1, ADR-0023 point 2) : la production s'arrête là. Effacé par toute coupe, `restore`, `apply_massive`.
    massive_contact: Option<Contact>,
    /// Entrées sous la limite de Roche d'instant >= instant de la région, à rendre au monde (lot P6e2,
    /// `nbody_tidal.rs`). Hors hachage : aucune trajectoire n'en dépend.
    tidal: Vec<tidal::PendingEntry>,
    /// Coût encore permis au rejeu de `restore`, en unités de [`replay_step_cost`] (`None` hors rejeu) : borne
    /// déterministe, sans horloge.
    replay_cost_left: Option<u64>,
}

/// Budget de coût du rejeu de `restore` pour un snapshot DÉCODÉ D'UN FICHIER (`NBodySnapshot::replay_budget`), en
/// unités d'évaluation de paire (voir [`replay_step_cost`]) ; un snapshot pris dans ce processus n'a pas de budget : un
/// retour arrière légitime ne doit jamais être refusé. Déterministe, sans horloge murale.
///
/// Le rejeu va du pas massif qui contient le début du bloc de masses-tests à la fin de ce bloc : au plus 32 j
/// (`TEST_MASS_DT_MAX_S`, les contrôles de `nbody_load_check.rs` l'exigent avant tout rejeu). Le nombre de pas de ce
/// rejeu n'est pas borné par le bloc mais par le pas de l'intégrateur, et le coût d'un pas croît avec le nombre de
/// corps : un budget en pas laissait 7 min à 300 corps massifs et des heures à 3 000 (revue U4, N2). Le budget est donc
/// `pas x coût d'un pas`, la somme sur les pas de [`replay_step_cost`] (N massifs).
///
/// Calibrage (mesuré, profil de test, poste chargé) :
/// - N du jeu complet du produit (démo `game demo --set full`, section `nbody-ias15` de
///   `data/saves/demo-meteor-moon.pandora-save`) : 14 corps massifs, soit 91 paires et un coût de pas de 301 ;
/// - au produit (`DEFAULT_EPS`) le massif du système solaire fait environ 0,8 pas/j (26 pas par bloc) ;
/// - le pire cas légitime est un corps massif léger sur une orbite rasante du corps le plus dense du produit : période
///   `sqrt(3 pi / (G rho))` = 84,4 min pour la Terre (5 514 kg/m3). `dt_max` reste alors à 32 j (un corps léger ne le
///   contraint pas) et l'IAS15 fait 35,9 pas par orbite (mesuré sur deux corps, eps 1e-9, limiteur ou non) : environ
///   19 500 pas par bloc de 32 j ;
/// - 15 000 000 unités / 301 = 49 834 pas à 14 corps : marge de 2,56 sur ces 19 500 pas (période rasante jusqu'à 33 min),
///   au-dessus du minimum de 2,5 exigé (test `n2_the_budget_keeps_a_margin_over_the_worst_legitimate_block`) ;
/// - durée d'un refus : le coût réel d'un pas est environ 0,17 µs par unité (mesures de `replay_step_cost`), soit 2,5 s
///   pour 15 000 000 unités ; 4,3 s sur le poste chargé de `f4` (50 000 pas de 85 µs à 14 corps, la même durée qu'avec
///   l'ancien budget de 50 000 pas), quel que soit N : 300 corps = 304 pas de 8,9 ms = 2,7 s, 2 corps = 480 000 pas de
///   6,6 µs = 3,2 s. Un budget plus large ferait dépasser les 10 s du chien de garde de U4f ;
/// - la marge de 2,5 vaut au N du produit : à N plus grand le même budget laisse moins de pas (30 corps : 27 700 pas, soit
///   1,4 fois le pire bloc).
///
/// `eps` du massif reste libre (`j3d` : 1e-20 est lu) : le pas croît comme eps^(1/7), ce rejeu coûte ~30 pas à 1e-9,
/// ~1 000 à 1e-20 et ~25 000 à 1e-30. Un fichier au-delà du budget est refusé (`sim-invalid`).
const RESTORE_REPLAY_MAX_PAIR_EVALS: u64 = 15_000_000;

/// Unités d'évaluation de paire que coûte un pas IAS15 de `n_bodies` corps massifs au rejeu : `n (n - 1) / 2` paires
/// du calcul des forces (les itérations du correcteur multiplient ce terme d'un facteur qui ne dépend pas de N) plus un
/// terme par corps (prédicteur, coefficients, polynôme copié dans l'anneau, instantané de reprise, recherche de contact).
/// Mesuré en temps par pas, profil de test : `0,19 us x paires + 2,75 us x corps + 1 us` pour 2 à 300 corps
/// (6,6 us à 2 corps, 50 us à 14, 450 us à 60, 8,9 ms à 300), soit `paires + 15 x corps` en unités de 0,19 us. Le
/// terme linéaire empêche qu'un petit N (peu de paires) obtienne un nombre de pas hors de proportion avec sa durée.
fn replay_step_cost(n_bodies: usize) -> u64 {
    let n = n_bodies as u64;
    n * n.saturating_sub(1) / 2 + REPLAY_COST_PER_BODY * n
}

/// Coût par corps d'un pas de rejeu, en unités d'évaluation de paire (voir [`replay_step_cost`]).
const REPLAY_COST_PER_BODY: u64 = 15;

/// Fils de l'intégrateur massif d'une région chargée d'un fichier : un, comme `solar_nbody_region` et les régions de
/// `world_fidelity.rs` (`Ias15Config::default()`).
const LOCAL_MASSIVE_THREADS: usize = 1;

fn sim(e: SimError) -> WorldError {
    WorldError::Sim(e)
}

impl<I: Integrator> NBodyRegion<I> {
    /// Construit la région : `integrator` est réinitialisé sur les corps massifs de `build` (à `grid_epoch_tdb_s`),
    /// intégré jusqu'à `t0_tdb_s`, les masses-tests sont propagées sur les polynômes de cette intégration, la grille
    /// est ré-ancrée en `t0_tdb_s`. `shards` fragments de masses-tests (le résultat n'en dépend pas).
    ///
    /// # Errors
    /// Corps statique, primaire absent de l'indice 0, instants incohérents, état invalide, échec de l'intégration.
    pub fn new(
        build: &RegionBuild,
        mut integrator: I,
        forces: ForceModel,
        params: StepParams,
        shards: usize,
    ) -> Result<Self, WorldError> {
        let (t0, t_grid) = (build.t0_tdb_s, build.grid_epoch_tdb_s);
        if !(t0.is_finite() && t_grid.is_finite() && t_grid <= t0) {
            return Err(invalid(
                "région N-corps : l'ancre doit être finie et ne pas suivre T0",
            ));
        }
        let (mut locals, mut massive, mut positions, mut velocities) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for body in &build.bodies {
            match body.role {
                DynamicsRole::Massive => {
                    locals.push(Local::Massive(massive.len()));
                    massive.push(BodyState {
                        position_m: body.state.position_m,
                        velocity_m_per_s: body.state.velocity_m_per_s,
                        gm_m3_per_s2: body.gm_m3_per_s2,
                        radius_m: body.radius_m,
                    });
                }
                DynamicsRole::TestMass => {
                    check_finite_state(&body.state)?;
                    locals.push(Local::TestMass(positions.len()));
                    positions.push(body.state.position_m);
                    velocities.push(body.state.velocity_m_per_s);
                }
                DynamicsRole::Static => {
                    return Err(invalid(format!(
                        "région N-corps : l'objet {} est statique (sans dynamique propre)",
                        body.id.0
                    )));
                }
            }
        }
        let primary = match build.primary {
            Some(id) => {
                if build.bodies.first().map(|b| b.id) != Some(id) {
                    return Err(invalid(
                        "région N-corps : le primaire doit être à l'indice local 0",
                    ));
                }
                Some(0)
            }
            None => None,
        };
        if massive.is_empty() {
            return Err(invalid("région N-corps : aucun corps massif"));
        }
        let template = massive.clone();
        let initial = State {
            t_tdb_s: t_grid,
            bodies: massive,
        };
        integrator.reset(&initial, forces).map_err(sim)?;
        let mut config = TestMassConfig::new(
            initial.bodies.iter().map(|b| b.gm_m3_per_s2).collect(),
            initial.bodies.iter().map(|b| b.radius_m).collect(),
            primary,
            forces.solar_1pn,
            StepParams {
                grid_origin_tdb_s: t_grid,
                ..params
            },
        );
        config.shards = shards.max(1);
        let set = TestMassSet::from_states(&positions, &velocities).map_err(sim)?;
        let mut propagator = TestMassPropagator::new(set, config).map_err(sim)?;
        // De l'ancre à T0 : pas naturels, le dernier coupé à T0 exactement (EF-14).
        let has_test_masses = !propagator.is_empty();
        while integrator.time_tdb_s() < t0 {
            integrator.step_toward(t0).map_err(sim)?;
            if has_test_masses {
                propagator
                    .push_polynomial(integrator.step_polynomial())
                    .map_err(sim)?;
            }
        }
        if t0 > t_grid {
            propagator.propagate_exact_to(t0).map_err(sim)?;
        }
        propagator.reanchor(t0).map_err(sim)?;
        propagator.truncate_ring_from(f64::NEG_INFINITY);
        let mut resume = VecDeque::new();
        resume.push_back((integrator.time_tdb_s(), integrator.snapshot()));
        let mut region = Self {
            massive: integrator,
            forces,
            time_tdb_s: t0,
            locals,
            massive_template: template,
            test_mass_categories: build.test_mass_categories.clone(),
            propagator,
            resume,
            massive_contact: None,
            replay_cost_left: None,
            tidal: Vec::new(),
        };
        // L'instant initial est une création pour les deux classes (ADR-0023 point 6, revue P6e2, M2) : les paires
        // massives déjà sous `a_fluide` sont des entrées à T0, comme les masses-tests (examinées par le propagateur).
        region.initial_massive_tidal();
        Ok(region)
    }

    /// Paramètres de pas en vigueur (origine de grille comprise).
    pub fn params(&self) -> &StepParams {
        &self.propagator.config().params
    }

    /// Nombre de masses-tests.
    pub fn test_mass_count(&self) -> usize {
        self.propagator.len()
    }

    /// Le propagateur de masses-tests (compteurs, anneau) : lecture seule.
    pub fn propagator(&self) -> &TestMassPropagator {
        &self.propagator
    }

    /// L'intégrateur massif : lecture seule.
    pub fn massive(&self) -> &I {
        &self.massive
    }

    /// Avance jusqu'à `t_tdb_s` (contrat de `advance_to`, `restore`) : une demande au-delà d'un contact massif en
    /// attente est une erreur de contrat, le monde résout d'abord.
    fn advance_inner(&mut self, t_tdb_s: f64) -> Result<(), WorldError> {
        // La région va passer à `t` : les entrées de Roche d'avant `t` ont déjà été rendues (contrat d'`advance_to`).
        self.sweep_to(t_tdb_s, false, t_tdb_s)?;
        match self.massive_contact {
            Some(c) if c.t_tdb_s < t_tdb_s => Err(invalid(format!(
                "région N-corps : contact massif (corps {} et {}) en attente à {} s TDB, avant la cible {t_tdb_s} s : le résoudre d'abord (lot P6c1)",
                c.a, c.b, c.t_tdb_s
            ))),
            _ => Ok(()),
        }
    }

    /// Produit le massif jusqu'à couvrir la validation de `t`, puis valide les masses-tests par blocs entiers.
    ///
    /// Production et validation alternent bloc par bloc (puis élagage) : la mémoire (anneau, états de reprise) reste
    /// bornée par la fenêtre retenue quelle que soit la longueur de l'avance. Les pas massifs sont naturels et les
    /// blocs ceux de la grille : les bits sont ceux d'une production en un seul tenant.
    ///
    /// Un contact massif–massif arrête la production à son pas ; si le bloc à valider le contient, les masses-tests
    /// sont synchronisées à son instant (`propagate_exact_to`) au lieu de valider le bloc entier (ADR-0023 point 3) et
    /// le balayage s'arrête là. Avec `stop_on_test_contact`, il s'arrête aussi après le premier bloc qui a gelé une
    /// masse-test en contact d'instant dans `[instant de la région, t]` : la fenêtre de blocs retenus permet alors de
    /// la résoudre (règle 5), ou dès qu'une entrée de Roche d'instant dans `]instant de la région, min(t, temps
    /// validé)]` est connue. Une entrée à l'instant même de la région (déjà journalisée par le monde, ou rendue avec le
    /// reste) et une entrée massive au-delà du temps validé (pas massif qui dépasse la fin du bloc) n'arrêtent rien :
    /// elles ne seraient pas rendues, et le monde croirait la fenêtre vide (revue P6e2, B1).
    ///
    /// Le propagateur vide ses entrées de Roche au début de chaque propagation avant : elles sont relevées après CHAQUE
    /// bloc validé (lot P6e2), celles d'instant >= `tidal_from_tdb_s` sont gardées.
    fn sweep_to(
        &mut self,
        t_tdb_s: f64,
        stop_on_occurrence: bool,
        tidal_from_tdb_s: f64,
    ) -> Result<(), WorldError> {
        loop {
            let step_to = t_tdb_s.min(self.propagator.next_block_end_tdb_s());
            let need = if self.propagator.is_empty() {
                step_to
            } else {
                self.propagator.coverage_needed_tdb_s(step_to)
            };
            self.produce_until(need)?;
            if step_to > self.propagator.validated_time_tdb_s() {
                let block_end = self.propagator.next_block_end_tdb_s();
                if let Some(c) = self.massive_contact.filter(|c| c.t_tdb_s <= block_end) {
                    self.sync_to_massive_contact(c.t_tdb_s, tidal_from_tdb_s)?;
                    return Ok(());
                }
                self.propagator.advance_validated_to(step_to).map_err(sim)?;
                self.harvest_tidal(tidal_from_tdb_s, None);
            }
            self.prune();
            // Dans cet ordre : le parcours des particules gelées (O(N)) n'a lieu que s'il reste des blocs à valider.
            if step_to >= t_tdb_s
                || (stop_on_occurrence
                    && (self.has_tidal_to_render(t_tdb_s) || self.has_test_contact_until(t_tdb_s)))
            {
                return Ok(());
            }
        }
    }

    /// Produit le massif jusqu'à `t_tdb_s` au moins, ou jusqu'au pas qui contient un contact massif (production
    /// arrêtée, ADR-0023 point 3).
    fn produce_until(&mut self, t_tdb_s: f64) -> Result<(), WorldError> {
        while self.massive.time_tdb_s() < t_tdb_s && self.massive_contact.is_none() {
            self.produce_step()?;
        }
        Ok(())
    }

    /// Un pas massif naturel, copié dans l'anneau, avec l'état de reprise de son début. Le contact massif–massif le
    /// plus précoce du pas, s'il y en a un (au moins deux corps), arrête la production.
    fn produce_step(&mut self) -> Result<(), WorldError> {
        if let Some(left) = self.replay_cost_left.as_mut() {
            let cost = replay_step_cost(self.massive_template.len());
            *left = left.checked_sub(cost).ok_or_else(|| {
                invalid(
                    "restore : rejeu de la région au-delà du budget de calcul (partie corrompue)",
                )
            })?;
        }
        let before = (self.massive.time_tdb_s(), self.massive.snapshot());
        step_natural(&mut self.massive).map_err(sim)?;
        let step = self.massive.step_polynomial();
        self.propagator.push_polynomial(step).map_err(sim)?;
        self.resume.push_back(before);
        let cfg = self.propagator.config();
        if cfg.gm_m3_per_s2.len() >= 2 {
            self.massive_contact = earliest_contact(step, &cfg.gm_m3_per_s2, &cfg.radius_m);
        }
        self.scan_massive_step_tidal();
        Ok(())
    }

    /// Libère ce que plus aucun échantillon ni snapshot ne peut demander (ne change aucun résultat).
    fn prune(&mut self) {
        let keep_from = self.propagator.oldest_retained_tdb_s();
        self.propagator.drop_ring_before(keep_from);
        while self.resume.len() > 1 && self.resume[1].0 <= keep_from {
            self.resume.pop_front();
        }
    }

    fn massive_state(&self, index: usize, t_tdb_s: f64) -> Result<StateVector, WorldError> {
        if t_tdb_s == self.massive.time_tdb_s() {
            let b = &self.massive.state().bodies[index];
            return Ok(StateVector {
                position_m: b.position_m,
                velocity_m_per_s: b.velocity_m_per_s,
            });
        }
        let (position_m, velocity_m_per_s) = self
            .propagator
            .ring()
            .body_state_at(t_tdb_s, index)
            .map_err(|_| WorldError::OutOfRange(t_tdb_s))?;
        Ok(StateVector {
            position_m,
            velocity_m_per_s,
        })
    }
}

impl<I: RebuildableIntegrator + 'static> RegionPropagator for NBodyRegion<I>
where
    I::Snapshot: Sync,
{
    fn fidelity(&self) -> Fidelity {
        Fidelity::NBody
    }

    fn model(&self) -> ModelId {
        ModelId(MODEL_ID.to_owned())
    }

    fn time_tdb_s(&self) -> f64 {
        self.time_tdb_s
    }

    /// Avance jusqu'à `t_tdb_s` : le massif par pas naturels jusqu'à la fin du bloc qui le contient, les
    /// masses-tests par blocs entiers. Aucune survenue n'est rendue ici (`occurrences_until`) ; un contact massif en
    /// attente avant `t_tdb_s` est une erreur de contrat (le monde résout d'abord).
    ///
    /// NON atomique : en cas d'erreur, les blocs déjà validés restent acquis (massif et masses-tests avancés au-delà de
    /// `time_tdb_s`, qui reste l'ancien instant). Les appelants ne supposent pas « tout ou rien » : l'hôte s'arrête
    /// (`Fatal`) et `rebuild` / `submit_with_progress` / `cancel_with_progress` restaurent leur capture de secours.
    fn advance_to(&mut self, t_tdb_s: f64) -> Result<Vec<Contact>, WorldError> {
        check_advance(self.time_tdb_s, t_tdb_s)?;
        // L'instant de la région va avancer : la fenêtre glissante reprend (mémoire bornée sur une longue avance).
        self.propagator.retain_from(None);
        self.advance_inner(t_tdb_s)?;
        self.time_tdb_s = t_tdb_s;
        self.trim_tidal(t_tdb_s);
        Ok(Vec::new())
    }

    fn state(&self, local: usize, t_tdb_s: f64) -> Result<StateVector, WorldError> {
        if !t_tdb_s.is_finite() {
            return Err(WorldError::OutOfRange(t_tdb_s));
        }
        match self.locals.get(local) {
            Some(Local::Massive(i)) => self.massive_state(*i, t_tdb_s),
            Some(Local::TestMass(j)) => {
                let (position_m, velocity_m_per_s) =
                    self.propagator
                        .sample_particle(t_tdb_s, *j)
                        .map_err(|_| WorldError::OutOfRange(t_tdb_s))?;
                Ok(StateVector {
                    position_m,
                    velocity_m_per_s,
                })
            }
            None => Err(invalid(format!(
                "région N-corps : indice local {local} absent"
            ))),
        }
    }

    fn apply_massive(
        &mut self,
        t_e_tdb_s: f64,
        edits: &[MassiveEdit],
    ) -> Result<MassiveApplied, WorldError> {
        // Indices massifs retirés, lus avant l'événement (les entrées de Roche gardées par la coupe les suivent).
        let massive_of = |local: &usize| match self.locals.get(*local) {
            Some(Local::Massive(i)) => Some(*i),
            _ => None,
        };
        let removed: std::collections::BTreeSet<usize> = edits
            .iter()
            .filter_map(|edit| match edit {
                MassiveEdit::Remove { local } => massive_of(local),
                _ => None,
            })
            .collect();
        let applied = NBodyRegion::apply_massive(self, t_e_tdb_s, edits)?;
        // R-2 b (C20) : un corps créé, déplacé ou dont le GM ou le rayon change compte comme une entrée.
        self.tidal_after_massive(t_e_tdb_s, &removed, &applied)?;
        Ok(applied)
    }

    fn occurrences_until(&mut self, t_tdb_s: f64) -> Result<Vec<Occurrence>, WorldError> {
        Ok(self.occurrences(t_tdb_s)?.occurrences)
    }

    fn scan_occurrences(&mut self, t_tdb_s: f64) -> Result<OccurrenceScan, WorldError> {
        self.occurrences(t_tdb_s)
    }

    fn resolve_contact(&mut self, t_c_tdb_s: f64) -> Result<ContactResolution, WorldError> {
        self.resolve(t_c_tdb_s)
    }

    fn sweep_window_s(&self) -> Option<f64> {
        let cfg = self.propagator.config();
        Some(cfg.retained_spans as f64 * cfg.params.dt_max_test_mass_s)
    }

    fn retained_blocks(&self) -> usize {
        self.propagator.retained_span_count()
    }

    fn set_contact_props(
        &mut self,
        local: usize,
        props: pandora_sim::testmass::TestMassProps,
    ) -> Result<(), WorldError> {
        self.set_props(local, props)
    }

    fn apply(&mut self, change: &Change, local: Option<usize>) -> Result<(), WorldError> {
        let massive_unsupported = || {
            invalid(
                "région N-corps : changement d'un corps massif = synchronisation dure (apply_massive)",
            )
        };
        let test_mass = |local: Option<usize>, this: &Self| -> Result<(usize, usize), WorldError> {
            let i = local.ok_or_else(|| invalid("région N-corps : indice local requis"))?;
            match this.locals.get(i) {
                Some(Local::TestMass(j)) => Ok((i, *j)),
                Some(Local::Massive(_)) => Err(massive_unsupported()),
                None => Err(invalid(format!("région N-corps : indice local {i} absent"))),
            }
        };
        match change {
            Change::AddObject {
                object,
                state: Some(state),
            } => {
                // Le rôle dynamique vient de la catégorie seulement : `spawn-body` écrit `gm = G m` sur une masse-test
                // (météore sous 1e16 kg). Ce GM ne sert qu'aux contacts (`contact_props_of`) et n'entre jamais dans le
                // champ massif (EF-03, ADR-0022 point 1).
                if !self.test_mass_categories.contains(&object.category) {
                    return Err(invalid(format!(
                        "région N-corps : la catégorie {} n'a pas le rôle de masse-test (lots P5 et P6)",
                        object.category.0
                    )));
                }
                check_finite_state(state)?;
                // Une région sans masse-test ne produit le massif que jusqu'à l'instant demandé, alors que son temps
                // validé est la fin du bloc : l'anneau doit couvrir [t_e, temps validé] avant que la nouvelle
                // particule ne rejoigne l'état commun. Pas naturels, comme toute production : mêmes bits.
                let validated = self.propagator.validated_time_tdb_s();
                self.produce_until(validated)?;
                let j = self
                    .propagator
                    .add_particle_with(
                        self.time_tdb_s,
                        state.position_m,
                        state.velocity_m_per_s,
                        contact_props_of(object),
                    )
                    .map_err(sim)?;
                self.locals.push(Local::TestMass(j));
                self.tidal_after_particle_event(j, false);
            }
            Change::AddObject { state: None, .. } => {
                return Err(invalid(
                    "région N-corps : un objet ajouté doit porter un état",
                ));
            }
            Change::RemoveObject { .. } => {
                let (i, j) = test_mass(local, self)?;
                self.propagator.remove_particle(j).map_err(sim)?;
                self.tidal_after_particle_removal(j);
                self.locals.remove(i);
                for l in &mut self.locals {
                    if let Local::TestMass(k) = l
                        && *k > j
                    {
                        *k -= 1;
                    }
                }
            }
            Change::SetState { state, .. } => {
                check_finite_state(state)?;
                let (_, j) = test_mass(local, self)?;
                self.propagator
                    .set_particle_state(
                        j,
                        self.time_tdb_s,
                        state.position_m,
                        state.velocity_m_per_s,
                    )
                    .map_err(sim)?;
                self.tidal_after_particle_event(j, false);
            }
            // Propriété d'une masse-test (masse pour un impact, EF-25 ; rayon, matériau) : magasin seul. Elle sert aux
            // contacts (lot P6), jamais aux forces : aucun passage masse-test -> massif en E1.1 (EF-03, ADR-0022
            // point 1). Le propagateur ne change donc pas ; seule la cible est contrôlée (masse-test, pas un massif).
            Change::SetProperty { .. } => {
                test_mass(local, self)?;
            }
            Change::SetFidelity { .. } => {}
        }
        Ok(())
    }

    /// Snapshot au point de synchronisation qui commence le bloc contenant l'instant courant ; si l'état de début de
    /// bloc n'est plus reprenable (prédicteurs réinitialisés), celui du temps validé. L'instant du snapshot est TOUJOURS
    /// l'instant de la région (donc du monde) : `restore` y revient, un repli sur le temps validé (en avance sur le
    /// monde) ferait échouer `check_advance` au retour (ADR-0022, preuve 10).
    /// Synchronisation dure à `t_e` (le monde y est déjà), SANS réinitialiser les prédicteurs, puis lecture : l'état est
    /// la coupe exacte, pas la sortie dense (écart de l'ordre de TOL-37).
    fn exact_states_at(&mut self, t_e_tdb_s: f64) -> Result<Vec<StateVector>, WorldError> {
        self.hard_sync(t_e_tdb_s, false)?;
        (0..self.locals.len())
            .map(|local| self.state(local, t_e_tdb_s))
            .collect()
    }

    fn snapshot(&self) -> Box<dyn PropagatorSnapshot> {
        let test_masses = self
            .propagator
            .snapshot_at(self.time_tdb_s)
            .unwrap_or_else(|_| self.propagator.snapshot());
        let t_s = test_masses.time_tdb_s();
        let massive = match self.resume.iter().rev().find(|(t, _)| *t <= t_s) {
            Some((_, s)) if t_s < self.massive.time_tdb_s() => s.clone(),
            _ => self.massive.snapshot(),
        };
        Box::new(NBodySnapshot::<I> {
            massive,
            test_masses,
            params: self.propagator.config().params.clone(),
            time_tdb_s: self.time_tdb_s,
            locals: self.locals.clone(),
            field: self.propagator.config().field(),
            forces: self.forces,
            massive_template: self.massive_template.clone(),
            integrator: self.massive.rebuild_config(),
            shared_level_max: self.propagator.config().shared_level_max,
            retained_spans: self.propagator.config().retained_spans,
            tidal: self.tidal.clone(),
            replay_budget: None,
        })
    }

    fn can_restore(&self, s: &dyn PropagatorSnapshot) -> Result<(), WorldError> {
        let snapshot = s
            .as_any()
            .downcast_ref::<NBodySnapshot<I>>()
            .ok_or_else(|| invalid("snapshot d'un autre propagateur que la région N-corps"))?;
        self.check_snapshot(snapshot)
    }

    fn restore(&mut self, s: &dyn PropagatorSnapshot) -> Result<(), WorldError> {
        let snapshot = s
            .as_any()
            .downcast_ref::<NBodySnapshot<I>>()
            .ok_or_else(|| invalid("snapshot d'un autre propagateur que la région N-corps"))?;
        self.check_snapshot(snapshot)?;
        // Le champ d'abord (E3) : l'anneau et les tampons prennent la taille du snapshot, puis `restore` y remet les
        // états. `check_snapshot` a validé le champ : `set_field` ne peut pas échouer ici.
        self.propagator
            .set_field(snapshot.field.clone())
            .map_err(sim)?;
        self.forces = snapshot.forces;
        self.massive_template.clone_from(&snapshot.massive_template);
        self.massive.restore(&snapshot.massive);
        self.check_massive_matches_template()?;
        self.massive_contact = None;
        self.propagator.restore(&snapshot.test_masses);
        self.locals.clone_from(&snapshot.locals);
        self.resume.clear();
        self.time_tdb_s = snapshot.test_masses.time_tdb_s();
        // Entrées de Roche du snapshot (celles « à l'instant » ne se redétectent pas) ; le rejeu relève à nouveau
        // les autres, aux mêmes bits (sans doublon).
        self.tidal.clone_from(&snapshot.tidal);
        self.replay_cost_left = snapshot.replay_budget;
        let replayed = self.advance_inner(snapshot.time_tdb_s);
        self.replay_cost_left = None;
        replayed?;
        self.time_tdb_s = snapshot.time_tdb_s;
        self.trim_tidal(snapshot.time_tdb_s);
        Ok(())
    }

    fn field_report(&self) -> Option<FieldReport> {
        let cfg = self.propagator.config();
        let pairs = |gm: &[f64], r: &[f64]| gm.iter().copied().zip(r.iter().copied()).collect();
        Some(FieldReport {
            state: self
                .massive
                .state()
                .bodies
                .iter()
                .map(|b| (b.gm_m3_per_s2, b.radius_m))
                .collect(),
            table: pairs(&cfg.gm_m3_per_s2, &cfg.radius_m),
            template: self
                .massive_template
                .iter()
                .map(|b| (b.gm_m3_per_s2, b.radius_m))
                .collect(),
            primary: cfg.primary,
            table_1pn: cfg.solar_1pn,
            forces_1pn: self.forces.solar_1pn,
        })
    }

    fn earliest_readable_tdb_s(&self) -> Option<f64> {
        let retained = self.propagator.oldest_retained_tdb_s();
        Some(
            self.propagator
                .ring()
                .start_tdb_s()
                .map_or(retained, |r| r.max(retained)),
        )
    }

    fn hash_into(&self, h: &mut sha2::Sha256) {
        sha2::Digest::update(h, b"pandora-nbody/2");
        hash_f64(h, self.time_tdb_s);
        // Champ massif (validation.md « Déterminisme », écart E4) : une table du propagateur désynchronisée du magasin
        // ou du gabarit ne doit pas passer inaperçue.
        let cfg = self.propagator.config();
        hash_u64(h, cfg.gm_m3_per_s2.len() as u64);
        for v in cfg.gm_m3_per_s2.iter().chain(&cfg.radius_m) {
            hash_f64(h, *v);
        }
        hash_u64(h, cfg.primary.map_or(u64::MAX, |p| p as u64));
        hash_u64(h, u64::from(cfg.solar_1pn));
        hash_u64(h, u64::from(self.forces.solar_1pn));
        hash_f64(h, cfg.params.dt_max_test_mass_s);
        hash_u64(h, self.massive_template.len() as u64);
        for b in &self.massive_template {
            hash_f64(h, b.gm_m3_per_s2);
            hash_f64(h, b.radius_m);
        }
        hash_u64(h, self.locals.len() as u64);
        for local in 0..self.locals.len() {
            match self.state(local, self.time_tdb_s) {
                Ok(s) => hash_state(h, &s),
                Err(_) => hash_u64(h, u64::MAX),
            }
        }
    }
}

impl<I: RebuildableIntegrator> NBodyRegion<I> {
    /// Cohérence du snapshot avec cette région : mêmes paramètres de pas (ceux que `restore` ne rétablit pas lui-même
    /// doivent être ceux du snapshot, sinon le rejeu ne redonnerait pas les mêmes bits) et correspondance des
    /// indices locaux compatible avec le nombre de masses-tests du snapshot, événements du bloc rejoués.
    fn check_snapshot(&self, snapshot: &NBodySnapshot<I>) -> Result<(), WorldError> {
        let (mine, theirs) = (self.params(), &snapshot.params);
        let same = mine.dt_max_massive_s == theirs.dt_max_massive_s
            && mine.safety_factor == theirs.safety_factor
            && mine.corrector_threshold == theirs.corrector_threshold
            && mine.corrector_max_iterations == theirs.corrector_max_iterations
            && mine.level_max == theirs.level_max
            && mine.limiter_eta == theirs.limiter_eta;
        if !same {
            return Err(invalid(
                "snapshot : paramètres de pas différents de ceux de la région",
            ));
        }
        snapshot.field.validate().map_err(sim)?;
        let massive_count = snapshot
            .locals
            .iter()
            .filter(|l| matches!(l, Local::Massive(_)))
            .count();
        if snapshot.field.gm_m3_per_s2.len() != massive_count
            || snapshot.massive_template.len() != massive_count
        {
            return Err(invalid(
                "snapshot : champ massif incohérent avec la correspondance des indices locaux",
            ));
        }
        let test_masses = snapshot
            .locals
            .iter()
            .filter(|l| matches!(l, Local::TestMass(_)))
            .count();
        if test_masses != snapshot.test_masses.final_len() {
            return Err(invalid(
                "snapshot : correspondance des indices locaux incohérente avec les masses-tests",
            ));
        }
        Ok(())
    }

    /// Les GM de l'intégrateur restauré sont ceux du gabarit (même ordre, mêmes bits) : un GM décodé qui diffère du
    /// gabarit est une partie corrompue, refusée avant le rejeu (un GM aberrant ferait tendre le pas vers zéro).
    fn check_massive_matches_template(&self) -> Result<(), WorldError> {
        let bodies = &self.massive.state().bodies;
        let same = bodies.len() == self.massive_template.len()
            && bodies
                .iter()
                .zip(&self.massive_template)
                .all(|(a, b)| a.gm_m3_per_s2.to_bits() == b.gm_m3_per_s2.to_bits());
        if same {
            Ok(())
        } else {
            Err(invalid(
                "snapshot : GM de l'intégrateur massif différents du gabarit des corps",
            ))
        }
    }

    /// Gabarit des corps massifs (GM, rayons, et l'état à l'instant du dernier événement massif), dans l'ordre de
    /// l'état de l'intégrateur. Rafraîchi par chaque événement massif et chaque `restore`.
    pub fn massive_bodies(&self) -> &[BodyState] {
        &self.massive_template
    }

    /// Champ massif des masses-tests en vigueur (GM, rayons, primaire, 1PN).
    pub fn field(&self) -> TestMassField {
        self.propagator.config().field()
    }

    /// Modèle de forces du massif en vigueur.
    pub fn forces(&self) -> ForceModel {
        self.forces
    }

    /// `dt_max` des masses-tests en vigueur, s.
    pub fn dt_max_s(&self) -> f64 {
        self.propagator.config().params.dt_max_test_mass_s
    }
}
