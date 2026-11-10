//! Propagateur de masses-tests (lot P3 ; ADR-0009 ; masses-tests-pas-decouples.md).
//!
//! Le propagateur possède l'anneau des polynômes massifs et l'état de chaque masse-test. Il avance les masses-tests
//! par BLOCS `[t_g + m H, t_g + (m + 1) H)` (`H` = `dt_max`, 32 j) : un bloc n'est lancé que si l'anneau couvre sa fin.
//! Entre deux blocs, toutes les masses-tests sont à un « état commun » (`t_common`). Une masse-test est fonction
//! pure de son état à l'ancre, de l'anneau et du journal : ni du nombre de fragments (`shards`), ni de la taille de
//! l'anneau, ni de la cadence de production (ADR-0009 règle 9).
//!
//! Fragments : les particules sont partagées en `k` plages contiguës propagées en parallèle (pool rayon) ; chacune
//! ne lit que l'anneau (lecture seule) et écrit son propre état. Aucune réduction à ordre variable : les compteurs
//! sont des sommes d'entiers, les erreurs sont rendues dans l'ordre des fragments.
//!
//! Sortie dense : chaque sous-pas est enregistré (usage visuel uniquement, jamais réinjecté dans la physique) ; les
//! enregistrements des derniers blocs (`retained_spans`) sont gardés.
//!
//! Mutation sur place (règle 5) : l'état des particules est mis à jour sur place dans `propagate_particle` (voir
//! `particle.rs`) ; tout ce qui sort du module (`snapshot`, `sample_*`) est une copie.
// `!(x > y)` : volontairement sensible au NaN ; indices = arithmétique de composantes entrelacées.
#![allow(clippy::needless_range_loop, clippy::neg_cmp_op_on_partial_ord)]

use std::collections::VecDeque;
use std::sync::Arc;

use crate::det_math;
use crate::fp_env;
use crate::integrator::StepParams;
use crate::state::SimError;
use crate::step_polynomial::StepPolynomial;

use super::blocks::{Direction, block_end_rel_s};
use super::encounter::body_shells;
use super::particle::{
    ParticleState, RECORD_STRIDE, ShardScratch, ShardStats, StepContext, eval_record,
    propagate_particle,
};
use super::ring::PolynomialRing;

/// Tolérance sur les bornes d'échantillonnage, s (même ordre que la précision des temps de nœuds, § 2.2).
const SAMPLE_SLACK_S: f64 = 1.0e-6;
/// Facteur de `(7! eps)^(1/7)`.
const FACTORIAL_7: f64 = 5040.0;

/// Jeu de masses-tests : l'état de reprise de chaque particule (tableau de structures : chaque particule est
/// intégrée seule, tous ses champs sont lus ensemble).
#[derive(Debug, Clone, PartialEq)]
pub struct TestMassSet {
    particles: Vec<ParticleState>,
}

impl TestMassSet {
    /// Jeu vide.
    pub fn empty() -> Self {
        Self {
            particles: Vec::new(),
        }
    }

    /// Particules aux états `(position, vitesse)`, « premier pas ».
    ///
    /// # Errors
    /// Longueurs différentes ou composante non finie.
    pub fn from_states(
        position_m: &[[f64; 3]],
        velocity_m_per_s: &[[f64; 3]],
    ) -> Result<Self, SimError> {
        if position_m.len() != velocity_m_per_s.len() {
            return Err(SimError::Invalid(
                "masses-tests : autant de positions que de vitesses exigées".into(),
            ));
        }
        let mut particles = Vec::with_capacity(position_m.len());
        for (i, (x, v)) in position_m.iter().zip(velocity_m_per_s).enumerate() {
            check_finite_state(i, x, v)?;
            particles.push(ParticleState::new(*x, *v));
        }
        Ok(Self { particles })
    }

    pub fn len(&self) -> usize {
        self.particles.len()
    }

    pub fn is_empty(&self) -> bool {
        self.particles.is_empty()
    }

    /// Position de la particule `i`, m (état commun courant).
    pub fn position_m(&self, i: usize) -> [f64; 3] {
        self.particles[i].x
    }

    /// Vitesse de la particule `i`, m/s.
    pub fn velocity_m_per_s(&self, i: usize) -> [f64; 3] {
        self.particles[i].v
    }
}

fn check_finite_state(i: usize, x: &[f64; 3], v: &[f64; 3]) -> Result<(), SimError> {
    if x.iter().chain(v).all(|c| c.is_finite()) {
        Ok(())
    } else {
        Err(SimError::Invalid(format!("masse-test {i} : état non fini")))
    }
}

/// Le champ massif vu par les masses-tests : ce qu'un événement sur un corps massif remplace (evenements-corps-massifs.md
/// § 6.2). Une seule source (`S'`), copiée à la même étape que la table du gabarit de l'état massif.
#[derive(Debug, Clone, PartialEq)]
pub struct TestMassField {
    /// GM des corps massifs, m^3/s^2, dans l'ordre de l'état massif (le primaire d'abord s'il existe).
    pub gm_m3_per_s2: Vec<f64>,
    /// Rayons des corps massifs, m.
    pub radius_m: Vec<f64>,
    /// Indice du primaire ; `None` sans étoile (terme 1PN coupé, limiteur de rencontre sur tous les corps).
    pub primary: Option<usize>,
    /// Terme 1PN solaire sur les masses-tests.
    pub solar_1pn: bool,
}

impl TestMassField {
    /// Champ cohérent : longueurs égales, valeurs finies >= 0, primaire dans l'état, 1PN seulement avec un primaire
    /// de GM > 0.
    ///
    /// # Errors
    /// `Invalid`, ou `PrimaryWithoutMass`.
    pub fn validate(&self) -> Result<(), SimError> {
        let bad = |m: &str| Err(SimError::Invalid(format!("TestMassField : {m}")));
        if self.gm_m3_per_s2.len() != self.radius_m.len() {
            return bad("autant de rayons que de GM exigés");
        }
        if self
            .gm_m3_per_s2
            .iter()
            .any(|g| !(g.is_finite() && *g >= 0.0))
            || self.radius_m.iter().any(|r| !(r.is_finite() && *r >= 0.0))
        {
            return bad("GM et rayons finis et >= 0 exigés");
        }
        match self.primary {
            Some(i) if i >= self.gm_m3_per_s2.len() => {
                bad("indice de primaire hors de l'état massif")
            }
            Some(i) if self.solar_1pn && !(self.gm_m3_per_s2[i] > 0.0) => {
                Err(SimError::PrimaryWithoutMass)
            }
            None if self.solar_1pn => bad("1PN solaire sans primaire"),
            _ => Ok(()),
        }
    }
}

