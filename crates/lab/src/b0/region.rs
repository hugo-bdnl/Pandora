//! Région du banc B0 : intégration globale (IAS15, état d'E1.1 avec ou sans barycentres de systèmes), sous-systèmes
//! forcés par le global, masses-tests avec la règle P-B, dans l'ordre des pas de l'ADR-0029 § 2 :
//!
//! 1. global : pas naturels jusqu'à couvrir la fin du bloc de masses-tests en cours ;
//! 2. sous-systèmes : pas naturels dont la fin <= t_G (en parallèle, sans réduction) ;
//! 3. masses-tests : bloc validé une fois l'anneau global ET les anneaux des sous-systèmes couvrant le bloc.
//!
//! Prototype (lot 0d) : ce n'est pas `NBodyRegion` de `world` (lot 1d). Hors du chemin déterministe, la mesure du temps
//! (`Instant`) n'entre dans aucun résultat.

use std::time::Instant;

use pandora_sim::constants::{
    CORRECTOR_MAX_ITERATIONS, CORRECTOR_THRESHOLD, ENCOUNTER_ETA, JULIAN_YEAR_S,
    STEP_SAFETY_FACTOR, TEST_MASS_DT_MAX_S, TEST_MASS_LEVEL_MAX,
};
use pandora_sim::integrator::{Integrator, StepParams, step_natural};
use pandora_sim::subsystem::{
    BlockIntegrator, BlockSystem, SubsystemIntegrator, SubsystemSet, TideField,
};
use pandora_sim::testmass::PbConfig;
use pandora_sim::{
    BodyState, ForceKernel, ForceModel, Ias15, Ias15Config, SimError, State, TestMassConfig,
    TestMassPropagator, TestMassSet, combine_hashes, state_hash, test_mass_dt_max_s,
};

use super::data::{Scene, T0_TDB_S};
use super::systems::SystemBuild;

/// Tolérance de contiguïté des anneaux (comme `ring.rs`), s.
const RING_TOLERANCE_S: f64 = 1.0e-3;

/// Options d'une région.
#[derive(Debug, Clone, Copy)]
pub struct RegionOptions {
    /// E1.2 : barycentres de systèmes (GM = `mu_S`), sous-systèmes et règle P-B. Faux : le global d'E1.1 (GM de DE440).
    pub subsystems: bool,
    /// Fils des sous-systèmes ET fragments de masses-tests.
    pub threads: usize,
    /// Élaguer les anneaux derrière le temps validé (production normale ; faux pour relire un instant ancien).
    pub prune: bool,
}

/// Temps passé par phase, s (mesure de coût, hors résultats).
#[derive(Debug, Clone, Copy, Default)]
pub struct PhaseTimes {
    pub global_s: f64,
    pub subsystems_s: f64,
    pub test_masses_s: f64,
    pub other_s: f64,
    /// Part de `other_s` : copie des polynômes des membres vers les anneaux annexes des masses-tests. Elle n'existe que
    /// parce qu'il y a des masses-tests : le rapport de coût de B0-5 l'impute à leur phase ([`Self::test_mass_cost_s`]).
    pub member_copy_s: f64,
}

impl PhaseTimes {
    /// Coût propre aux masses-tests : leur propagation et la copie des membres vers leurs anneaux annexes.
    pub fn test_mass_cost_s(&self) -> f64 {
        self.test_masses_s + self.member_copy_s
    }
}

/// Piste (b) du § 5.3 (`--far`) : quadripôle moyen des systèmes au-delà de `R_PB`, désactivée par défaut.
pub static QUADRUPOLE_FAR: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Intégrateur du global : IAS15 d'E1.1, ou bloc quand des systèmes sont dissous.
enum Global {
    Plain(Box<Ias15>),
    Block(Box<BlockIntegrator>),
}

impl Global {
    fn step(&mut self) -> Result<(), SimError> {
        match self {
            Self::Plain(i) => step_natural(i.as_mut()).map(|_| ()),
            Self::Block(b) => b.step(),
        }
    }

    fn time_tdb_s(&self) -> f64 {
        match self {
            Self::Plain(i) => i.time_tdb_s(),
            Self::Block(b) => b.time_tdb_s(),
        }
    }

    fn polynomial(&self) -> &pandora_sim::StepPolynomial {
        match self {
            Self::Plain(i) => i.step_polynomial(),
            Self::Block(b) => b.step_polynomial(),
        }
    }

    fn steps(&self) -> u64 {
        match self {
            Self::Plain(i) => i.accepted_step_count(),
            Self::Block(b) => b.accepted_step_count(),
        }
    }

    fn snapshot_bytes(&self) -> usize {
        match self {
            Self::Plain(i) => i.snapshot().bytes(),
            Self::Block(b) => b.snapshot_bytes(),
        }
    }
}

