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
use std::sync::Arc;

use pandora_events::Change;
use pandora_model::{CategoryId, DynamicsRole, Fidelity, ModelId, StateVector};
use pandora_sim::constants::{
    CORRECTOR_MAX_ITERATIONS, CORRECTOR_THRESHOLD, ENCOUNTER_ETA, JULIAN_YEAR_S,
    STEP_SAFETY_FACTOR, TEST_MASS_DT_MAX_S, TEST_MASS_LEVEL_MAX,
};
use pandora_sim::integrator::step_natural;
use pandora_sim::{
    BodyState, Contact, ForceModel, Integrator, SimError, State, StepParams, TestMassConfig,
    TestMassField, TestMassPropagator, TestMassSet, earliest_contact_with_shapes,
};

use super::read_view;
use super::{
    ContactResolution, FieldReport, MassiveApplied, MassiveEdit, Occurrence, OccurrenceScan,
    PropagatorSnapshot, RegionPropagator, RegionReadView, check_advance, check_finite_state,
    contact_props_of, hash_f64, hash_state, hash_u64, invalid,
};
use crate::error::WorldError;
use crate::world::RegionBuild;

#[path = "nbody_aim.rs"]
mod aim;
#[path = "nbody_codec.rs"]
mod codec;
#[cfg(test)]
#[path = "nbody_codec_tests.rs"]
mod codec_tests;
#[cfg(test)]
#[path = "nbody_codec_v2_tests.rs"]
mod codec_v2_tests;
#[path = "nbody_contacts.rs"]
mod contacts;
#[path = "nbody_hierarchy.rs"]
mod hierarchy;
#[path = "nbody_load_check.rs"]
mod load_check;
#[path = "nbody_lot1f_tests.rs"]
#[cfg(test)]
mod lot1f_tests;
#[path = "nbody_lot1h_tests.rs"]
#[cfg(test)]
mod lot1h_tests;
#[path = "nbody_massive.rs"]
mod massive;
#[path = "nbody_member_edit.rs"]
mod member_edit;
#[path = "nbody_moons.rs"]
mod moons;
#[path = "nbody_replay.rs"]
mod replay;
#[cfg(test)]
#[path = "nbody_replay_tests.rs"]
mod replay_tests;
#[path = "nbody_snapshot.rs"]
mod snapshot;
#[path = "nbody_subsystems.rs"]
mod subsystems;
#[path = "nbody_subsystems_check.rs"]
mod subsystems_check;
#[path = "nbody_suspend.rs"]
mod suspend;
#[cfg(test)]
#[path = "nbody_tests.rs"]
mod tests;
#[path = "nbody_tidal.rs"]
mod tidal;

/// Identifiant de modèle publié dans `SelectedState::model` (badge « dérivé » des états calculés).
pub const MODEL_ID: &str = "ias15-nbody";

/// Identifiant d'un indice massif sans objet (barycentre d'un système, ADR-0029 § 1) : aucun objet n'a cet identifiant (les
/// objets du jeu de données sont sous `FIRST_RUNTIME_OBJECT_ID`, ceux de l'exécution sous `MAX_USER_IDENTIFIER`).
pub(super) const NO_OBJECT: pandora_model::ObjectId = pandora_model::ObjectId(u64::MAX);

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

pub use replay::ReplayBudget;
pub use snapshot::{NBodySnapshot, RebuildableIntegrator};
pub(crate) use subsystems::cluster_dissolves;

pub(crate) use codec::{
    CODEC, VERSION as CODEC_VERSION, VERSION_BEFORE_4B, VERSION_WITH_NON_GRAVITY,
};

/// Décode un `NBodySnapshot<Ias15>` de la version 4 : la version 3, puis les forces des visiteurs.
pub(crate) fn decode_snapshot_with_non_gravity(
    r: &mut pandora_sim::codec::ByteReader<'_>,
    budget: &Arc<ReplayBudget>,
) -> Result<Box<dyn PropagatorSnapshot>, SimError> {
    let mut snapshot = NBodySnapshot::<pandora_sim::Ias15>::decode_ias15(r, budget)?;
    snapshot.decode_non_gravity(r)?;
    Ok(Box::new(snapshot))
}