/// Configuration du propagateur.
#[derive(Debug, Clone)]
pub struct TestMassConfig {
    /// GM des corps massifs de l'anneau, m^3/s^2, dans l'ordre de l'état massif (le primaire d'abord).
    pub gm_m3_per_s2: Vec<f64>,
    /// Rayons des corps massifs, m (limiteur de rencontre).
    pub radius_m: Vec<f64>,
    /// Indice du primaire (terme 1PN, centre des coquilles) ; `None` sans étoile.
    pub primary: Option<usize>,
    /// Terme 1PN solaire sur les masses-tests (exige un primaire de GM > 0).
    pub solar_1pn: bool,
    /// Paramètres de pas en vigueur (`dt_max_test_mass_s`, `epsilon`, `safety_factor`, seuil et itérations du
    /// correcteur, `level_max`, `limiter_eta`, `grid_origin_tdb_s` = `t_g`).
    pub params: StepParams,
    /// Nombre de fragments (plages contiguës de particules, un fil chacun si > 1). Le résultat n'en dépend pas.
    pub shards: usize,
    /// Plus profond niveau dont la table de nœuds est partagée par les particules d'un fragment.
    pub shared_level_max: u32,
    /// Nombre de blocs dont la sortie dense est gardée.
    pub retained_spans: usize,
}

impl TestMassConfig {
    /// Configuration à un fragment, tables partagées jusqu'au niveau 6 (0,5 j pour 32 j), trois blocs gardés.
    pub fn new(
        gm_m3_per_s2: Vec<f64>,
        radius_m: Vec<f64>,
        primary: Option<usize>,
        solar_1pn: bool,
        params: StepParams,
    ) -> Self {
        Self {
            gm_m3_per_s2,
            radius_m,
            primary,
            solar_1pn,
            params,
            shards: 1,
            shared_level_max: 6,
            retained_spans: 3,
        }
    }

    /// Le champ massif de cette configuration (copie).
    pub fn field(&self) -> TestMassField {
        TestMassField {
            gm_m3_per_s2: self.gm_m3_per_s2.clone(),
            radius_m: self.radius_m.clone(),
            primary: self.primary,
            solar_1pn: self.solar_1pn,
        }
    }

    fn validate(&self) -> Result<(), SimError> {
        let p = &self.params;
        let bad = |m: &str| Err(SimError::Invalid(format!("TestMassConfig : {m}")));
        self.field().validate()?;
        if !(p.dt_max_test_mass_s.is_finite() && p.dt_max_test_mass_s > 0.0) {
            return bad("dt_max_test_mass_s fini et > 0 exigé");
        }
        if !(p.epsilon.is_finite() && p.epsilon > 0.0) {
            return bad("epsilon fini et > 0 exigé");
        }
        if !(p.safety_factor > 0.0 && p.safety_factor < 1.0) {
            return bad("facteur de sécurité dans ]0, 1[ exigé");
        }
        if !(p.corrector_threshold.is_finite() && p.corrector_threshold > 0.0)
            || p.corrector_max_iterations == 0
        {
            return bad("seuil et nombre d'itérations du correcteur exigés");
        }
        if p.level_max == 0 || p.level_max > 52 {
            return bad("level_max dans [1, 52] exigé");
        }
        if !(p.limiter_eta.is_finite() && p.limiter_eta > 0.0) {
            return bad("limiter_eta fini et > 0 exigé");
        }
        if !p.grid_origin_tdb_s.is_finite() {
            return bad("origine de grille non finie");
        }
        if self.shards == 0 || self.shared_level_max > 12 || self.retained_spans == 0 {
            return bad("shards >= 1, shared_level_max <= 12, retained_spans >= 1 exigés");
        }
        Ok(())
    }
}

/// Événement sur une masse-test, gardé avec le bloc qui le contient et rejoué après lui par `restore`, `rewind_to` :
/// la trajectoire d'une masse-test ne dépend que de son état à l'instant de l'événement et de l'anneau (ADR-0009
/// règle 6), donc rejouer après la propagation du bloc rend les mêmes bits que l'application en cours de bloc.
#[derive(Debug, Clone, PartialEq)]
enum Event {
    Add {
        t_rel_s: f64,
        x: [f64; 3],
        v: [f64; 3],
    },
    Set {
        index: usize,
        t_rel_s: f64,
        x: [f64; 3],
        v: [f64; 3],
    },
    Remove {
        index: usize,
    },
}

/// État de reprise des masses-tests à un état commun : environ 57 `f64` par particule + `t_g` (§ 3).
#[derive(Debug, Clone, PartialEq)]
pub struct TestMassSnapshot {
    particles: Vec<ParticleState>,
    grid_origin_tdb_s: f64,
    t_common_rel_s: f64,
    dt_max_s: f64,
    epsilon: f64,
    /// Événements survenus dans le bloc qui commence à cet état commun, à rejouer après lui.
    events: Vec<Event>,
}

impl TestMassSnapshot {
    /// Nombre de masses-tests une fois les événements du bloc rejoués (celui du moment où le snapshot a été pris).
    pub fn final_len(&self) -> usize {
        self.events
            .iter()
            .fold(self.particles.len(), |n, e| match e {
                Event::Add { .. } => n + 1,
                Event::Set { .. } => n,
                Event::Remove { .. } => n.saturating_sub(1),
            })
    }

    /// Instant de l'état commun, s TDB.
    pub fn time_tdb_s(&self) -> f64 {
        self.grid_origin_tdb_s + self.t_common_rel_s
    }

    /// `dt_max` des masses-tests au moment du snapshot, s.
    pub fn dt_max_s(&self) -> f64 {
        self.dt_max_s
    }

    /// Nombre de masses-tests.
    pub fn len(&self) -> usize {
        self.particles.len()
    }

    pub fn is_empty(&self) -> bool {
        self.particles.is_empty()
    }

    /// Octets occupés (comparaison avec le budget de snapshots).
    pub fn bytes(&self) -> usize {
        self.particles.len() * std::mem::size_of::<ParticleState>() + 4 * std::mem::size_of::<f64>()
    }
}