/// Hachages D7 d'une région à un instant : global, sous-systèmes (indice croissant), masses-tests, puis l'ensemble.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hashes {
    pub global: [u8; 32],
    pub subsystems: [u8; 32],
    pub test_masses: [u8; 32],
    pub all: [u8; 32],
}

/// Rapport d'un rebuild (événement ou dissolution) : saut d'état et conservation.
#[derive(Debug, Clone)]
pub struct RebuildReport {
    /// Pire écart `|r_k - (r_B + rho_k)|` des corps ajoutés ou remplacés, par composante, m (0 sans dissolution).
    pub max_position_jump_m: f64,
    pub max_velocity_jump_m_per_s: f64,
    /// Plus grand dépassement de la demi-ulp de la somme, par composante, en ulp (<= 0,5 : TOL-69).
    pub max_jump_over_half_ulp: f64,
    /// Somme des GM du global avant et après (information : l'ordre de sommation change avec la structure).
    pub gm_sum_before: f64,
    pub gm_sum_after: f64,
    /// Pire écart, par système dissous, entre le GM du barycentre et la somme des GM de ses membres dans l'ordre
    /// `(planète, lunes)` : 0 par construction (TOL-69, `Sigma GM`).
    pub gm_system_mismatch_m3_per_s2: f64,
    /// `dt_max` des masses-tests par la règle D61 sur l'état global seul (D110), j.
    pub dt_max_days: f64,
    /// Nombre de corps du global après.
    pub global_bodies: usize,
}

/// Région du banc.
pub struct Region {
    builds: Vec<SystemBuild>,
    opts: RegionOptions,
    global: Global,
    prop: TestMassPropagator,
    set: Option<SubsystemSet>,
    /// Fin du dernier polynôme de chaque sous-système copié dans l'anneau annexe du propagateur, par barycentre.
    pushed_end_s: Vec<(usize, f64)>,
    /// Systèmes dissous (indices des membres dans l'état du bloc).
    dissolved: Vec<BlockSystem>,
    /// Barycentres encore en sous-système, dans l'ordre du `SubsystemSet`.
    live_barycentres: Vec<usize>,
    pub times: PhaseTimes,
    global_steps_base: u64,
    time_s: f64,
    /// `dt_max` imposé aux masses-tests au prochain `rebuild` (référence de `TOL-53`), s ; `None` : règle D61.
    dt_max_override_s: Option<f64>,
    inner_cap_scale: Option<f64>,
}

fn step_params(grid_origin_tdb_s: f64, dt_max_s: f64) -> StepParams {
    StepParams {
        dt_max_massive_s: JULIAN_YEAR_S,
        dt_max_test_mass_s: dt_max_s,
        epsilon: pandora_sim::constants::DEFAULT_EPS,
        safety_factor: STEP_SAFETY_FACTOR,
        corrector_threshold: CORRECTOR_THRESHOLD,
        corrector_max_iterations: CORRECTOR_MAX_ITERATIONS,
        level_max: TEST_MASS_LEVEL_MAX,
        limiter_eta: ENCOUNTER_ETA,
        grid_origin_tdb_s,
    }
}

/// Primaire de la règle et du limiteur : le Soleil, sauf s'il a été retiré (GM nul).
fn primary_of(state: &State) -> Option<usize> {
    (state.bodies[0].gm_m3_per_s2 > 0.0).then_some(0)
}

fn sim(e: SimError) -> String {
    e.to_string()
}

fn forces() -> ForceModel {
    ForceModel {
        kernel: ForceKernel::Pairwise,
        solar_1pn: true,
    }
}

/// Modèle de forces d'un état modifié par un événement : sans primaire (Soleil retiré), le 1PN solaire est coupé
/// (evenements-corps-massifs.md § 5.1 : « 1PN coupé »).
fn forces_for(state: &State) -> ForceModel {
    ForceModel {
        solar_1pn: primary_of(state).is_some(),
        ..forces()
    }
}

/// Configuration des masses-tests pour l'état global `state` (ordre de l'état massif, le Soleil en tête).
fn testmass_config(
    state: &State,
    dt_max_s: f64,
    shards: usize,
    pb: Option<PbConfig>,
) -> TestMassConfig {
    let mut config = TestMassConfig::new(
        state.bodies.iter().map(|b| b.gm_m3_per_s2).collect(),
        state.bodies.iter().map(|b| b.radius_m).collect(),
        primary_of(state),
        primary_of(state).is_some(),
        step_params(state.t_tdb_s, dt_max_s),
    );
    config.shards = shards.max(1);
    config.pb = pb;
    config
}