/// Décode un `NBodySnapshot<Ias15>` (codec "nbody-ias15", version déjà contrôlée par l'appelant).
pub(crate) fn decode_snapshot(
    r: &mut pandora_sim::codec::ByteReader<'_>,
    budget: &Arc<ReplayBudget>,
) -> Result<Box<dyn PropagatorSnapshot>, SimError> {
    Ok(Box::new(NBodySnapshot::<pandora_sim::Ias15>::decode_ias15(
        r, budget,
    )?))
}

/// Ce que désigne un indice local.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Local {
    /// Indice dans l'état de l'intégrateur massif.
    Massive(usize),
    /// Indice dans le jeu du propagateur de masses-tests.
    TestMass(usize),
    /// Membre d'un sous-système (lot 1d, ADR-0029 § 1) : `system` est le rang du système dans `SystemsContext::defs`,
    /// `member` son rang (0 : la planète). Il n'est PAS dans l'état massif : sa position est `r_B + rho`. À la dissolution du
    /// système, l'indice local devient `Massive`.
    Member { system: usize, member: usize },
    /// Masse-test retirée du calcul pendant une avance longue (ADR-0033 § 3). Jamais écrite dans un fichier.
    Parked,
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
    /// Budget de rejeu du chargement d'un fichier, partagé par toutes les régions du fichier (`None` hors rejeu d'un
    /// snapshot décodé : voir `nbody_replay.rs`).
    replay_budget: Option<Arc<ReplayBudget>>,
    /// Sous-systèmes planétocentriques (lot 1d d'E1.2, `nbody_subsystems.rs`) : `None` pour la scène d'E1.1 et pour les
    /// régions construites sans eux (chemin d'un seul bloc, bit à bit celui d'avant).
    subs: Option<subsystems::Subsystems>,
    /// Planètes aplaties sans système vivant (Terre, Mars, Mercure ; lot 1h) : constantes de leur ellipsoïde de collision, tenues
    /// indépendamment de `subs` (région sans sous-système, système non reformé, snapshot sans `systems`). Hors hachage.
    flat_planets: Arc<Vec<crate::solar_systems::FlatPlanet>>,
    /// Couples (planète, lune) en indices locaux observés pour la notification « lune non liée » hors sous-système (D137, EF-45 ;
    /// `nbody_moons.rs`), réglés par le monde avant chaque balayage et chaque événement massif. Hors hachage, hors snapshot :
    /// observation seule, aucune trajectoire n'en dépend.
    moon_watch: Vec<(usize, usize)>,
    /// Franchissements constatés par une coupe dure avant que l'anneau ne soit vidé (`nbody_moons.rs`), rendus au balayage suivant
    /// ou à l'événement massif. Hors hachage, hors snapshot : effacé par `restore`.
    moon_cut: Vec<moons::MoonCrossing>,
}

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
        // Sous-systèmes (lot 1d) : la planète d'un système tient la place de son barycentre dans l'état massif (corps SANS
        // objet, GM `GM_B^glob` (GM système de DE440 = `mu_S + δ_B`, § 4.2), rayon nul : un contact avec lui n'aurait pas d'objet), ses lunes n'y sont pas (ADR-0029 § 1).
        let systems = build.systems.as_ref();
        let mut barycentres: Vec<(usize, usize)> = Vec::new(); // (rang du système, indice massif)
        // Identifiant de chaque indice massif ; `NO_OBJECT` pour un barycentre (champ des corps aplatis).
        let mut massive_ids: Vec<pandora_model::ObjectId> = Vec::new();
        for body in &build.bodies {
            let member = systems.and_then(|s| {
                s.context
                    .member_of(body.id)
                    .filter(|(rank, _)| s.systems.iter().any(|b| b.system == *rank))
            });
            match (body.role, member) {
                (DynamicsRole::Massive, Some((system, member))) => {
                    locals.push(Local::Member { system, member });
                    if member == 0 {
                        let sb = systems
                            .and_then(|s| s.systems.iter().find(|b| b.system == system))
                            .ok_or_else(|| {
                                invalid("région N-corps : système sans conditions initiales")
                            })?;
                        barycentres.push((system, massive.len()));
                        massive_ids.push(NO_OBJECT);
                        massive.push(BodyState {
                            position_m: sb.barycentre.position_m,
                            velocity_m_per_s: sb.barycentre.velocity_m_per_s,
                            gm_m3_per_s2: sb.global_gm_m3_per_s2,
                            // Rayon de la planète : le contact du global avec un système est le contact avec sa planète
                            // (le barycentre en est à moins de quelques 10^5 m, `local_of_massive` la désigne).
                            radius_m: systems
                                .map_or(0.0, |s| s.context.defs[system].planet_radius_m),
                        });
                    }
                }
                (DynamicsRole::Massive, None) => {
                    locals.push(Local::Massive(massive.len()));
                    massive_ids.push(body.id);
                    massive.push(BodyState {
                        position_m: body.state.position_m,
                        velocity_m_per_s: body.state.velocity_m_per_s,
                        gm_m3_per_s2: body.gm_m3_per_s2,
                        radius_m: body.radius_m,
                    });
                }
                (DynamicsRole::TestMass, Some(_)) | (DynamicsRole::Static, Some(_)) => {
                    return Err(invalid(format!(
                        "région N-corps : l'objet {} est membre d'un système mais n'est pas massif",
                        body.id.0
                    )));
                }
                (DynamicsRole::TestMass, None) => {
                    check_finite_state(&body.state)?;
                    locals.push(Local::TestMass(positions.len()));
                    positions.push(body.state.position_m);
                    velocities.push(body.state.velocity_m_per_s);
                }
                (DynamicsRole::Static, None) => {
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
        // Corps aplatis : avec des sous-systèmes, la mise en page massive n'est plus celle des 26 objets (les barycentres n'ont
        // pas d'objet) : le champ est recomposé ici, la planète d'un système n'y entre pas (son J2 est celui du sous-système,
        // vu des masses-tests par la règle P-B). Sans sous-système : celui de `RegionBuild`, bit à bit comme avant.
        let zonal = match systems {
            Some(s) => crate::zonal::zonal_field_for_ids(&massive_ids, &s.context.oblate)?,
            None => build.zonal.clone(),
        };
        integrator.set_zonal(zonal).map_err(sim)?;
        integrator.set_force_threads(shards.max(1)).map_err(sim)?;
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
        config.zonal = integrator.zonal();
        let subs = match systems {
            Some(s) => Some(Self::build_subsystems(
                s,
                &barycentres,
                &initial.bodies,
                primary,
                t_grid,
                shards,
                &mut config,
            )?),
            None => None,
        };
        let set = TestMassSet::from_states(&positions, &velocities).map_err(sim)?;
        let mut propagator = TestMassPropagator::new(set, config).map_err(sim)?;
        // Avant la propagation de l'ancre à T0 : la force agit dès le départ.
        if build.non_gravity.len() > pandora_sim::testmass::MAX_NON_GRAVITY_FORCES {
            return Err(invalid(
                "région N-corps : trop de forces non gravitationnelles",
            ));
        }
        for (id, force) in &build.non_gravity {
            let index = build.bodies.iter().position(|b| b.id == *id);
            if let Some(&Local::TestMass(j)) = index.and_then(|i| locals.get(i)) {
                propagator
                    .set_particle_non_gravity(j, Some(*force))
                    .map_err(sim)?;
            }
        }
        let mut resume = VecDeque::new();
        resume.push_back((integrator.time_tdb_s(), integrator.snapshot()));
        let mut region = Self {
            massive: integrator,
            forces,
            time_tdb_s: t_grid,
            locals,
            massive_template: template,
            test_mass_categories: build.test_mass_categories.clone(),
            propagator,
            resume,
            massive_contact: None,
            replay_budget: None,
            tidal: Vec::new(),
            subs,
            flat_planets: Arc::clone(&build.flat_planets),
            moon_watch: Vec::new(),
            moon_cut: Vec::new(),
        };
        // Formes aplaties des planètes à systèmes (contacts sur l'ellipsoïde, lot 1f).
        region.refresh_shapes()?;
        // De l'ancre à T0 : pas naturels, le dernier coupé à T0 exactement (EF-14) ; les sous-systèmes avancent dans le champ
        // du global puis sont coupés à T0 (point de synchronisation).
        let has_consumers = !region.propagator.is_empty() || region.subs.is_some();
        while region.massive.time_tdb_s() < t0 {
            region.massive.step_toward(t0).map_err(sim)?;
            if has_consumers {
                region
                    .propagator
                    .push_polynomial(region.massive.step_polynomial())
                    .map_err(sim)?;
            }
        }
        if region.subs.is_some() {
            region.advance_subsystems()?;
            region.cut_subsystems_to(t0)?;
        }
        if t0 > t_grid {
            region.propagator.propagate_exact_to(t0).map_err(sim)?;
        }
        region.propagator.reanchor(t0).map_err(sim)?;
        region.propagator.truncate_ring_from(f64::NEG_INFINITY);
        region.finish_subsystems_cut();
        region.resume.clear();
        region
            .resume
            .push_back((region.massive.time_tdb_s(), region.massive.snapshot()));
        region.time_tdb_s = t0;
        // `cut_subsystems_to(t0)` a relevé les entrées de Roche des pas de l'ancre à T0 (l'instant de la région était encore
        // `t_grid`) : celles d'avant T0 sont du passé de la région (invariant de `nbody_tidal.rs`), pas des entrées à rendre.
        region.trim_tidal(t0);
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
            _ => match self
                .member_contacts()
                .into_iter()
                .find(|c| c.t_tdb_s < t_tdb_s)
            {
                Some(c) => Err(invalid(format!(
                    "région N-corps : contact interne (corps locaux {} et {}) en attente à {} s TDB, avant la cible {t_tdb_s} s : le résoudre d'abord (lot 1f)",
                    c.a, c.b, c.t_tdb_s
                ))),
                None => Ok(()),
            },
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
            // Sans masse-test, la couverture du bloc n'est pas requise, sauf si un snapshot restauré porte des événements à rejouer :
            // `replay_pending` ajoute les masses-tests puis les propage jusqu'à la fin du bloc, sur les anneaux, dont ceux des
            // sous-systèmes (rechargement d'une partie avec une masse-test dans la couronne d'un système).
            let need = if self.propagator.is_empty() && !self.propagator.has_pending_events() {
                step_to
            } else {
                self.propagator.coverage_needed_tdb_s(step_to)
            };
            self.produce_until(need)?;
            self.cover_subsystems_at_contact(need)?;
            if step_to > self.propagator.validated_time_tdb_s() {
                let block_end = self.propagator.next_block_end_tdb_s();
                if let Some(t_c) = self.pending_contact_time().filter(|t| *t <= block_end) {
                    self.sync_to_massive_contact(t_c, tidal_from_tdb_s)?;
                    return Ok(());
                }
                let from_tdb_s = self.propagator.validated_time_tdb_s();
                self.with_test_mass_work(|p| p.advance_validated_to(step_to))?;
                self.harvest_tidal(tidal_from_tdb_s, None);
                self.watch_frozen_neighbourhoods(from_tdb_s)?;
            }
            self.prune();
            // Dans cet ordre : le parcours des particules gelées (O(N)) n'a lieu que s'il reste des blocs à valider.
            if step_to >= t_tdb_s
                || (stop_on_occurrence
                    && (self.has_tidal_to_render(t_tdb_s)
                        || self.has_test_contact_until(t_tdb_s)
                        || self.has_hierarchy_break_until(t_tdb_s)
                        || self.has_frozen_wake_until(t_tdb_s)
                        || self.has_member_contact_until(t_tdb_s)))
            {
                return Ok(());
            }
        }
    }

    /// Produit le massif jusqu'à `t_tdb_s` au moins, ou jusqu'au pas qui contient un contact massif (production
    /// arrêtée, ADR-0023 point 3).
    fn produce_until(&mut self, t_tdb_s: f64) -> Result<(), WorldError> {
        // Avec des sous-systèmes, la production dure jusqu'à ce que le global ET chaque sous-système couvrent `t` : un
        // sous-système n'avance que par pas naturels finis avant le temps du global (ADR-0029 § 2).
        while (self.massive.time_tdb_s() < t_tdb_s || !self.subsystems_cover(t_tdb_s))
            && self.pending_contact_time().is_none()
        {
            self.produce_step()?;
        }
        Ok(())
    }

    /// Un pas massif naturel, copié dans l'anneau, avec l'état de reprise de son début. Le contact massif–massif le
    /// plus précoce du pas, s'il y en a un (au moins deux corps), arrête la production.
    fn produce_step(&mut self) -> Result<(), WorldError> {
        self.charge_replay_massive_step()?;
        let before = (self.massive.time_tdb_s(), self.massive.snapshot());
        step_natural(&mut self.massive).map_err(sim)?;
        let step = self.massive.step_polynomial();
        self.propagator.push_polynomial(step).map_err(sim)?;
        self.resume.push_back(before);
        let cfg = self.propagator.config();
        if cfg.gm_m3_per_s2.len() >= 2 {
            // Planètes aplaties du global (hors systèmes vivants, dont la planète est le membre 0) : contact sur l'ellipsoïde.
            self.massive_contact = earliest_contact_with_shapes(
                step,
                &cfg.gm_m3_per_s2,
                &cfg.radius_m,
                self.propagator.body_shapes(),
            );
        }
        if self.has_subsystems() {
            self.advance_subsystems()?;
            self.harvest_member_tidal(self.time_tdb_s);
        }
        self.scan_massive_step_tidal();
        self.watch_frozen_systems()?;
        Ok(())
    }

    /// Libère ce que plus aucun échantillon ni snapshot ne peut demander (ne change aucun résultat).
    fn prune(&mut self) {
        let keep_from = self.propagator.oldest_retained_tdb_s();
        // Les sous-systèmes relisent le global depuis le début de leur plus ancien pas de reprise gardé.
        let keep_from = self.prune_subsystems(keep_from);
        self.propagator.drop_ring_before(keep_from);
        while self.resume.len() > 1 && self.resume[1].0 <= keep_from {
            self.resume.pop_front();
        }
    }

    fn massive_state(&self, index: usize, t_tdb_s: f64) -> Result<StateVector, WorldError> {
        read_view::massive_state(
            self.massive.time_tdb_s(),
            || {
                let b = &self.massive.state().bodies[index];
                (b.position_m, b.velocity_m_per_s)
            },
            self.propagator.ring(),
            index,
            t_tdb_s,
        )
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
    fn massive_force_threads(&self) -> usize {
        self.massive.active_force_threads()
    }

    fn advance_to(&mut self, t_tdb_s: f64) -> Result<Vec<Contact>, WorldError> {
        check_advance(self.time_tdb_s, t_tdb_s)?;
        self.moon_cut.retain(|c| c.t_tdb_s >= t_tdb_s);
        // L'instant de la région va avancer : la fenêtre glissante reprend (mémoire bornée sur une longue avance).
        self.propagator.retain_from(None);
        self.advance_inner(t_tdb_s)?;
        self.time_tdb_s = t_tdb_s;
        self.trim_tidal(t_tdb_s);
        Ok(Vec::new())
    }

    fn state(&self, local: usize, t_tdb_s: f64) -> Result<StateVector, WorldError> {
        read_view::local_state(
            &self.locals,
            local,
            t_tdb_s,
            |i| self.massive_state(i, t_tdb_s),
            |s, m| self.member_state(s, m, t_tdb_s),
            |j| self.propagator.sample_particle(t_tdb_s, j),
        )
    }

    /// Lot D93 : chaque objet est lu par le chemin de `state` (mêmes bits), les masses-tests réparties sur le pool rayon
    /// global par plages contiguës (voir `read_view::local_positions`, commun à la vue de lecture). Un objet illisible
    /// donne `None` sans gêner les autres.
    fn positions_into(&self, t_tdb_s: f64, n_locals: usize) -> Vec<Option<[f64; 3]>> {
        let propagator = &self.propagator;
        read_view::local_positions(
            &self.locals,
            t_tdb_s,
            n_locals,
            |i| self.massive_state(i, t_tdb_s),
            |s, m| self.member_state(s, m, t_tdb_s),
            |j| propagator.sample_particle(t_tdb_s, j),
        )
    }

    /// Vue de lecture (ADR-0028) : état massif à l'instant du massif, anneau copié, indices locaux copiés, vue du
    /// propagateur de masses-tests.
    fn read_view(&self) -> Option<Arc<dyn RegionReadView>> {
        Some(Arc::new(read_view::NBodyView {
            time_tdb_s: self.time_tdb_s,
            massive_time_tdb_s: self.massive.time_tdb_s(),
            massive_bodies: self.massive.state().bodies,
            ring: self.propagator.ring().clone(),
            locals: Arc::new(self.locals.clone()),
            test_masses: self.propagator.read_view(),
            member_rings: self.member_rings_copy(),
        }))
    }

    fn massive_index(&self, local: usize) -> Option<usize> {
        match self.locals.get(local) {
            Some(Local::Massive(index)) => Some(*index),
            _ => None,
        }
    }

    fn massive_body_bound(&self) -> usize {
        self.massive_bound()
    }

    fn fits_a_fragment(&self, local: usize) -> bool {
        self.room_for_a_fragment(local)
    }

    fn apply_massive(
        &mut self,
        t_e_tdb_s: f64,
        edits: &[MassiveEdit],
    ) -> Result<MassiveApplied, WorldError> {
        // Retrait de la planète ou de la dernière lune d'un système vivant (EF-20) : ce n'est plus un système. Il est replié en un
        // bloc à `t_e` (coupe dure, ADR-0029 § 4) AVANT le retrait, et la dissolution est rendue au monde, qui la journalise à
        // `t_e` avec son motif (source d'EF-45). Un retrait de lune qui en laisse au moins une garde le système vivant, comme les
        // éditions de GM, de rayon et d'état d'un membre (`nbody_member_edit.rs`, lots 1e et 1f).
        let before = self.armed_layout();
        let mut dissolutions = self.removal_dissolutions(edits);
        dissolutions.extend(self.disruption_dissolutions(edits));
        if !dissolutions.is_empty() {
            let folded: Vec<usize> = dissolutions.iter().map(|d| d.system).collect();
            self.dissolve_systems(t_e_tdb_s, &folded)?;
        }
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
        let mut applied = NBodyRegion::apply_massive(self, t_e_tdb_s, edits)?;
        applied.dissolved = dissolutions;
        // R-2 b (C20) : un corps créé, déplacé ou dont le GM ou le rayon change compte comme une entrée.
        self.tidal_after_massive(t_e_tdb_s, &removed, &before, &applied)?;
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

    fn needs_instance_for(&self, s: &dyn PropagatorSnapshot) -> bool {
        s.as_any()
            .downcast_ref::<NBodySnapshot<I>>()
            .is_some_and(|snapshot| snapshot.systems.is_some() != self.has_subsystems())
    }

    fn dissolve_subsystem(&mut self, t_tdb_s: f64, system: usize) -> Result<(), WorldError> {
        self.dissolve_systems(t_tdb_s, &[system])
    }

    fn sweep_window_s(&self) -> Option<f64> {
        let cfg = self.propagator.config();
        Some(cfg.retained_spans as f64 * cfg.params.dt_max_test_mass_s)
    }

    fn retained_blocks(&self) -> usize {
        self.propagator.retained_span_count()
    }

    fn live_subsystems(&self) -> usize {
        self.subs.as_ref().map_or(0, |s| s.live.len())
    }

    fn set_moon_watch(&mut self, pairs: &[(usize, usize)]) {
        self.moon_watch.clear();
        self.moon_watch.extend_from_slice(pairs);
    }

    fn park(&mut self, locals: &[usize]) -> Result<(), WorldError> {
        self.park_test_masses(locals)
    }

    fn unpark(
        &mut self,
        bodies: &[(usize, StateVector, pandora_sim::testmass::TestMassProps)],
    ) -> Result<(), WorldError> {
        self.unpark_test_masses(bodies)
    }

    fn integrated_systems(&self) -> Vec<usize> {
        self.subs
            .as_ref()
            .map_or_else(Vec::new, |s| s.live.iter().map(|l| l.system).collect())
    }

    fn has_contact_now(&self) -> bool {
        self.has_test_contact_until(self.time_tdb_s)
    }

    fn freeze_systems(&mut self, ranks: &[usize]) -> Result<(), WorldError> {
        self.freeze(ranks)
    }

    fn thaw_systems(&mut self, ranks: Option<&[usize]>) -> Result<(), WorldError> {
        self.thaw(ranks)
    }

    fn moon_offsets(&self) -> Vec<crate::region::SystemOffsets> {
        self.system_offsets()
    }

    fn has_live_subsystem(&self, system: usize) -> bool {
        self.subs
            .as_ref()
            .is_some_and(|s| s.slot_of(system).is_some())
    }

    fn set_contact_props(
        &mut self,
        local: usize,
        props: pandora_sim::testmass::TestMassProps,
    ) -> Result<(), WorldError> {
        self.set_props(local, props)
    }

    fn non_gravity_scale(&self, local: usize) -> Option<f64> {
        let Some(&Local::TestMass(j)) = self.locals.get(local) else {
            return None;
        };
        self.propagator.particle_non_gravity(j).map(|ng| ng.scale)
    }

    fn set_non_gravity_scale(&mut self, scale: f64) -> Result<(), WorldError> {
        self.rescale_non_gravity(scale)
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
                Some(Local::Massive(_) | Local::Member { .. }) => Err(massive_unsupported()),
                Some(Local::Parked) => Err(invalid("région N-corps : masse-test non suivie")),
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
                self.moon_cut
                    .retain(|c| c.planet_local != i && c.moon_local != i);
                for c in &mut self.moon_cut {
                    c.planet_local -= usize::from(c.planet_local > i);
                    c.moon_local -= usize::from(c.moon_local > i);
                }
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
            Change::SetCategory { .. } | Change::Kick { .. } => return Err(massive_unsupported()),
            Change::SetFidelity { .. } | Change::Suspend { .. } => {}
            Change::AddRegion { .. } => {
                return Err(invalid("région N-corps : AddRegion relève du monde"));
            }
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
        // Avec des sous-systèmes, le global est repris au début du plus ancien pas de reprise (ADR-0029 § 4) : un
        // sous-système relit le global depuis le début de son pas.
        let (systems, t_r) = match self.subsystems_snapshot(t_s) {
            Some((s, t_r)) => (Some(s), t_r),
            None => (None, t_s),
        };
        let t_s = t_r;
        // Même règle que `rewind_massive_to` : après des micro-pas (plus petits que l'ulp de `t`), `time_tdb_s()` reste
        // égal à `t_s` alors que l'état est celui d'après le choc ; la première entrée d'instant exactement `t_s` est
        // l'état d'avant. Sans micro-pas elle est l'état courant (reprise posée sans pas) : même résultat.
        let first_at = self.resume.iter().find(|(t, _)| *t == t_s);
        let massive = match first_at {
            Some((_, s)) => s.clone(),
            None => match self.resume.iter().rev().find(|(t, _)| *t <= t_s) {
                Some((_, s)) if t_s < self.massive.time_tdb_s() => s.clone(),
                _ => self.massive.snapshot(),
            },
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
            zonal: self.massive.zonal(),
            systems,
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
        self.moon_cut.clear();
        // Le champ d'abord (E3) : l'anneau et les tampons prennent la taille du snapshot, puis `restore` y remet les
        // états. `check_snapshot` a validé le champ : `set_field` ne peut pas échouer ici.
        // Le champ zonal est celui du snapshot, en mémoire comme décodé d'un fichier (codec version 2, lot 1g) : jamais un repli
        // sur celui de la région.
        let zonal = snapshot.zonal.clone();
        // Sous-systèmes d'abord : la règle P-B du champ vient de leurs orbites (celles du snapshot).
        self.restore_subsystems(snapshot.systems.as_ref(), snapshot.field.primary)?;
        if self.has_subsystems() {
            let pb = self.pb_config();
            self.propagator
                .set_field_full(snapshot.field.clone(), zonal.clone(), pb)
                .map_err(sim)?;
        } else {
            self.propagator
                .set_field_with_zonal(snapshot.field.clone(), zonal.clone())
                .map_err(sim)?;
        }
        self.massive.set_zonal(zonal).map_err(sim)?;
        self.massive
            .set_dissolved(self.block_systems(&snapshot.massive_template)?)
            .map_err(sim)?;
        self.forces = snapshot.forces;
        self.massive_template.clone_from(&snapshot.massive_template);
        self.massive.restore(&snapshot.massive);
        self.check_massive_matches_template()?;
        self.check_barycentre_gm()?;
        // Les formes de contact dépendent du rayon courant du corps massif (planète sans système : lot 1h) : relues sur l'état
        // RESTAURÉ, pas sur celui d'avant la restauration (une fusion a pu changer le rayon de la Terre depuis le snapshot).
        self.refresh_shapes()?;
        self.massive_contact = None;
        self.propagator.restore(&snapshot.test_masses);
        self.locals.clone_from(&snapshot.locals);
        self.resume.clear();
        self.time_tdb_s = snapshot.test_masses.time_tdb_s();
        // Entrées de Roche du snapshot (celles « à l'instant » ne se redétectent pas) ; le rejeu relève à nouveau
        // les autres, aux mêmes bits (sans doublon).
        self.tidal.clone_from(&snapshot.tidal);
        self.replay_budget.clone_from(&snapshot.replay_budget);
        let replayed = self
            .advance_inner(snapshot.time_tdb_s)
            .and_then(|()| {
                // Masse-test créée à l'instant même du snapshot, début de son bloc : l'avance ci-dessus n'a rien eu à valider et la
                // masse-test attend encore. Le bloc est validé comme il l'a été dans la région vivante.
                if self.propagator.has_pending_events() {
                    self.sweep_to(snapshot.time_tdb_s.next_up(), false, snapshot.time_tdb_s)
                } else {
                    Ok(())
                }
            })
            .and_then(|()| self.replay_budget.as_ref().map_or(Ok(()), |b| b.check()));
        self.replay_budget = None;
        replayed?;
        self.time_tdb_s = snapshot.time_tdb_s;
        self.trim_tidal(snapshot.time_tdb_s);
        Ok(())
    }

    fn aim_model(
        &self,
        locals: &[usize],
    ) -> Result<Option<pandora_sim::aim::AimModel>, WorldError> {
        NBodyRegion::aim_model(self, locals)
    }

    fn field_report(&self) -> Option<FieldReport> {
        if self.has_subsystems() {
            return self.subsystem_field_report();
        }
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
        sha2::Digest::update(h, b"pandora-nbody/4");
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
        // Champ zonal (revue du lot 1g, m2) : constantes et pôles tels que l'intégrateur les porte, via le codec du champ (tous les
        // `f64` en bits). Deux mondes qui ne diffèrent que par J2 ne doivent pas avoir le même hachage.
        match self.massive.zonal() {
            Some(z) => {
                let mut bytes = Vec::new();
                pandora_sim::codec::StateCodec::encode(&*z, &mut bytes);
                hash_u64(h, bytes.len() as u64);
                sha2::Digest::update(h, &bytes);
            }
            None => hash_u64(h, u64::MAX),
        }
        hash_u64(h, self.locals.len() as u64);
        for local in 0..self.locals.len() {
            match self.state(local, self.time_tdb_s) {
                Ok(s) => hash_state(h, &s),
                Err(_) => hash_u64(h, u64::MAX),
            }
        }
        // Sous-systèmes (lot 1d, ADR-0029 § 4) : après le global et ses objets, par rang croissant (ordre de D7), puis les
        // systèmes dissous. Sans sous-système rien n'est ajouté : octets d'avant.
        if let Some(subs) = &self.subs {
            hash_u64(h, subs.live.len() as u64);
            for l in &subs.live {
                hash_u64(h, l.system as u64);
                hash_u64(h, l.barycentre as u64);
                // Les rangs d'origine ne comptent que si une lune a été retirée (lot 1f ; sinon octets d'avant).
                if l.ranks.iter().copied().ne(0..l.ranks.len()) {
                    for r in &l.ranks {
                        hash_u64(h, *r as u64);
                    }
                }
            }
            // GM des membres, puis leurs états dans le repère du système à l'instant de la région : `self.state` les a hachés
            // arrondis au pas de la position barycentrique, trop gros pour une petite divergence. L'état de fin de pas des
            // intégrateurs n'entre pas : leur avance au-delà de l'instant dépend du passé (0 après une relecture), pas du monde.
            for gm in subs.set.systems().iter().flat_map(|s| s.gm()) {
                hash_f64(h, *gm);
            }
            for o in self.system_offsets() {
                hash_u64(h, o.system as u64);
                for v in o.rho_m.iter().chain(&o.drho_m_per_s).flatten() {
                    hash_f64(h, *v);
                }
            }
            hash_u64(h, subs.dissolved.len() as u64);
            for d in &subs.dissolved {
                hash_u64(h, d.system as u64);
                for m in &d.members {
                    hash_u64(h, *m as u64);
                }
                // Les rangs d'origine ne comptent que si un membre a été retiré (sinon octets d'avant).
                if d.ranks.iter().copied().ne(0..d.ranks.len()) {
                    for r in &d.ranks {
                        hash_u64(h, *r as u64);
                    }
                }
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
        if let (Some(systems), Some(subs)) = (&snapshot.systems, &self.subs) {
            systems.check_against(&subs.context).map_err(sim)?;
        }
        let massive_count = snapshot
            .locals
            .iter()
            .filter(|l| matches!(l, Local::Massive(_)))
            .count()
            + snapshot
                .systems
                .as_ref()
                .map_or(0, |s| s.live.len() + s.frozen.len());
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