/// Une plage propagée d'un seul tenant (un bloc, ou un tronçon coupé) : sortie dense de chaque particule et état
/// commun de son début.
#[derive(Debug)]
struct Span {
    start_rel_s: f64,
    /// Par particule : enregistrements de sous-pas (`RECORD_STRIDE` `f64` chacun), dans l'ordre du temps.
    records: Vec<Vec<f64>>,
    /// État commun au début ; `None` après une réinitialisation des prédicteurs (le snapshot n'y est plus possible).
    start_state: Option<Vec<ParticleState>>,
    /// Événements sur des masses-tests survenus depuis la propagation de ce bloc, dans l'ordre.
    events: Vec<Event>,
}

/// Anneau, blocs dyadiques, `t_g` (voir le module).
#[derive(Debug)]
pub struct TestMassPropagator {
    config: TestMassConfig,
    ring: PolynomialRing,
    particles: Vec<ParticleState>,
    /// Instant de l'état commun, relatif à `t_g`.
    t_common_rel_s: f64,
    spans: VecDeque<Span>,
    scratch: Vec<ShardScratch>,
    pool: Option<Arc<rayon::ThreadPool>>,
    prs_factor: f64,
    epoch: u64,
    stats: ShardStats,
    /// Événements d'un snapshot restauré, rejoués après la prochaine propagation avant.
    pending: Vec<Event>,
    /// Plus grand nombre de pas dans l'anneau depuis la création (mesure de la mémoire de production).
    peak_ring_len: usize,
}

impl TestMassPropagator {
    /// Propagateur à l'état commun `set` à `t_g` (= `params.grid_origin_tdb_s`), anneau vide.
    ///
    /// # Errors
    /// Configuration invalide, création du pool de fils impossible ou D6 violé sur un de ses fils.
    pub fn new(set: TestMassSet, config: TestMassConfig) -> Result<Self, SimError> {
        config.validate()?;
        let bodies = config.gm_m3_per_s2.len();
        let pool = if config.shards > 1 {
            let pool = rayon::ThreadPoolBuilder::new()
                .num_threads(config.shards)
                .thread_name(|i| format!("pandora-testmass-{i}"))
                .build()
                .map_err(|e| {
                    SimError::Integration(format!("création du pool des masses-tests : {e}"))
                })?;
            pool.broadcast(|_| fp_env::check())
                .into_iter()
                .collect::<Result<Vec<()>, SimError>>()?;
            Some(Arc::new(pool))
        } else {
            None
        };
        let scratch = (0..config.shards)
            .map(|_| ShardScratch::new(bodies, config.shared_level_max))
            .collect();
        let prs_factor = det_math::pow(FACTORIAL_7 * config.params.epsilon, 1.0 / 7.0);
        Ok(Self {
            ring: PolynomialRing::new(bodies),
            particles: set.particles,
            t_common_rel_s: 0.0,
            spans: VecDeque::new(),
            scratch,
            pool,
            prs_factor,
            epoch: 0,
            stats: ShardStats::default(),
            pending: Vec::new(),
            peak_ring_len: 0,
            config,
        })
    }

    /// Configuration courante (`params` à jour : origine de grille, `dt_max`, `epsilon`).
    pub fn config(&self) -> &TestMassConfig {
        &self.config
    }

    /// Nombre de masses-tests.
    pub fn len(&self) -> usize {
        self.particles.len()
    }

    pub fn is_empty(&self) -> bool {
        self.particles.is_empty()
    }

    /// L'anneau des polynômes massifs (lecture seule : état des corps massifs à tout instant couvert).
    pub fn ring(&self) -> &PolynomialRing {
        &self.ring
    }

    /// Origine `t_g` de la grille, s TDB.
    pub fn grid_origin_tdb_s(&self) -> f64 {
        self.config.params.grid_origin_tdb_s
    }

    /// Instant de l'état commun (temps validé `T_v`), s TDB.
    pub fn validated_time_tdb_s(&self) -> f64 {
        self.config.params.grid_origin_tdb_s + self.t_common_rel_s
    }

    /// Début de la sortie dense gardée, s TDB (le temps validé s'il n'y en a pas).
    pub fn oldest_retained_tdb_s(&self) -> f64 {
        let t_g = self.config.params.grid_origin_tdb_s;
        t_g + self
            .spans
            .front()
            .map_or(self.t_common_rel_s, |s| s.start_rel_s)
    }

    /// Plus grand nombre de pas de l'anneau depuis la création : borné par la fenêtre retenue si la production et
    /// l'élagage alternent (la mémoire ne dépend pas de la longueur de l'avance).
    pub fn peak_ring_len(&self) -> usize {
        self.peak_ring_len
    }

    /// Compteurs cumulés depuis la création (ou le dernier `restore`, qui les remet à zéro).
    pub fn stats(&self) -> ShardStats {
        self.stats
    }

    /// Fin de la couverture de l'anneau exigée pour valider `t_tdb_s` : la fin du bloc qui le contient, ou le temps
    /// validé s'il le couvre déjà.
    pub fn coverage_needed_tdb_s(&self, t_tdb_s: f64) -> f64 {
        let t_g = self.config.params.grid_origin_tdb_s;
        let rel = t_tdb_s - t_g;
        if rel <= self.t_common_rel_s {
            t_g + self.t_common_rel_s
        } else {
            t_g + block_end_rel_s(rel, self.config.params.dt_max_test_mass_s)
        }
    }

    /// Fin du prochain bloc de la grille après l'état commun, s TDB : ce que `advance_validated_to` valide en une
    /// fois.
    pub fn next_block_end_tdb_s(&self) -> f64 {
        let dt_max = self.config.params.dt_max_test_mass_s;
        self.config.params.grid_origin_tdb_s
            + ((self.t_common_rel_s / dt_max).floor() + 1.0) * dt_max
    }

    /// Copie le polynôme du pas massif accepté `p` à la fin de l'anneau (les coquilles de rencontre en sont
    /// déduites une fois pour toutes les masses-tests).
    ///
    /// # Errors
    /// Polynôme incohérent avec les corps massifs, trou ou recouvrement avec l'anneau.
    pub fn push_polynomial(&mut self, p: &StepPolynomial) -> Result<(), SimError> {
        let shells = body_shells(p, &self.config.gm_m3_per_s2, self.config.primary);
        self.ring.push(p, shells)?;
        self.peak_ring_len = self.peak_ring_len.max(self.ring.len());
        self.epoch += 1;
        Ok(())
    }