impl Region {
    /// Région à T0 : global (E1.1 ou E1.2), sous-systèmes si `opts.subsystems`, masses-tests `(positions, vitesses)`.
    ///
    /// # Errors
    /// Échec d'intégrateur, de pool de fils ou de configuration.
    pub fn new(
        scene: &Scene,
        builds: &[SystemBuild],
        test_masses: &(Vec<[f64; 3]>, Vec<[f64; 3]>),
        opts: RegionOptions,
    ) -> Result<Self, String> {
        let overrides: Vec<(usize, f64)> = if opts.subsystems {
            builds
                .iter()
                .map(|b| (b.source.global_index, b.mu_system_m3_per_s2))
                .collect()
        } else {
            Vec::new()
        };
        let state = scene.state(&overrides);
        let mut global = Ias15::new(Ias15Config::default()).map_err(sim)?;
        global.reset(&state, forces()).map_err(sim)?;
        let pb = opts.subsystems.then(|| PbConfig {
            systems: builds.iter().map(|b| b.pb.clone()).collect(),
            inner_cap_scale: None,
            quadrupole_far: QUADRUPOLE_FAR.load(std::sync::atomic::Ordering::Relaxed),
        });
        let config = testmass_config(&state, TEST_MASS_DT_MAX_S, opts.threads, pb);
        let set_states = TestMassSet::from_states(&test_masses.0, &test_masses.1).map_err(sim)?;
        let prop = TestMassPropagator::new(set_states, config).map_err(sim)?;
        let (set, live) = if opts.subsystems {
            let systems = builds
                .iter()
                .map(|b| SubsystemIntegrator::new(&b.init, true))
                .collect::<Result<Vec<_>, _>>()
                .map_err(sim)?;
            let live = builds.iter().map(|b| b.source.global_index).collect();
            (
                Some(SubsystemSet::new(systems, opts.threads.max(1)).map_err(sim)?),
                live,
            )
        } else {
            (None, Vec::new())
        };
        Ok(Self {
            builds: builds.to_vec(),
            opts,
            global: Global::Plain(Box::new(global)),
            prop,
            set,
            pushed_end_s: live.iter().map(|b| (*b, T0_TDB_S)).collect(),
            dissolved: Vec::new(),
            live_barycentres: live,
            times: PhaseTimes::default(),
            global_steps_base: 0,
            time_s: T0_TDB_S,
            dt_max_override_s: None,
            inner_cap_scale: None,
        })
    }

    /// Le propagateur de masses-tests (anneaux, compteurs).
    pub fn propagator(&self) -> &TestMassPropagator {
        &self.prop
    }

    /// Les sous-systèmes (aucun en E1.1).
    pub fn subsystems(&self) -> Option<&SubsystemSet> {
        self.set.as_ref()
    }

    /// Retire les sous-systèmes en gardant le global d'E1.2 (barycentres, GM = `mu_S`) : preuve que le global ne dépend pas
    /// des sous-systèmes (forçage à sens unique, B0-4). À utiliser sans masses-tests (la règle P-B les lirait).
    pub fn detach_subsystems(&mut self) {
        self.set = None;
    }

    /// Impose `dt_max` (s) des masses-tests au prochain `rebuild` : référence de `TOL-53`.
    pub fn set_dt_max_override_s(&mut self, dt_max_s: Option<f64>) {
        self.dt_max_override_s = dt_max_s;
    }

    /// Facteur du plafond de pas intérieur au prochain `rebuild` (référence de `TOL-53` : 1/4, D118).
    pub fn set_inner_cap_scale(&mut self, scale: Option<f64>) {
        self.inner_cap_scale = scale;
    }

    /// Événement sur les GM d'un système vu par les masses-tests : multiplie par `factor` les GM de tous les membres et le GM
    /// de la planète seule (`member` = `None`, p. ex. retrait ou x 10 du barycentre), ou le GM du seul membre `member` (indice
    /// de l'anneau annexe, planète = 0). Sans cela les membres garderaient leur masse alors que `mu_S` a changé et le raccord
    /// ajouterait une force incohérente. S'applique aux `rebuild` suivants ; sans effet sur les sous-systèmes.
    pub fn scale_pb_gm(&mut self, barycentre: usize, member: Option<usize>, factor: f64) {
        for b in &mut self.builds {
            if b.source.global_index != barycentre {
                continue;
            }
            match member {
                None => {
                    b.pb.member_gm_m3_per_s2
                        .iter_mut()
                        .for_each(|g| *g *= factor);
                    b.pb.mu_planet_alone_m3_per_s2 *= factor;
                }
                Some(m) => {
                    b.pb.member_gm_m3_per_s2[m] *= factor;
                    if m == 0 {
                        b.pb.mu_planet_alone_m3_per_s2 *= factor;
                    }
                }
            }
        }
    }

    /// Pas du global depuis la création (rebuilds compris).
    pub fn global_steps(&self) -> u64 {
        self.global_steps_base + self.global.steps()
    }

