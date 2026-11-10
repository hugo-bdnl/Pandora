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
//! Hors de ce lot : détection et conséquences des contacts (lot P6). Une masse-test sur la surface d'un corps massif
//! rend une erreur de simulation explicite.

use std::any::Any;
use std::collections::VecDeque;

use pandora_events::Change;
use pandora_model::{CategoryId, DynamicsRole, Fidelity, ModelId, PropertyKey, StateVector, keys};
use pandora_sim::constants::{
    CORRECTOR_MAX_ITERATIONS, CORRECTOR_THRESHOLD, ENCOUNTER_ETA, JULIAN_YEAR_S,
    STEP_SAFETY_FACTOR, TEST_MASS_DT_MAX_S, TEST_MASS_LEVEL_MAX,
};
use pandora_sim::integrator::step_natural;
use pandora_sim::{
    BodyState, Contact, ForceModel, Ias15, Ias15Config, Integrator, SimError, State, StepParams,
    TestMassConfig, TestMassField, TestMassPropagator, TestMassSet, TestMassSnapshot,
};

use super::{
    FieldReport, MassiveApplied, MassiveEdit, PropagatorSnapshot, RebuildContext, RegionPropagator,
    check_advance, check_finite_state, hash_f64, hash_state, hash_u64, invalid,
};
use crate::error::WorldError;
use crate::world::RegionBuild;

#[path = "nbody_massive.rs"]
mod massive;
#[cfg(test)]
#[path = "nbody_tests.rs"]
mod tests;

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

/// Un intégrateur massif qu'on sait recréer depuis sa configuration (ADR-0021, préalables P5d) : le snapshot d'une
/// région N-corps porte cette configuration, `instantiate` en tire un intégrateur neuf puis y restaure l'état. Aucune
/// valeur par défaut : ce qui n'est pas dans le snapshot est une erreur, pas un repli.
pub trait RebuildableIntegrator: Integrator + Sized {
    /// Configuration propre à l'instance (hors état restauré par `Integrator::restore`).
    type Config: Clone + Send + Sync + 'static;
    /// Configuration de cette instance.
    fn rebuild_config(&self) -> Self::Config;
    /// Intégrateur neuf, non initialisé (`restore` l'initialise).
    ///
    /// # Errors
    /// Configuration refusée par l'intégrateur.
    fn rebuild(config: &Self::Config) -> Result<Self, SimError>;
}

impl RebuildableIntegrator for Ias15 {
    type Config = Ias15Config;

    fn rebuild_config(&self) -> Ias15Config {
        self.config()
    }

    fn rebuild(config: &Ias15Config) -> Result<Self, SimError> {
        Ias15::new(*config)
    }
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
}

/// Snapshot en un point de synchronisation `t_S` : massif = état de reprise au début du pas qui contient `t_S`
/// (ADR-0009 règle 7) ; masses-tests = état commun à `t_S`. Les trois premiers champs sont obligatoires.
///
/// `time_tdb_s` (ajout au contrat) est l'instant de la région à la prise du snapshot : `restore` y revient en
/// rejouant le massif et les blocs depuis `t_S`. `locals` (ajout au contrat) est la correspondance indice local ->
/// corps massif / masse-test à cet instant : `restore` la rétablit (ajouts et retraits de masses-tests compris).
///
/// Lot P5b (ADR-0021, Préalables ; evenements-corps-massifs.md § 8, E3) : le snapshot porte le CHAMP complet, champs
/// obligatoires, jamais de défaut : `field` (GM, rayons, primaire, 1PN des masses-tests), `forces` (noyau et 1PN du
/// massif) et `massive_template`. `dt_max`, `epsilon` et `t_g` sont dans `test_masses`. Un événement massif change
/// le nombre de corps : sans ces champs, annuler un retrait laisserait les masses-tests sur le mauvais champ.
///
/// Lot P5d (ADR-0021, préalables) : il porte aussi de quoi INSTANCIER un propagateur neuf (`integrator`,
/// `shared_level_max`, `retained_spans`), pour restaurer une région dont le propagateur vivant n'est pas du même type.
pub struct NBodySnapshot<I: RebuildableIntegrator> {
    pub massive: I::Snapshot,
    pub test_masses: TestMassSnapshot,
    pub params: StepParams,
    pub time_tdb_s: f64,
    locals: Vec<Local>,
    field: TestMassField,
    forces: ForceModel,
    massive_template: Vec<BodyState>,
    integrator: I::Config,
    shared_level_max: u32,
    retained_spans: usize,
}

impl<I: RebuildableIntegrator> NBodySnapshot<I> {
    /// Champ massif des masses-tests porté par le snapshot.
    pub fn field(&self) -> &TestMassField {
        &self.field
    }

    /// Modèle de forces du massif porté par le snapshot.
    pub fn forces(&self) -> ForceModel {
        self.forces
    }

    /// Gabarit des corps massifs porté par le snapshot.
    pub fn massive_template(&self) -> &[BodyState] {
        &self.massive_template
    }