    /// Retire de l'anneau ce qui finit avant `t_tdb_s` (le pas qui le contient reste). Ne change aucun résultat.
    pub fn drop_ring_before(&mut self, t_tdb_s: f64) -> usize {
        self.epoch += 1;
        self.ring.drop_before(t_tdb_s)
    }

    /// Retire de l'anneau les pas qui commencent à `t0_tdb_s` ou après (le côté massif les reproduit).
    pub fn truncate_ring_from(&mut self, t0_tdb_s: f64) {
        self.epoch += 1;
        self.ring.truncate_from(t0_tdb_s);
    }

    /// Valide toutes les masses-tests jusqu'à `t_tdb_s` : propage par blocs entiers tant que le temps validé le
    /// précède ; le temps validé final est la fin du bloc qui contient `t_tdb_s` (une frontière est sa propre fin).
    ///
    /// # Errors
    /// L'anneau ne couvre pas la fin d'un bloc, ou échec numérique. NON atomique entre blocs : les blocs déjà validés
    /// avant l'échec restent acquis (l'état commun est la fin du dernier bloc réussi) ; seul le bloc en échec est
    /// restauré à son début (`propagate_span`). Ne pas supposer « tout ou rien » : pour revenir à l'état d'avant
    /// l'appel, restaurer un snapshot.
    pub fn advance_validated_to(&mut self, t_tdb_s: f64) -> Result<(), SimError> {
        if !t_tdb_s.is_finite() {
            return Err(SimError::Invalid("cible non finie".into()));
        }
        let target = t_tdb_s - self.config.params.grid_origin_tdb_s;
        let dt_max = self.config.params.dt_max_test_mass_s;
        while self.t_common_rel_s < target {
            let end = ((self.t_common_rel_s / dt_max).floor() + 1.0) * dt_max;
            self.propagate_span(end, Direction::Forward)?;
        }
        Ok(())
    }

    /// Synchronisation dure : coupe tous les sous-pas à `t_tdb_s` exactement (événement, contact). Sans effet si
    /// l'état commun y est déjà. Les prédicteurs ne sont pas réinitialisés ([`Self::reset_predictors`]) et la grille
    /// n'est pas ré-ancrée ([`Self::reanchor`]).
    ///
    /// # Errors
    /// Cible antérieure à l'état commun, anneau ne couvrant pas la cible, échec numérique.
    pub fn propagate_exact_to(&mut self, t_tdb_s: f64) -> Result<(), SimError> {
        let target = t_tdb_s - self.config.params.grid_origin_tdb_s;
        if !target.is_finite() || target < self.t_common_rel_s {
            return Err(SimError::Invalid(format!(
                "propagate_exact_to : la cible {t_tdb_s} précède l'état commun"
            )));
        }
        if target == self.t_common_rel_s {
            return self.replay_pending();
        }
        self.propagate_span(target, Direction::Forward)
    }

    /// Propage toutes les masses-tests EN ARRIÈRE jusqu'à `t_tdb_s` exactement (CA-12, tir visé EF-23) avec des
    /// pas négatifs sur la grille prolongée vers le passé. L'anneau doit couvrir `[t_tdb_s, état commun]`. La
    /// sortie dense gardée est abandonnée (usage visuel seulement).
    ///
    /// # Errors
    /// Cible postérieure à l'état commun, anneau ne couvrant pas la cible, échec numérique.
    pub fn propagate_back_to(&mut self, t_tdb_s: f64) -> Result<(), SimError> {
        let target = t_tdb_s - self.config.params.grid_origin_tdb_s;
        if !target.is_finite() || target > self.t_common_rel_s {
            return Err(SimError::Invalid(format!(
                "propagate_back_to : la cible {t_tdb_s} suit l'état commun"
            )));
        }
        if target == self.t_common_rel_s {
            return Ok(());
        }
        self.propagate_span(target, Direction::Backward)
    }

    /// Réinitialise le prédicteur de toutes les masses-tests (b = e = 0, « premier pas ») : la force devient
    /// discontinue (§ 3). L'état est inchangé, ET LE PAS SUGGÉRÉ AUSSI : ce n'est donc PAS le chemin d'un événement
    /// massif, qui exige des particules neuves (EF-20, evenements-corps-massifs.md § 7) : voir
    /// [`Self::rebuild_for_field`].
    pub fn reset_predictors(&mut self) {
        for p in &mut self.particles {
            p.reset_predictor();
        }
        for s in &mut self.spans {
            s.start_state = None;
        }
    }

    /// Ré-ancre la grille : `t_g = new_origin`, qui doit être le temps validé (à 1 ms près). Les sorties denses
    /// des blocs précédents sont abandonnées.
    ///
    /// # Errors
    /// `new_origin_tdb_s` n'est pas le temps validé.
    pub fn reanchor(&mut self, new_origin_tdb_s: f64) -> Result<(), SimError> {
        if !((new_origin_tdb_s - self.validated_time_tdb_s()).abs() <= 1.0e-3) {
            return Err(SimError::Invalid(format!(
                "reanchor : {new_origin_tdb_s} n'est pas le temps validé {}",
                self.validated_time_tdb_s()
            )));
        }
        self.config.params.grid_origin_tdb_s = new_origin_tdb_s;
        self.t_common_rel_s = 0.0;
        self.spans.clear();
        self.epoch += 1;
        Ok(())
    }

    /// Remplace le champ massif (GM, rayons, primaire, 1PN) : l'anneau est recréé à la bonne taille (vide) et les
    /// tampons redimensionnés. Les masses-tests, `t_g` et les blocs ne changent pas ; l'appelant restaure ou
    /// reconstruit ensuite l'état (`restore`, [`Self::rebuild_for_field`]).
    ///
    /// # Errors
    /// Champ invalide (rien n'est modifié).
    pub fn set_field(&mut self, field: TestMassField) -> Result<(), SimError> {
        field.validate()?;
        let bodies = field.gm_m3_per_s2.len();
        let resize = bodies != self.ring.bodies();
        self.config.gm_m3_per_s2 = field.gm_m3_per_s2;
        self.config.radius_m = field.radius_m;
        self.config.primary = field.primary;
        self.config.solar_1pn = field.solar_1pn;
        self.ring = PolynomialRing::new(bodies);
        if resize {
            self.scratch = (0..self.config.shards)
                .map(|_| ShardScratch::new(bodies, self.config.shared_level_max))
                .collect();
        }
        self.spans.clear();
        self.pending.clear();
        self.epoch += 1;
        Ok(())
    }