    /// Instant de la région, s TDB (dernière cible demandée).
    pub fn time_tdb_s(&self) -> f64 {
        self.time_s
    }

    /// Temps validé des masses-tests (fin du dernier bloc), s TDB.
    pub fn validated_time_tdb_s(&self) -> f64 {
        self.prop.validated_time_tdb_s()
    }

    /// Octets d'une place de snapshot (ADR-0015, ADR-0029 § 4) : intégrateur global, états IAS15 des sous-systèmes (sans
    /// leurs anneaux), masses-tests (`TestMassSnapshot::bytes`).
    pub fn snapshot_bytes(&self) -> (usize, usize, usize) {
        (
            self.global.snapshot_bytes(),
            self.set.as_ref().map_or(0, SubsystemSet::snapshot_bytes),
            self.prop.snapshot().bytes(),
        )
    }

    fn push_global_step(&mut self) -> Result<(), String> {
        let started = Instant::now();
        self.global.step().map_err(sim)?;
        self.prop
            .push_polynomial(self.global.polynomial())
            .map_err(sim)?;
        self.times.global_s += started.elapsed().as_secs_f64();
        Ok(())
    }

    /// Étape 2 : les sous-systèmes avancent jusqu'au temps du global, puis leurs nouveaux polynômes rejoignent les anneaux
    /// annexes du propagateur.
    fn advance_subsystems(&mut self) -> Result<(), String> {
        let started = Instant::now();
        let t_global = self.global.time_tdb_s();
        let Some(set) = self.set.as_mut() else {
            return Ok(());
        };
        let tide = TideField {
            ring: self.prop.ring(),
            ring_origin_tdb_s: self.prop.grid_origin_tdb_s(),
            global_gm_m3_per_s2: &self.prop.config().gm_m3_per_s2,
            barycentre: 0,
            primary_1pn: Some(0),
        };
        set.advance_within(&tide, t_global).map_err(sim)?;
        self.times.subsystems_s += started.elapsed().as_secs_f64();
        let started = Instant::now();
        // Sans masse-test, personne ne lit les membres : rien à copier (les anneaux propres des systèmes suffisent).
        let copy_to_test_masses = !self.prop.is_empty();
        for (slot, sys) in set
            .systems()
            .iter()
            .enumerate()
            .filter(|_| copy_to_test_masses)
        {
            let ring = sys.ring();
            let end = &mut self.pushed_end_s[slot].1;
            let mut first = ring.len();
            while first > 0
                && ring
                    .entry(first - 1)
                    .is_some_and(|e| e.poly.t0_tdb_s >= *end - RING_TOLERANCE_S)
            {
                first -= 1;
            }
            for k in first..ring.len() {
                // Sans copie : l'anneau annexe tient l'entrée de l'anneau du sous-système (même polynôme, mêmes bits).
                let entry = ring.shared_entry(k).ok_or("anneau de sous-système")?;
                self.prop.push_member_entry(slot, entry).map_err(sim)?;
                *end = entry.poly.t0_tdb_s + entry.poly.dt_s;
            }
        }
        let copy_s = started.elapsed().as_secs_f64();
        self.times.other_s += copy_s;
        if copy_to_test_masses {
            self.times.member_copy_s += copy_s;
        }
        Ok(())
    }

    /// Les sous-systèmes couvrent `need` (fin de leurs anneaux annexes).
    fn subsystems_cover(&self, need: f64) -> bool {
        self.set.as_ref().is_none_or(|set| {
            set.systems()
                .iter()
                .all(|s| s.time_tdb_s() >= need - RING_TOLERANCE_S)
        })
    }

    /// Produit le global jusqu'à `need` et les sous-systèmes jusqu'à la couvrir (étapes 1 et 2 de § 2).
    fn produce_until(&mut self, need: f64) -> Result<(), String> {
        loop {
            while self.global.time_tdb_s() < need {
                self.push_global_step()?;
            }
            self.advance_subsystems()?;
            if self.subsystems_cover(need) {
                return Ok(());
            }
            // Un sous-système n'a pas assez de global devant lui : un pas global de plus (fonction de l'état seulement).
            self.push_global_step()?;
        }
    }

    fn prune(&mut self) {
        if !self.opts.prune {
            return;
        }
        let keep_from = self.prop.oldest_retained_tdb_s();
        self.prop.drop_ring_before(keep_from);
        if let Some(set) = self.set.as_mut() {
            set.drop_rings_before(keep_from);
        }
    }