    /// `dt_max` des masses-tests porté par le snapshot, s.
    pub fn dt_max_s(&self) -> f64 {
        self.test_masses.dt_max_s()
    }
}

impl<I: RebuildableIntegrator + 'static> NBodySnapshot<I> {
    /// Région N-corps neuve, de la forme du snapshot (paramètres de pas, champ, forces, gabarit et configuration de
    /// l'intégrateur portés par le snapshot ; `ctx` : fragments de masses-tests et catégories admises, qui viennent du
    /// monde), puis le `restore` existant. Rien n'est lu d'une région vivante.
    ///
    /// # Errors
    /// Snapshot incohérent (champ invalide, indices locaux, paramètres de pas), échec de création de l'intégrateur ou
    /// du propagateur de masses-tests, échec du rejeu jusqu'à l'instant du snapshot.
    pub fn instantiate_region(&self, ctx: &RebuildContext) -> Result<NBodyRegion<I>, WorldError>
    where
        I::Snapshot: Sync,
    {
        let massive = I::rebuild(&self.integrator).map_err(sim)?;
        let mut config = TestMassConfig::new(
            self.field.gm_m3_per_s2.clone(),
            self.field.radius_m.clone(),
            self.field.primary,
            self.field.solar_1pn,
            self.params.clone(),
        );
        config.shards = ctx.shards.max(1);
        config.shared_level_max = self.shared_level_max;
        config.retained_spans = self.retained_spans;
        let propagator = TestMassPropagator::new(TestMassSet::empty(), config).map_err(sim)?;
        let mut region = NBodyRegion {
            massive,
            forces: self.forces,
            time_tdb_s: self.time_tdb_s,
            locals: Vec::new(),
            massive_template: self.massive_template.clone(),
            test_mass_categories: ctx.test_mass_categories.clone(),
            propagator,
            resume: VecDeque::new(),
        };
        RegionPropagator::restore(&mut region, self)?;
        Ok(region)
    }
}