    /// Chemin unique d'un changement du champ massif à `t_e` (evenements-corps-massifs.md § 2, étape 5) : la grille
    /// vient d'être ré-ancrée en `t_e` ([`Self::reanchor`], temps relatif 0), les masses-tests sont recréées à neuf
    /// (`ParticleState::new` : prédicteur, pas suggéré et résidus compensés perdus, EF-20), le champ remplace l'ancien
    /// et `dt_max` est celui de la règle ([`super::dt_max::test_mass_dt_max_s`]). Position et vitesse sont conservées
    /// bit à bit. Mutation sur place des particules : documentée, hors boucle chaude.
    ///
    /// # Errors
    /// Grille non ré-ancrée à l'instant commun, champ ou `dt_max` invalide (rien n'est modifié).
    pub fn rebuild_for_field(
        &mut self,
        field: TestMassField,
        dt_max_s: f64,
    ) -> Result<(), SimError> {
        if self.t_common_rel_s != 0.0 {
            return Err(SimError::Invalid(
                "rebuild_for_field : la grille doit être ré-ancrée à l'instant de l'événement"
                    .into(),
            ));
        }
        if !(dt_max_s.is_finite() && dt_max_s > 0.0) {
            return Err(SimError::Invalid(
                "rebuild_for_field : dt_max invalide".into(),
            ));
        }
        self.set_field(field)?;
        self.config.params.dt_max_test_mass_s = dt_max_s;
        for p in &mut self.particles {
            *p = ParticleState::new(p.x, p.v);
        }
        Ok(())
    }

    /// État de reprise complet de la masse-test `i` (lecture seule : tests de reprise et de reconstruction).
    ///
    /// # Panics
    /// `i` hors du jeu.
    pub fn particle_state(&self, i: usize) -> &ParticleState {
        &self.particles[i]
    }

    /// Vrai si les tables de GM / rayons / primaire / 1PN sont celles de `field`.
    pub fn has_field(&self, field: &TestMassField) -> bool {
        self.config.field() == *field
    }

    /// État commun (position, vitesse) de la masse-test `i` au temps validé.
    ///
    /// # Panics
    /// `i` hors du jeu.
    pub fn validated_state(&self, i: usize) -> ([f64; 3], [f64; 3]) {
        (self.particles[i].x, self.particles[i].v)
    }

    /// Positions des masses-tests à `t_tdb_s`, par sortie dense du sous-pas qui le couvre (au temps validé ou
    /// après : l'état commun lui-même).
    ///
    /// # Errors
    /// Instant hors des blocs gardés, sortie de mauvaise taille.
    pub fn sample_into(
        &self,
        t_tdb_s: f64,
        out_position_m: &mut [[f64; 3]],
    ) -> Result<(), SimError> {
        let mut velocity = vec![[0.0; 3]; out_position_m.len()];
        self.sample_state_into(t_tdb_s, out_position_m, &mut velocity)
    }

    /// Positions et vitesses (voir [`Self::sample_into`]).
    ///
    /// # Errors
    /// Instant hors des blocs gardés, sorties de mauvaise taille.
    pub fn sample_state_into(
        &self,
        t_tdb_s: f64,
        out_position_m: &mut [[f64; 3]],
        out_velocity_m_per_s: &mut [[f64; 3]],
    ) -> Result<(), SimError> {
        let n = self.particles.len();
        if out_position_m.len() != n || out_velocity_m_per_s.len() != n {
            return Err(SimError::Invalid(format!(
                "sample : {n} masses-tests, sorties de {} et {}",
                out_position_m.len(),
                out_velocity_m_per_s.len()
            )));
        }
        let t = t_tdb_s - self.config.params.grid_origin_tdb_s;
        let start = self
            .spans
            .front()
            .map_or(self.t_common_rel_s, |s| s.start_rel_s);
        if !(t >= start - SAMPLE_SLACK_S && t <= self.t_common_rel_s + SAMPLE_SLACK_S) {
            return Err(SimError::Invalid(format!(
                "sample : t = {t_tdb_s} hors des blocs gardés [{}, {}]",
                self.config.params.grid_origin_tdb_s + start,
                self.validated_time_tdb_s()
            )));
        }
        if t >= self.t_common_rel_s {
            for (i, p) in self.particles.iter().enumerate() {
                out_position_m[i] = p.x;
                out_velocity_m_per_s[i] = p.v;
            }
            return Ok(());
        }
        let span = self.span_containing(t)?;
        for (i, rec) in span.records.iter().enumerate() {
            let (x, v) = sample_record(i, rec, t)?;
            out_position_m[i] = x;
            out_velocity_m_per_s[i] = v;
        }
        Ok(())
    }

    /// Position et vitesse de la seule masse-test `i` à `t_tdb_s` (voir [`Self::sample_state_into`]) : coût
    /// indépendant du nombre de masses-tests.
    ///
    /// # Errors
    /// Indice inconnu, instant hors des blocs gardés, masse-test apparue après cet instant.
    pub fn sample_particle(
        &self,
        t_tdb_s: f64,
        i: usize,
    ) -> Result<([f64; 3], [f64; 3]), SimError> {
        let p = self
            .particles
            .get(i)
            .ok_or_else(|| SimError::Invalid(format!("masse-test {i} inconnue")))?;
        let t = t_tdb_s - self.config.params.grid_origin_tdb_s;
        let start = self
            .spans
            .front()
            .map_or(self.t_common_rel_s, |s| s.start_rel_s);
        if !(t >= start - SAMPLE_SLACK_S && t <= self.t_common_rel_s + SAMPLE_SLACK_S) {
            return Err(SimError::Invalid(format!(
                "sample : t = {t_tdb_s} hors des blocs gardés [{}, {}]",
                self.config.params.grid_origin_tdb_s + start,
                self.validated_time_tdb_s()
            )));
        }
        if t >= self.t_common_rel_s {
            return Ok((p.x, p.v));
        }
        sample_record(i, &self.span_containing(t)?.records[i], t)
    }

    /// Le dernier bloc gardé qui commence à `t` ou avant.
    fn span_containing(&self, t: f64) -> Result<&Span, SimError> {
        self.spans
            .iter()
            .rev()
            .find(|s| s.start_rel_s - SAMPLE_SLACK_S <= t)
            .ok_or_else(|| SimError::Invalid("sample : avant les blocs gardés".into()))
    }