    /// Avance jusqu'à `t_tdb_s` : le global et les sous-systèmes jusqu'à couvrir la fin du bloc qui le contient, les
    /// masses-tests par blocs entiers. Production et validation alternent bloc par bloc (mémoire bornée).
    ///
    /// # Errors
    /// Échec d'un intégrateur ou du propagateur.
    pub fn advance_to(&mut self, t_tdb_s: f64) -> Result<(), String> {
        loop {
            let step_to = t_tdb_s.min(self.prop.next_block_end_tdb_s());
            let need = self.prop.coverage_needed_tdb_s(step_to);
            self.produce_until(need)?;
            if step_to > self.prop.validated_time_tdb_s() {
                let started = Instant::now();
                self.prop.advance_validated_to(step_to).map_err(sim)?;
                self.times.test_masses_s += started.elapsed().as_secs_f64();
            }
            self.prune();
            if step_to >= t_tdb_s {
                self.time_s = t_tdb_s;
                return Ok(());
            }
        }
    }

    /// Coupe dure à `t_tdb_s` exactement pour les masses-tests (`propagate_exact_to`) ; le global et les sous-systèmes
    /// sont produits au-delà et lus sur leurs polynômes. À appeler quand l'instant commun précède `t_tdb_s`.
    ///
    /// # Errors
    /// Cible avant l'instant commun, échec d'intégration.
    pub fn cut_to(&mut self, t_tdb_s: f64) -> Result<(), String> {
        self.produce_until(t_tdb_s)?;
        let started = Instant::now();
        self.prop.propagate_exact_to(t_tdb_s).map_err(sim)?;
        self.times.test_masses_s += started.elapsed().as_secs_f64();
        self.time_s = t_tdb_s;
        Ok(())
    }

    /// État du global à `t_tdb_s` lu sur l'anneau (dernier pas qui le contient), GM et rayons de la table courante.
    ///
    /// # Errors
    /// Instant non couvert par l'anneau.
    pub fn global_state_at(&self, t_tdb_s: f64) -> Result<State, String> {
        let cfg = self.prop.config();
        let mut bodies = Vec::new();
        for j in 0..cfg.gm_m3_per_s2.len() {
            let (x, v) = self.prop.ring().body_state_at(t_tdb_s, j).map_err(sim)?;
            bodies.push(BodyState {
                position_m: x,
                velocity_m_per_s: v,
                gm_m3_per_s2: cfg.gm_m3_per_s2[j],
                radius_m: cfg.radius_m[j],
            });
        }
        Ok(State { t_tdb_s, bodies })
    }

    /// État barycentrique du sous-système `slot` à `t_tdb_s`, lu sur son anneau.
    ///
    /// # Errors
    /// Système inexistant ou instant non couvert.
    pub fn subsystem_state_at(&self, slot: usize, t_tdb_s: f64) -> Result<State, String> {
        let set = self.set.as_ref().ok_or("aucun sous-système")?;
        let sys = set.systems().get(slot).ok_or("sous-système inexistant")?;
        let mut bodies = Vec::new();
        for m in 0..sys.members() {
            let (x, v) = sys.ring().body_state_at(t_tdb_s, m).map_err(sim)?;
            bodies.push(BodyState {
                position_m: x,
                velocity_m_per_s: v,
                gm_m3_per_s2: sys.gm()[m],
                radius_m: 0.0,
            });
        }
        Ok(State { t_tdb_s, bodies })
    }

    /// Hachages D7 à `t_tdb_s` (instant commun aux deux régions comparées) : global lu sur l'anneau, sous-systèmes lus
    /// sur leurs anneaux, masses-tests à l'instant validé (`t_tdb_s` doit être le temps validé).
    ///
    /// # Errors
    /// Instant non couvert.
    pub fn hashes_at(&self, t_tdb_s: f64) -> Result<Hashes, String> {
        let global = state_hash(&self.global_state_at(t_tdb_s)?);
        let mut subs = Vec::new();
        for slot in 0..self.set.as_ref().map_or(0, |s| s.systems().len()) {
            subs.push(state_hash(&self.subsystem_state_at(slot, t_tdb_s)?));
        }
        let subsystems = combine_hashes(&subs);
        let tm = State {
            t_tdb_s: self.prop.validated_time_tdb_s(),
            bodies: (0..self.prop.len())
                .map(|i| {
                    let (x, v) = self.prop.validated_state(i);
                    BodyState {
                        position_m: x,
                        velocity_m_per_s: v,
                        gm_m3_per_s2: 0.0,
                        radius_m: 0.0,
                    }
                })
                .collect(),
        };
        let test_masses = state_hash(&tm);
        Ok(Hashes {
            global,
            subsystems,
            test_masses,
            all: combine_hashes(&[global, subsystems, test_masses]),
        })
    }