impl<I: RebuildableIntegrator + 'static> PropagatorSnapshot for NBodySnapshot<I>
where
    I::Snapshot: Sync,
{
    fn fidelity(&self) -> Option<Fidelity> {
        Some(Fidelity::NBody)
    }

    fn instantiate(&self, ctx: &RebuildContext) -> Result<Box<dyn RegionPropagator>, WorldError> {
        Ok(Box::new(self.instantiate_region(ctx)?))
    }

    /// Octets occupés, tas compris : états de reprise des masses-tests, paramètres de pas, snapshot de
    /// l'intégrateur massif (`Integrator::snapshot_bytes`) et correspondance des indices locaux (mesure d'ADR-0015).
    fn bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.test_masses.bytes()
            + I::snapshot_bytes(&self.massive)
            + self.locals.capacity() * std::mem::size_of::<Local>()
            + (self.field.gm_m3_per_s2.capacity() + self.field.radius_m.capacity())
                * std::mem::size_of::<f64>()
            + self.massive_template.capacity() * std::mem::size_of::<BodyState>()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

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
        Ok(Self {
            massive: integrator,
            forces,
            time_tdb_s: t0,
            locals,
            massive_template: template,
            test_mass_categories: build.test_mass_categories.clone(),
            propagator,
            resume,
        })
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

    /// Produit le massif jusqu'à couvrir la validation de `t`, puis valide les masses-tests par blocs entiers.
    ///
    /// Production et validation alternent bloc par bloc (puis élagage) : la mémoire (anneau, états de reprise) reste
    /// bornée par la fenêtre retenue quelle que soit la longueur de l'avance. Les pas massifs sont naturels et les
    /// blocs ceux de la grille : les bits sont ceux d'une production en un seul tenant.
    fn advance_inner(&mut self, t_tdb_s: f64) -> Result<(), WorldError> {
        loop {
            let step_to = t_tdb_s.min(self.propagator.next_block_end_tdb_s());
            let need = if self.propagator.is_empty() {
                step_to
            } else {
                self.propagator.coverage_needed_tdb_s(step_to)
            };
            while self.massive.time_tdb_s() < need {
                self.produce_step()?;
            }
            self.propagator.advance_validated_to(step_to).map_err(sim)?;
            self.prune();
            if step_to >= t_tdb_s {
                return Ok(());
            }
        }
    }

    /// Un pas massif naturel, copié dans l'anneau, avec l'état de reprise de son début.
    fn produce_step(&mut self) -> Result<(), WorldError> {
        let before = (self.massive.time_tdb_s(), self.massive.snapshot());
        step_natural(&mut self.massive).map_err(sim)?;
        self.propagator
            .push_polynomial(self.massive.step_polynomial())
            .map_err(sim)?;
        self.resume.push_back(before);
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

    /// Synchronisation dure à `t_e` exact (ADR-0009 règle 6 ; événement massif, impact) : le massif est repris du pas
    /// qui contient `t_e` puis coupé à `t_e` (EF-14), les masses-tests repartent de l'état commun qui précède et sont
    /// propagées jusqu'à `t_e` avec une coupe exacte. Avec `reset_predictors` (le champ de force devient
    /// discontinu), le prédicteur du massif et celui de toutes les masses-tests sont réinitialisés. La grille est
    /// ré-ancrée en `t_e`. Aucun événement n'est appliqué ici : l'appelant modifie ensuite l'état ou les
    /// paramètres du massif s'il y a lieu.
    ///
    /// # Errors
    /// `t_e` antérieur à l'instant courant ou à ce que la fenêtre retenue permet de reprendre, échec numérique.
    pub fn hard_sync(&mut self, t_e_tdb_s: f64, reset_predictors: bool) -> Result<(), WorldError> {
        check_advance(self.time_tdb_s, t_e_tdb_s)?;
        // Écart E1 (evenements-corps-massifs.md § 8) : le massif doit d'abord avoir atteint `t_e` par PAS NATURELS (ce
        // que fait `advance_to`), sinon `step_toward` couperait en deux un reste dans `(dt, 2 dt)` et la suite des pas
        // dépendrait de la cadence de production. Il est ensuite repris du pas naturel qui contient `t_e`.
        while self.massive.time_tdb_s() < t_e_tdb_s {
            self.produce_step()?;
        }
        // Masses-tests : retour à l'état commun qui commence le bloc de t_e, l'anneau est conservé.
        let tm_snapshot = self.propagator.snapshot_at(t_e_tdb_s).map_err(sim)?;
        // Massif : reprise du pas qui contient t_e si l'intégrateur est déjà au-delà.
        if self.massive.time_tdb_s() > t_e_tdb_s {
            let index = self
                .resume
                .iter()
                .rposition(|(t, _)| *t <= t_e_tdb_s)
                .ok_or(WorldError::OutOfRange(t_e_tdb_s))?;
            let (t_start, snapshot) = {
                let entry = &self.resume[index];
                (entry.0, entry.1.clone())
            };
            self.resume.truncate(index);
            self.massive.restore(&snapshot);
            self.propagator.truncate_ring_from(t_start);
        }
        self.propagator.rewind_to(&tm_snapshot);
        while self.massive.time_tdb_s() < t_e_tdb_s {
            let before = (self.massive.time_tdb_s(), self.massive.snapshot());
            self.massive.step_toward(t_e_tdb_s).map_err(sim)?;
            self.propagator
                .push_polynomial(self.massive.step_polynomial())
                .map_err(sim)?;
            self.resume.push_back(before);
        }
        self.propagator.propagate_exact_to(t_e_tdb_s).map_err(sim)?;
        if reset_predictors {
            let state = self.massive.state();
            self.massive.reset(&state, self.forces).map_err(sim)?;
            self.propagator.reset_predictors();
        }
        self.propagator.reanchor(t_e_tdb_s).map_err(sim)?;
        self.propagator.truncate_ring_from(f64::NEG_INFINITY);
        self.resume.clear();
        self.resume
            .push_back((self.massive.time_tdb_s(), self.massive.snapshot()));
        self.time_tdb_s = t_e_tdb_s;
        Ok(())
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
    /// masses-tests par blocs entiers. Aucun contact n'est rendu (lot P6).
    ///
    /// NON atomique : en cas d'erreur, les blocs déjà validés restent acquis (massif et masses-tests avancés au-delà de
    /// `time_tdb_s`, qui reste l'ancien instant). Les appelants ne supposent pas « tout ou rien » : l'hôte s'arrête
    /// (`Fatal`) et `rebuild` / `submit_with_progress` / `cancel_with_progress` restaurent leur capture de secours.
    fn advance_to(&mut self, t_tdb_s: f64) -> Result<Vec<Contact>, WorldError> {
        check_advance(self.time_tdb_s, t_tdb_s)?;
        self.advance_inner(t_tdb_s)?;
        self.time_tdb_s = t_tdb_s;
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
        NBodyRegion::apply_massive(self, t_e_tdb_s, edits)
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
                let gm = object
                    .properties
                    .get(&PropertyKey::new(keys::GM))
                    .map_or(0.0, |q| q.value_si);
                if gm > 0.0 {
                    return Err(invalid(
                        "région N-corps : un objet de GM > 0 est un corps massif (lots P5 et P6)",
                    ));
                }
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
                while self.massive.time_tdb_s() < validated {
                    self.produce_step()?;
                }
                let j = self
                    .propagator
                    .add_particle(self.time_tdb_s, state.position_m, state.velocity_m_per_s)
                    .map_err(sim)?;
                self.locals.push(Local::TestMass(j));
            }
            Change::AddObject { state: None, .. } => {
                return Err(invalid(
                    "région N-corps : un objet ajouté doit porter un état",
                ));
            }
            Change::RemoveObject { .. } => {
                let (i, j) = test_mass(local, self)?;
                self.propagator.remove_particle(j).map_err(sim)?;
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
        self.propagator.restore(&snapshot.test_masses);
        self.locals.clone_from(&snapshot.locals);
        self.resume.clear();
        self.time_tdb_s = snapshot.test_masses.time_tdb_s();
        self.advance_inner(snapshot.time_tdb_s)?;
        self.time_tdb_s = snapshot.time_tdb_s;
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