    /// Ajoute une masse-test à l'instant `t_tdb_s` (apparition, EF-21) SANS couper ni modifier les autres : elle part
    /// de `t_tdb_s` avec b = 0 et le pas d'essai du § 2.3, puis rejoint seule l'état commun (indépendance, D5).
    /// Renvoie son indice. L'événement est gardé avec le dernier bloc : un snapshot de ce bloc le rejoue.
    ///
    /// # Errors
    /// État non fini, instant postérieur à l'état commun, anneau ne couvrant pas `[t, état commun]`, échec numérique.
    pub fn add_particle(
        &mut self,
        t_tdb_s: f64,
        x: [f64; 3],
        v: [f64; 3],
    ) -> Result<usize, SimError> {
        let t_rel_s = self.checked_relative_time(t_tdb_s)?;
        let index = self.add_internal(t_rel_s, x, v)?;
        self.record(Event::Add { t_rel_s, x, v });
        Ok(index)
    }

    fn add_internal(&mut self, t_rel_s: f64, x: [f64; 3], v: [f64; 3]) -> Result<usize, SimError> {
        let index = self.particles.len();
        check_finite_state(index, &x, &v)?;
        self.particles.push(ParticleState::new(x, v));
        for s in &mut self.spans {
            s.records.push(Vec::new());
        }
        self.catch_up(index, t_rel_s).inspect_err(|_| {
            self.particles.pop();
            for s in &mut self.spans {
                s.records.pop();
            }
        })?;
        Ok(index)
    }

    /// Remplace l'état de la masse-test `i` à l'instant `t_tdb_s` (modification, EF-17) : mêmes règles
    /// qu'`add_particle`. Transactionnel : en cas d'échec, l'ancien état et l'ancienne sortie dense sont rétablis.
    ///
    /// # Errors
    /// Indice inconnu, état non fini, instant hors de l'état commun, échec numérique.
    pub fn set_particle_state(
        &mut self,
        i: usize,
        t_tdb_s: f64,
        x: [f64; 3],
        v: [f64; 3],
    ) -> Result<(), SimError> {
        let t_rel_s = self.checked_relative_time(t_tdb_s)?;
        self.set_internal(i, t_rel_s, x, v)?;
        self.record(Event::Set {
            index: i,
            t_rel_s,
            x,
            v,
        });
        Ok(())
    }

    fn set_internal(
        &mut self,
        i: usize,
        t_rel_s: f64,
        x: [f64; 3],
        v: [f64; 3],
    ) -> Result<(), SimError> {
        if i >= self.particles.len() {
            return Err(SimError::Invalid(format!("masse-test {i} inconnue")));
        }
        check_finite_state(i, &x, &v)?;
        let old_state = std::mem::replace(&mut self.particles[i], ParticleState::new(x, v));
        let old_records: Vec<Vec<f64>> = self.spans.iter().map(|s| s.records[i].clone()).collect();
        for s in &mut self.spans {
            // L'ancienne trajectoire ne vaut plus à partir de l'événement.
            let rec = &mut s.records[i];
            let keep = (0..rec.len() / RECORD_STRIDE)
                .take_while(|k| rec[k * RECORD_STRIDE] < t_rel_s)
                .count();
            rec.truncate(keep * RECORD_STRIDE);
        }
        self.catch_up(i, t_rel_s).inspect_err(|_| {
            self.particles[i] = old_state.clone();
            for (s, rec) in self.spans.iter_mut().zip(old_records.iter()) {
                s.records[i].clone_from(rec);
            }
        })
    }

    /// Retire la masse-test `i` (suppression, EF-20) ; les suivantes sont décalées d'un rang. Les autres masses-tests
    /// ne sont ni coupées ni modifiées.
    ///
    /// # Errors
    /// Indice inconnu.
    pub fn remove_particle(&mut self, i: usize) -> Result<(), SimError> {
        self.remove_internal(i)?;
        self.record(Event::Remove { index: i });
        Ok(())
    }

    fn remove_internal(&mut self, i: usize) -> Result<(), SimError> {
        if i >= self.particles.len() {
            return Err(SimError::Invalid(format!("masse-test {i} inconnue")));
        }
        self.particles.remove(i);
        for s in &mut self.spans {
            s.records.remove(i);
        }
        Ok(())
    }

    /// Garde l'événement avec le dernier bloc : `snapshot_at` le rejoue après l'état de début de ce bloc. Sans bloc
    /// gardé, l'état commun courant le contient déjà.
    fn record(&mut self, event: Event) {
        let last = self.spans.len().saturating_sub(1);
        for (k, span) in self.spans.iter_mut().enumerate() {
            if k == last {
                span.events.push(event.clone());
            } else {
                // Les événements des blocs suivants ne sont pas dans ses `events` : plus de reprise possible ici
                // (l'instant courant d'une région est toujours dans le dernier bloc).
                span.start_state = None;
            }
        }
    }

    /// Rejoue les événements d'un snapshot restauré, une fois propagué le bloc qui les contient.
    ///
    /// Un événement déjà accepté en direct ne peut pas être rejeté au rejeu : il part du même état commun, avec les
    /// mêmes bits, sur le même anneau (ADR-0009 règle 6) ; l'indice, la finitude et la couverture de l'anneau ont
    /// déjà été vérifiés, et `catch_up` est déterministe. Un échec ici ne se produit donc que sur un snapshot
    /// incohérent ou une rupture de déterminisme. Par prudence, l'événement en échec et ceux qui le suivent sont
    /// remis en file (`pending`, dans l'ordre) au lieu d'être perdus par `mem::take`.
    fn replay_pending(&mut self) -> Result<(), SimError> {
        let mut queue = std::mem::take(&mut self.pending).into_iter();
        while let Some(event) = queue.next() {
            let applied = match &event {
                Event::Add { t_rel_s, x, v } => self.add_internal(*t_rel_s, *x, *v).map(|_| ()),
                Event::Set {
                    index,
                    t_rel_s,
                    x,
                    v,
                } => self.set_internal(*index, *t_rel_s, *x, *v),
                Event::Remove { index } => self.remove_internal(*index),
            };
            if let Err(e) = applied {
                self.pending.push(event);
                self.pending.extend(queue);
                return Err(e);
            }
            self.record(event);
        }
        Ok(())
    }