    /// Positions de tous les objets lus par la vue de publication à `t_tdb_s` (corps du global sauf les barycentres de
    /// systèmes vivants, plus les membres `r_B + rho`), ordre : global, puis membres par système. ADR-0029 § 7.
    ///
    /// # Errors
    /// Instant non couvert.
    pub fn read_positions(&self, t_tdb_s: f64, out: &mut Vec<[f64; 3]>) -> Result<(), String> {
        out.clear();
        let ring = self.prop.ring();
        for j in 0..self.prop.config().gm_m3_per_s2.len() {
            if self.live_barycentres.contains(&j) {
                continue;
            }
            out.push(ring.body_state_at(t_tdb_s, j).map_err(sim)?.0);
        }
        if let Some(set) = &self.set {
            for sys in set.systems() {
                let b = ring
                    .body_state_at(t_tdb_s, sys.barycentre())
                    .map_err(sim)?
                    .0;
                for m in 0..sys.members() {
                    let rho = sys.ring().body_state_at(t_tdb_s, m).map_err(sim)?.0;
                    out.push([b[0] + rho[0], b[1] + rho[1], b[2] + rho[2]]);
                }
            }
        }
        Ok(())
    }

    /// Reconstruit le global à `t_tdb_s` (le temps validé des masses-tests ou une coupe exacte) : événement `edit` sur
    /// l'état global (GM d'un corps, par exemple) et dissolution des systèmes de barycentre `dissolve`
    /// (lunes-et-aplatissement.md § 7, ADR-0029 § 4). Les masses-tests repartent à neuf de leur état exact (EF-20),
    /// `dt_max` est celui de la règle D61 sur l'état global seul (D110).
    ///
    /// # Errors
    /// Instant non couvert, système inconnu, échec d'intégrateur.
    pub fn rebuild(
        &mut self,
        t_tdb_s: f64,
        edit: impl FnOnce(&mut State),
        dissolve: &[usize],
    ) -> Result<RebuildReport, String> {
        let before = self.global_state_at(t_tdb_s)?;
        let gm_before: f64 = before.bodies.iter().map(|b| b.gm_m3_per_s2).sum();
        let mut state = before.clone();
        let (mut jump_m, mut jump_v, mut over_ulp) = (0.0_f64, 0.0_f64, 0.0_f64);
        let mut new_blocks = Vec::new();
        let mut gm_mismatch = 0.0_f64;
        for &bary in dissolve {
            let slot = self
                .live_barycentres
                .iter()
                .position(|b| *b == bary)
                .ok_or("système déjà dissous ou inconnu")?;
            let build = self
                .builds
                .iter()
                .find(|b| b.source.global_index == bary)
                .ok_or("système inconnu")?
                .clone();
            let rho = self.subsystem_state_at(slot, t_tdb_s)?;
            let (r_b, v_b) = (
                before.bodies[bary].position_m,
                before.bodies[bary].velocity_m_per_s,
            );
            let mut members = vec![bary];
            let mut member_sum = 0.0;
            for (m, body) in rho.bodies.iter().enumerate() {
                member_sum += body.gm_m3_per_s2;
                let (x, v) = (
                    std::array::from_fn::<f64, 3, _>(|c| r_b[c] + body.position_m[c]),
                    std::array::from_fn::<f64, 3, _>(|c| v_b[c] + body.velocity_m_per_s[c]),
                );
                for c in 0..3 {
                    let (dx, dv) = jump_of_sum(
                        r_b[c],
                        body.position_m[c],
                        x[c],
                        v_b[c],
                        body.velocity_m_per_s[c],
                        v[c],
                    );
                    jump_m = jump_m.max(dx.0);
                    jump_v = jump_v.max(dv.0);
                    over_ulp = over_ulp.max(dx.1).max(dv.1);
                }
                let new_body = BodyState {
                    position_m: x,
                    velocity_m_per_s: v,
                    gm_m3_per_s2: body.gm_m3_per_s2,
                    radius_m: 0.0,
                };
                if m == 0 {
                    state.bodies[bary] = BodyState {
                        radius_m: before.bodies[bary].radius_m,
                        ..new_body
                    };
                } else {
                    members.push(state.bodies.len());
                    state.bodies.push(new_body);
                }
            }
            gm_mismatch = gm_mismatch.max((member_sum - before.bodies[bary].gm_m3_per_s2).abs());
            new_blocks.push(BlockSystem {
                model: build.model.clone(),
                members,
            });
            self.set.as_mut().ok_or("aucun sous-système")?.remove(slot);
            self.live_barycentres.remove(slot);
            self.pushed_end_s.remove(slot);
        }
        edit(&mut state);
        let gm_after: f64 = state.bodies.iter().map(|b| b.gm_m3_per_s2).sum();
        self.dissolved.extend(new_blocks);
        // Nouveau global (reconstruction fraîche de l'IAS15, comme après un événement massif).
        let carried = self.global_steps();
        self.global = if self.dissolved.is_empty() {
            let mut g = Ias15::new(Ias15Config::default()).map_err(sim)?;
            g.reset(&state, forces_for(&state)).map_err(sim)?;
            Global::Plain(Box::new(g))
        } else {
            Global::Block(Box::new(
                BlockIntegrator::new(
                    &state,
                    forces_for(&state),
                    self.dissolved.clone(),
                    pandora_sim::constants::DEFAULT_EPS,
                )
                .map_err(sim)?,
            ))
        };
        self.global_steps_base = carried;
        let dt_max_s = self
            .dt_max_override_s
            .unwrap_or_else(|| test_mass_dt_max_s(&state.bodies, primary_of(&state)));
        let pb = (!self.live_barycentres.is_empty()).then(|| PbConfig {
            systems: self
                .live_barycentres
                .iter()
                .filter_map(|b| self.builds.iter().find(|x| x.source.global_index == *b))
                .map(|b| b.pb.clone())
                .collect(),
            inner_cap_scale: self.inner_cap_scale,
            quadrupole_far: QUADRUPOLE_FAR.load(std::sync::atomic::Ordering::Relaxed),
        });
        let tm: (Vec<[f64; 3]>, Vec<[f64; 3]>) = (0..self.prop.len())
            .map(|i| self.prop.validated_state(i))
            .unzip();
        let config = testmass_config(&state, dt_max_s, self.opts.threads, pb);
        self.prop =
            TestMassPropagator::new(TestMassSet::from_states(&tm.0, &tm.1).map_err(sim)?, config)
                .map_err(sim)?;
        // Les polynômes déjà produits des sous-systèmes vivants rejoignent le nouvel anneau annexe.
        if let Some(set) = self.set.as_ref().filter(|_| !self.prop.is_empty()) {
            for (slot, sys) in set.systems().iter().enumerate() {
                let ring = sys.ring();
                let mut end = t_tdb_s;
                for k in 0..ring.len() {
                    let Some(e) = ring.shared_entry(k) else {
                        continue;
                    };
                    if e.poly.t0_tdb_s + e.poly.dt_s > t_tdb_s {
                        self.prop.push_member_entry(slot, e).map_err(sim)?;
                        end = e.poly.t0_tdb_s + e.poly.dt_s;
                    }
                }
                self.pushed_end_s[slot].1 = end;
            }
        }
        self.time_s = t_tdb_s;
        Ok(RebuildReport {
            max_position_jump_m: jump_m,
            max_velocity_jump_m_per_s: jump_v,
            max_jump_over_half_ulp: over_ulp,
            gm_sum_before: gm_before,
            gm_sum_after: gm_after,
            gm_system_mismatch_m3_per_s2: gm_mismatch,
            dt_max_days: dt_max_s / 86_400.0,
            global_bodies: state.bodies.len(),
        })
    }
}