    /// État de reprise au temps validé.
    pub fn snapshot(&self) -> TestMassSnapshot {
        self.make_snapshot(self.particles.clone(), self.t_common_rel_s)
    }

    /// État de reprise à l'état commun qui commence le bloc contenant `t_tdb_s` (le temps validé si `t_tdb_s` ne
    /// lui est pas antérieur). Restaurer puis rejouer jusqu'à `t_tdb_s` redonne les mêmes bits.
    ///
    /// # Errors
    /// Instant antérieur aux blocs gardés, ou prédicteurs réinitialisés depuis le début du bloc.
    pub fn snapshot_at(&self, t_tdb_s: f64) -> Result<TestMassSnapshot, SimError> {
        let t = t_tdb_s - self.config.params.grid_origin_tdb_s;
        if t >= self.t_common_rel_s {
            return Ok(self.snapshot());
        }
        let span = self
            .spans
            .iter()
            .rev()
            .find(|s| s.start_rel_s <= t)
            .ok_or_else(|| {
                SimError::Invalid("snapshot : instant antérieur aux blocs gardés".into())
            })?;
        let state = span.start_state.as_ref().ok_or_else(|| {
            SimError::Invalid(
                "snapshot : des masses-tests ont changé depuis le début de ce bloc".into(),
            )
        })?;
        let mut snapshot = self.make_snapshot(state.clone(), span.start_rel_s);
        snapshot.events.clone_from(&span.events);
        Ok(snapshot)
    }

    fn make_snapshot(
        &self,
        particles: Vec<ParticleState>,
        t_common_rel_s: f64,
    ) -> TestMassSnapshot {
        TestMassSnapshot {
            particles,
            grid_origin_tdb_s: self.config.params.grid_origin_tdb_s,
            t_common_rel_s,
            dt_max_s: self.config.params.dt_max_test_mass_s,
            epsilon: self.config.params.epsilon,
            events: Vec::new(),
        }
    }

    /// Restaure un snapshot : états, origine de grille, `dt_max` et `epsilon` sont ceux du snapshot. L'anneau et les
    /// sorties denses sont vidés : l'appelant re-produit les polynômes à partir de l'état de reprise massif.
    pub fn restore(&mut self, s: &TestMassSnapshot) {
        self.particles.clone_from(&s.particles);
        self.config.params.grid_origin_tdb_s = s.grid_origin_tdb_s;
        self.config.params.dt_max_test_mass_s = s.dt_max_s;
        self.config.params.epsilon = s.epsilon;
        self.prs_factor = det_math::pow(FACTORIAL_7 * s.epsilon, 1.0 / 7.0);
        self.t_common_rel_s = s.t_common_rel_s;
        self.ring.clear();
        self.spans.clear();
        self.epoch += 1;
        self.stats = ShardStats::default();
        self.pending.clone_from(&s.events);
    }

    /// Comme [`Self::restore`] mais l'anneau est conservé : retour à un état commun antérieur pour re-propager sur
    /// les polynômes déjà produits (synchronisation dure à un instant déjà couvert par l'anneau, ADR-0009 règles 5
    /// et 6). Les sorties denses gardées sont abandonnées.
    pub fn rewind_to(&mut self, s: &TestMassSnapshot) {
        self.particles.clone_from(&s.particles);
        self.config.params.grid_origin_tdb_s = s.grid_origin_tdb_s;
        self.t_common_rel_s = s.t_common_rel_s;
        self.spans.clear();
        self.epoch += 1;
        self.pending.clone_from(&s.events);
    }

    // ------------------------------------------------------------------------------------------------------
    // Propagation

    fn checked_relative_time(&self, t_tdb_s: f64) -> Result<f64, SimError> {
        let t = t_tdb_s - self.config.params.grid_origin_tdb_s;
        if !t.is_finite() || t > self.t_common_rel_s {
            return Err(SimError::Invalid(format!(
                "instant {t_tdb_s} postérieur à l'état commun {}",
                self.validated_time_tdb_s()
            )));
        }
        Ok(t)
    }

    /// Propage la particule `i` seule de `t_rel_s` à l'état commun, sa sortie dense allant dans le dernier bloc.
    fn catch_up(&mut self, i: usize, t_rel_s: f64) -> Result<(), SimError> {
        if t_rel_s == self.t_common_rel_s {
            return Ok(());
        }
        self.epoch += 1;
        let ctx = make_context(&self.config, &self.ring, self.prs_factor, self.epoch);
        let mut stats = ShardStats::default();
        let mut sink = Vec::new();
        let records = self
            .spans
            .back_mut()
            .map_or(&mut sink, |s| &mut s.records[i]);
        propagate_particle(
            &ctx,
            &mut self.scratch[0],
            &mut self.particles[i],
            i,
            t_rel_s,
            self.t_common_rel_s,
            Direction::Forward,
            Some(records),
            &mut stats,
        )?;
        self.stats.merge(&stats);
        Ok(())
    }

    /// Propage toutes les particules de l'état commun à `end_rel_s` (sens selon la position de `end_rel_s`).
    fn propagate_span(&mut self, end_rel_s: f64, dir: Direction) -> Result<(), SimError> {
        let t_g = self.config.params.grid_origin_tdb_s;
        let start_rel_s = self.t_common_rel_s;
        let tolerance = 1.0e-3;
        let (ring_start, ring_end) = (
            self.ring.start_tdb_s().map_or(f64::INFINITY, |a| a - t_g),
            self.ring.end_tdb_s().map_or(f64::NEG_INFINITY, |b| b - t_g),
        );
        let covered = match dir {
            Direction::Forward => {
                ring_end >= end_rel_s - tolerance && ring_start <= start_rel_s + tolerance
            }
            Direction::Backward => {
                ring_start <= end_rel_s + tolerance && ring_end >= start_rel_s - tolerance
            }
        };
        // Sans masse-test il n'y a rien à lire dans l'anneau : seuls les blocs avancent.
        if !covered && !self.particles.is_empty() {
            return Err(SimError::Invalid(format!(
                "l'anneau [{ring_start}, {ring_end}] s ne couvre pas la propagation [{start_rel_s}, {end_rel_s}] s                  (temps relatifs à l'origine de grille)"
            )));
        }
        self.epoch += 1;
        let n = self.particles.len();
        let record = dir == Direction::Forward;
        let start_state = record.then(|| self.particles.clone());
        let mut records: Vec<Vec<f64>> = vec![Vec::new(); n];
        // En arrière, `start_state` n'est pas gardé pour la sortie : une copie sert au retour en cas d'échec.
        let backup = (!record).then(|| self.particles.clone());
        let result = {
            let ctx = make_context(&self.config, &self.ring, self.prs_factor, self.epoch);
            run_shards(
                &ctx,
                self.pool.as_deref(),
                &mut self.scratch,
                &mut self.particles,
                &mut records,
                start_rel_s,
                end_rel_s,
                dir,
                record,
            )
        };
        let stats = match result {
            Ok(stats) => stats,
            Err(e) => {
                // Une propagation en échec laisse les particules à des instants différents (celle qui a échoué, et les
                // fragments déjà finis) : on revient à l'état commun de départ, que `t_common_rel_s` décrit toujours.
                if let Some(saved) = start_state.as_ref().or(backup.as_ref()) {
                    self.particles.clone_from(saved);
                }
                return Err(e);
            }
        };
        self.stats.merge(&stats);
        self.t_common_rel_s = end_rel_s;
        match dir {
            Direction::Forward => {
                self.spans.push_back(Span {
                    start_rel_s,
                    records,
                    start_state,
                    events: Vec::new(),
                });
                while self.spans.len() > self.config.retained_spans {
                    self.spans.pop_front();
                }
                self.replay_pending()?;
            }
            // Les blocs gardés décrivent un futur qui n'existe plus.
            Direction::Backward => self.spans.clear(),
        }
        Ok(())
    }
}