/// Écart d'une addition `a + b = s` à la somme exacte (par `two_sum`) : `((|écart|, écart en ulp(s)), ...)` pour la
/// position puis la vitesse. Une addition IEEE correctement arrondie donne au plus 0,5 ulp (TOL-69).
fn jump_of_sum(xa: f64, xb: f64, xs: f64, va: f64, vb: f64, vs: f64) -> ((f64, f64), (f64, f64)) {
    let one = |a: f64, b: f64, s: f64| {
        let bb = s - a;
        let err = (a - (s - bb)) + (b - bb);
        let ulp = f64::from_bits(s.abs().to_bits() + 1) - s.abs();
        (err.abs(), if ulp > 0.0 { err.abs() / ulp } else { 0.0 })
    };
    (one(xa, xb, xs), one(va, vb, vs))
}

#[cfg(test)]
mod tests {
    use super::super::data::{default_data_root, load_horizons, load_scene};
    use super::super::systems::build_all;
    use super::*;

    const DAY: f64 = 86_400.0;

    fn fixtures() -> (Scene, Vec<SystemBuild>) {
        (
            load_scene(&default_data_root()).unwrap(),
            build_all(&load_horizons().unwrap()).unwrap(),
        )
    }

    fn few_test_masses() -> (Vec<[f64; 3]>, Vec<[f64; 3]>) {
        // Quelques masses-tests autour de Jupiter (sous R_PB) et dans la ceinture.
        let (scene, _) = fixtures();
        let sun = &scene.bodies[0];
        let jup = &scene.bodies[6];
        let mut xs = Vec::new();
        let mut vs = Vec::new();
        for k in 0..6 {
            let phase = 0.9 * k as f64;
            let r = 0.4e12 + 0.1e12 * k as f64;
            let v = (sun.gm_m3_per_s2 / r).sqrt();
            xs.push([
                jup.position_m[0] + r * phase.cos(),
                jup.position_m[1] + r * phase.sin(),
                jup.position_m[2],
            ]);
            vs.push([
                jup.velocity_m_per_s[0] - v * phase.sin() * 0.0 + 100.0,
                jup.velocity_m_per_s[1] + 50.0,
                jup.velocity_m_per_s[2],
            ]);
        }
        (xs, vs)
    }

    fn opts(subsystems: bool, threads: usize) -> RegionOptions {
        RegionOptions {
            subsystems,
            threads,
            prune: true,
        }
    }

    #[test]
    fn the_global_hash_is_the_same_with_and_without_the_subsystems() {
        let (scene, builds) = fixtures();
        // Sans masse-test : les anneaux annexes ne sont pas lus (une masse-test sous R_PB les exigerait).
        let tm = (Vec::new(), Vec::new());
        let target = T0_TDB_S + 70.0 * DAY;
        let mut with = Region::new(&scene, &builds, &tm, opts(true, 1)).unwrap();
        let mut without = Region::new(&scene, &builds, &tm, opts(true, 1)).unwrap();
        // « Sans avance » : même global E1.2 (GM = mu_S), sous-systèmes jamais avancés.
        without.set = None;
        with.advance_to(target).unwrap();
        without.advance_to(target).unwrap();
        let t = with.validated_time_tdb_s();
        assert_eq!(t, without.validated_time_tdb_s());
        assert_eq!(
            with.hashes_at(t).unwrap().global,
            without.hashes_at(t).unwrap().global
        );
        // Les masses-tests, elles, voient les membres seulement quand l'anneau annexe existe : hors sujet ici.
        assert!(with.global_steps() > 20);
    }

    #[test]
    fn the_region_hash_does_not_depend_on_the_thread_count() {
        let (scene, builds) = fixtures();
        let tm = few_test_masses();
        let target = T0_TDB_S + 70.0 * DAY;
        let hash = |threads: usize| {
            let mut r = Region::new(&scene, &builds, &tm, opts(true, threads)).unwrap();
            r.advance_to(target).unwrap();
            r.hashes_at(r.validated_time_tdb_s()).unwrap().all
        };
        let reference = hash(1);
        for threads in [2, 3, 6] {
            assert_eq!(hash(threads), reference, "{threads} fils");
        }
    }

    #[test]
    fn dissolution_keeps_the_gm_sum_and_adds_the_four_moons() {
        let (scene, builds) = fixtures();
        let tm = few_test_masses();
        let mut r = Region::new(&scene, &builds, &tm, opts(true, 1)).unwrap();
        let t_d = T0_TDB_S + 64.0 * DAY;
        r.advance_to(t_d).unwrap();
        assert_eq!(r.validated_time_tdb_s(), t_d);
        let report = r.rebuild(t_d, |_| {}, &[6]).unwrap();
        assert_eq!(report.global_bodies, 14 + 4);
        assert_eq!(report.gm_system_mismatch_m3_per_s2, 0.0);
        assert!((report.gm_sum_after / report.gm_sum_before - 1.0).abs() < 1e-14);
        assert!(report.max_jump_over_half_ulp <= 0.5, "{report:?}");
        // Le global dissous continue, les quatre autres sous-systèmes aussi.
        r.advance_to(t_d + 40.0 * DAY).unwrap();
        assert_eq!(r.subsystems().unwrap().systems().len(), 4);
        assert!(r.dissolved.len() == 1);
    }

    #[test]
    fn read_positions_returns_the_twenty_six_bodies_of_e1_2() {
        let (scene, builds) = fixtures();
        let mut r = Region::new(&scene, &builds, &(Vec::new(), Vec::new()), opts(true, 1)).unwrap();
        r.advance_to(T0_TDB_S + 40.0 * DAY).unwrap();
        let mut out = Vec::new();
        r.read_positions(T0_TDB_S + 33.0 * DAY, &mut out).unwrap();
        // 14 - 5 barycentres + 5 planètes + 12 lunes (D99, D112).
        assert_eq!(out.len(), 26);
    }

    /// Retrait du Soleil : le 1PN solaire est coupé (global et masses-tests), la région continue d'avancer.
    #[test]
    fn removing_the_sun_switches_the_solar_1pn_off_and_the_region_still_runs() {
        let (scene, builds) = fixtures();
        let tm = few_test_masses();
        let mut r = Region::new(&scene, &builds, &tm, opts(true, 1)).unwrap();
        let t_e = T0_TDB_S + 60.0 * DAY;
        r.advance_to(t_e - 40.0 * DAY).unwrap();
        r.cut_to(t_e).unwrap();
        r.rebuild(t_e, |state| state.bodies[0].gm_m3_per_s2 = 0.0, &[])
            .unwrap();
        r.advance_to(t_e + 30.0 * DAY).unwrap();
        r.cut_to(t_e + 70.0 * DAY).unwrap();
        assert!(r.global_state_at(t_e + 70.0 * DAY).is_ok());
    }
}