/// Position et vitesse à `t` (relatif) depuis les enregistrements de sous-pas de la particule `i` (sortie dense).
fn sample_record(i: usize, rec: &[f64], t: f64) -> Result<([f64; 3], [f64; 3]), SimError> {
    let count = rec.len() / RECORD_STRIDE;
    if count == 0 {
        return Err(SimError::Invalid(format!(
            "sample : aucun sous-pas enregistré pour la masse-test {i} (apparue après)"
        )));
    }
    // Dernier enregistrement de début <= t (recherche dichotomique).
    let (mut lo, mut hi) = (0, count - 1);
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if rec[mid * RECORD_STRIDE] <= t {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let r = &rec[lo * RECORD_STRIDE..(lo + 1) * RECORD_STRIDE];
    let h = ((t - r[0]) / r[1]).clamp(0.0, 1.0);
    Ok(eval_record(r, h))
}

fn make_context<'a>(
    config: &'a TestMassConfig,
    ring: &'a PolynomialRing,
    prs_factor: f64,
    epoch: u64,
) -> StepContext<'a> {
    let p = &config.params;
    StepContext {
        ring,
        gm_m3_per_s2: &config.gm_m3_per_s2,
        radius_m: &config.radius_m,
        primary: config.primary,
        solar_1pn: config.solar_1pn,
        grid_origin_tdb_s: p.grid_origin_tdb_s,
        dt_max_s: p.dt_max_test_mass_s,
        level_max: p.level_max,
        limiter_eta: p.limiter_eta,
        prs_factor,
        safety_factor: p.safety_factor,
        corrector_threshold: p.corrector_threshold,
        corrector_max_iterations: p.corrector_max_iterations,
        shared_level_max: config.shared_level_max,
        epoch,
    }
}

#[allow(clippy::too_many_arguments)]
fn run_chunk(
    ctx: &StepContext,
    scratch: &mut ShardScratch,
    first_index: usize,
    particles: &mut [ParticleState],
    records: &mut [Vec<f64>],
    t_start_rel_s: f64,
    t_end_rel_s: f64,
    dir: Direction,
    record: bool,
) -> Result<ShardStats, SimError> {
    let mut stats = ShardStats::default();
    for (offset, (p, rec)) in particles.iter_mut().zip(records.iter_mut()).enumerate() {
        propagate_particle(
            ctx,
            scratch,
            p,
            first_index + offset,
            t_start_rel_s,
            t_end_rel_s,
            dir,
            record.then_some(rec),
            &mut stats,
        )?;
    }
    Ok(stats)
}

/// Propage `particles` par plages contiguës (une par fragment, sur le pool s'il y en a un). Résultat identique pour
/// tout nombre de fragments : chaque particule ne lit que l'anneau et son propre état.
#[allow(clippy::too_many_arguments)]
fn run_shards(
    ctx: &StepContext,
    pool: Option<&rayon::ThreadPool>,
    scratch: &mut [ShardScratch],
    particles: &mut [ParticleState],
    records: &mut [Vec<f64>],
    t_start_rel_s: f64,
    t_end_rel_s: f64,
    dir: Direction,
    record: bool,
) -> Result<ShardStats, SimError> {
    let n = particles.len();
    if n == 0 {
        return Ok(ShardStats::default());
    }
    let shards = scratch.len().min(n);
    let size = n.div_ceil(shards);
    // Moins de plages que de fragments si la division n'est pas exacte (n = 4, k = 3 : deux plages de 2).
    let shards = n.div_ceil(size);
    let work = particles
        .chunks_mut(size)
        .zip(records.chunks_mut(size))
        .zip(scratch.iter_mut())
        .enumerate();
    let mut results: Vec<Option<Result<ShardStats, SimError>>> =
        (0..shards).map(|_| None).collect();
    match pool {
        Some(pool) if shards > 1 => {
            pool.scope(|scope| {
                for ((k, ((parts, recs), sc)), slot) in work.zip(results.iter_mut()) {
                    scope.spawn(move |_| {
                        *slot = Some(run_chunk(
                            ctx,
                            sc,
                            k * size,
                            parts,
                            recs,
                            t_start_rel_s,
                            t_end_rel_s,
                            dir,
                            record,
                        ));
                    });
                }
            });
        }
        _ => {
            for ((k, ((parts, recs), sc)), slot) in work.zip(results.iter_mut()) {
                *slot = Some(run_chunk(
                    ctx,
                    sc,
                    k * size,
                    parts,
                    recs,
                    t_start_rel_s,
                    t_end_rel_s,
                    dir,
                    record,
                ));
            }
        }
    }
    let mut total = ShardStats::default();
    for r in results {
        match r {
            Some(Ok(s)) => total.merge(&s),
            Some(Err(e)) => return Err(e),
            None => {
                return Err(SimError::Integration(
                    "un fragment de masses-tests n'a pas rendu de résultat".into(),
                ));
            }
        }
    }
    Ok(total)
}
