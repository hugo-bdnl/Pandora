//! Changement de niveau de fidélité d'une région (lot P5d, ADR-0013 points 3 à 5, ENF-22, CA-51) : méthodes de
//! [`World`], fichier séparé de `world_events.rs` et `world_massive.rs`.
//!
//! Séquence de `process_fidelity` (plan-p5d.md § S3) :
//! 1. refus AVANT toute écriture (région inconnue, niveau inchangé, `SetFidelity` accompagné d'autres changements,
//!    vers l'analytique sans primaire ou avec une orbite non liée, vers N-corps sans corps massif, avec un objet
//!    statique, primaire hors de l'indice local 0) : l'événement est ignoré, le monde et son hachage sont intacts. Un
//!    recouvrement de sphères n'est plus refusé (lot P6c2) : il devient un impact à `t_e` ;
//! 2. snapshot « événement » (curseur avant E) puis lecture EXACTE de l'état de la région à `t_e`
//!    (`RegionPropagator::exact_states_at` : synchronisation dure pour un N-corps, classe `Massif`, ADR-0022 point 1) ;
//! 3. propagateur neuf à `t_e` : N-corps avec `t_g = t_e`, prédicteurs neufs et `dt_max` des masses-tests donné par la
//!    règle D61 ; analytique avec les GM du magasin (0 pour une masse-test) ; figé ;
//! 4. niveau de la région mis à jour, moteur remplacé, avertissement « non modélisé » vers l'analytique ou le figé.
//!
//! Un échec après l'étape 2 restaure le snapshot « événement » : l'événement est ignoré, le monde intact. Le nouveau
//! propagateur analytique ou figé n'est lisible qu'à partir de `t_e` (`readable_from`, hors hachage).

use std::sync::Arc;

use pandora_events::{Change, EventOutcome, Report};
use pandora_model::{
    DynamicsRole, Fidelity, MessageKey, ModelError, ObjectId, PropertyKey, StateVector, keys,
};
use pandora_sim::constants::DEFAULT_EPS;
use pandora_sim::subsystem::hierarchy::first_break;
use pandora_sim::subsystem::{HILL_FRACTION, HierarchyWatch};
use pandora_sim::{BodyState, ForceKernel, ForceModel, Ias15, Ias15Config, test_mass_dt_max_s};

use crate::error::{FidelityRefusal, WorldError};
use crate::event_status::SkipReason;
use crate::region::nbody::{cluster_dissolves, default_step_params};
use crate::region::{
    AnalyticGroup, AnalyticRegion, FrozenRegion, NBodyRegion, RegionPropagator, invalid,
};
use crate::solar_systems::{SystemBuild, SystemsBuild, SystemsContext};
use crate::world::{RegionBody, RegionBuild, World};
use crate::world_events::Processed;
use crate::world_massive::warning;

/// Titre du rapport d'un changement de niveau (clé i18n, sans grandeur).
const REPORT_TITLE: &str = "event-report-set-fidelity";

/// Plan validé avant toute écriture.
struct FidelityPlan {
    rank: usize,
    target: Fidelity,
}

fn refused(refusal: FidelityRefusal) -> WorldError {
    WorldError::FidelityRefused(refusal)
}

/// Énergie spécifique `v^2 / 2 - mu / r` du mouvement relatif `(position, vitesse)` de GM `mu`.
fn relative_energy(position_m: [f64; 3], velocity_m_per_s: [f64; 3], mu: f64) -> f64 {
    let (mut r2, mut v2) = (0.0_f64, 0.0_f64);
    for k in 0..3 {
        r2 += position_m[k] * position_m[k];
        v2 += velocity_m_per_s[k] * velocity_m_per_s[k];
    }
    0.5 * v2 - mu / r2.sqrt()
}

fn minus(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// Premier orbiteur que la région analytique ne sait pas porter : lune ou barycentre de système non lié (énergie
/// spécifique `v^2 / 2 - mu / r >= 0`), ou orbiteur direct ni elliptique ni hyperbolique (parabole, rectiligne), avec `mu = GM_parent + GM_objet` (même `mu` que la région analytique). Le parent est le primaire,
/// sauf pour un système de `groups` (lot 1d d'E1.2, `lunes-et-aplatissement.md` § 8) : une lune a sa planète pour parent, et
/// la planète est jugée par le barycentre de son système (GM `GM_primaire + mu_S`).
fn first_unbound(
    primary: usize,
    bodies: &[RegionBody],
    states: &[StateVector],
    groups: &[AnalyticGroup],
    t_tdb_s: f64,
) -> Option<ObjectId> {
    let (p_state, p_gm) = (states.get(primary)?, bodies.get(primary)?.gm_m3_per_s2);
    let gm: Vec<f64> = bodies.iter().map(|b| b.gm_m3_per_s2).collect();
    let bound = |energy: f64| matches!(energy.partial_cmp(&0.0), Some(std::cmp::Ordering::Less));
    bodies
        .iter()
        .zip(states)
        .enumerate()
        .find_map(|(i, (b, s))| {
            if i == primary {
                return None;
            }
            let energy = match groups
                .iter()
                .find(|g| g.planet == i || g.moons.contains(&i))
            {
                Some(g) if g.planet != i => {
                    let planet = &states[g.planet];
                    relative_energy(
                        minus(s.position_m, planet.position_m),
                        minus(s.velocity_m_per_s, planet.velocity_m_per_s),
                        gm[g.planet] + b.gm_m3_per_s2,
                    )
                }
                Some(g) => {
                    let (centre, mu_s) = crate::region::analytic_group_barycentre(&gm, states, g);
                    relative_energy(
                        minus(centre.position_m, p_state.position_m),
                        minus(centre.velocity_m_per_s, p_state.velocity_m_per_s),
                        p_gm + mu_s + g.residual_gm_m3_per_s2,
                    )
                }
                None => {
                    let carried = AnalyticRegion::carries_direct_orbit(
                        minus(s.position_m, p_state.position_m),
                        minus(s.velocity_m_per_s, p_state.velocity_m_per_s),
                        p_gm + b.gm_m3_per_s2,
                        t_tdb_s,
                    );
                    return (!carried).then_some(b.id);
                }
            };
            // Seule une énergie strictement négative est liée ; une énergie non finie est refusée aussi.
            (!bound(energy)).then_some(b.id)
        })
}

impl World {
    /// Les corps de la région `rank` avec leurs états `states` (mêmes indices locaux) : rôle, GM et rayon du magasin.
    fn region_bodies(
        &self,
        rank: usize,
        states: &[StateVector],
    ) -> Result<Vec<RegionBody>, WorldError> {
        let locals = &self.engines[rank].locals;
        if states.len() != locals.len() {
            return Err(invalid(
                "changement de niveau : nombre d'états différent de celui des objets de la région",
            ));
        }
        let quantity = |object: &pandora_model::Object, key: &str| {
            object
                .properties
                .get(&PropertyKey::new(key))
                .map_or(0.0, |q| q.value_si)
        };
        locals
            .iter()
            .zip(states)
            .map(|(id, state)| {
                let object = self
                    .store
                    .get(*id)
                    .ok_or(WorldError::Model(ModelError::UnknownObject(*id)))?;
                let role = self
                    .categories
                    .get(&object.category)
                    .ok_or_else(|| {
                        WorldError::Model(ModelError::UnknownCategory(object.category.clone()))
                    })?
                    .dynamics_role();
                Ok(RegionBody {
                    id: *id,
                    role,
                    state: *state,
                    gm_m3_per_s2: quantity(object, keys::GM),
                    radius_m: quantity(object, keys::RADIUS),
                })
            })
            .collect()
    }

    /// États de la région `rank` à `t_e`, lus SANS rien modifier (sortie dense pour un N-corps : ce qui sert aux refus
    /// avant écriture ; l'état appliqué est l'état exact de `exact_states_at`).
    fn read_region_states(&self, rank: usize, t_e: f64) -> Result<Vec<StateVector>, WorldError> {
        (0..self.engines[rank].locals.len())
            .map(|local| self.engines[rank].propagator.state(local, t_e))
            .collect()
    }

    /// Étape 1 : refus avant toute écriture. Ne modifie rien.
    fn plan_fidelity(&self, changes: &[Change], t_e: f64) -> Result<FidelityPlan, WorldError> {
        let [Change::SetFidelity { region, level }] = changes else {
            return Err(refused(FidelityRefusal::NotAlone));
        };
        let rank = self
            .regions
            .iter()
            .position(|r| r.id == *region)
            .ok_or_else(|| refused(FidelityRefusal::UnknownRegion(*region)))?;
        if self.regions[rank].fidelity == *level {
            return Err(refused(FidelityRefusal::Unchanged {
                region: *region,
                level: *level,
            }));
        }
        match level {
            Fidelity::Analytic => self.check_toward_analytic(rank, t_e)?,
            Fidelity::NBody => self.check_toward_nbody(rank, t_e)?,
            Fidelity::Frozen => {}
        }
        Ok(FidelityPlan {
            rank,
            target: *level,
        })
    }

    /// Indice local du primaire de la région `rank` (il en faut un pour l'analytique).
    fn analytic_primary(&self, rank: usize) -> Result<usize, WorldError> {
        let region = &self.regions[rank];
        let primary = region
            .primary
            .ok_or_else(|| refused(FidelityRefusal::NoPrimary(region.id)))?;
        self.engines[rank]
            .locals
            .iter()
            .position(|id| *id == primary)
            .ok_or_else(|| invalid("région : primaire absent de ses objets"))
    }

    /// Les systèmes planète + lunes de `bodies` (indices locaux), d'après les constantes des sous-systèmes du monde
    /// (`self.systems`, lot 1d d'E1.2) : la planète et au moins une lune, toutes massives. Une lune retirée n'y figure plus ;
    /// sans planète, ses lunes restent des orbiteurs du primaire. Sans constantes (scène d'E1.1, un seul bloc) : aucun.
    fn analytic_groups(&self, bodies: &[RegionBody]) -> Vec<AnalyticGroup> {
        let Some(context) = &self.systems else {
            return Vec::new();
        };
        let massive = |id: ObjectId| {
            bodies
                .iter()
                .position(|b| b.id == id && b.role == DynamicsRole::Massive)
        };
        context
            .defs
            .iter()
            .filter_map(|def| {
                let planet = massive(def.planet)?;
                let moons: Vec<usize> = def.members.iter().filter_map(|m| massive(*m)).collect();
                (!moons.is_empty()).then_some(AnalyticGroup {
                    planet,
                    moons,
                    residual_gm_m3_per_s2: def.residual_gm_m3_per_s2,
                })
            })
            .collect()
    }

    fn check_toward_analytic(&self, rank: usize, t_e: f64) -> Result<(), WorldError> {
        let primary = self.analytic_primary(rank)?;
        let states = self.read_region_states(rank, t_e)?;
        let bodies = self.region_bodies(rank, &states)?;
        let groups = self.analytic_groups(&bodies);
        match first_unbound(primary, &bodies, &states, &groups, t_e) {
            Some(object) => Err(refused(FidelityRefusal::UnboundOrbit(object))),
            None => Ok(()),
        }
    }

    fn check_toward_nbody(&self, rank: usize, t_e: f64) -> Result<(), WorldError> {
        let region = &self.regions[rank];
        let states = self.read_region_states(rank, t_e)?;
        let bodies = self.region_bodies(rank, &states)?;
        if let Some(b) = bodies.iter().find(|b| b.role == DynamicsRole::Static) {
            return Err(refused(FidelityRefusal::StaticObject(b.id)));
        }
        if !bodies.iter().any(|b| b.role == DynamicsRole::Massive) {
            return Err(refused(FidelityRefusal::NoMassiveBody(region.id)));
        }
        if let Some(primary) = region.primary
            && bodies.first().map(|b| b.id) != Some(primary)
        {
            return Err(refused(FidelityRefusal::PrimaryNotFirst(primary)));
        }
        // Un recouvrement n'est plus refusé (décision O-2 levée, lot P6c2) : la région N-corps le détecte à `t_e` et la
        // boucle d'avance le convertit en impact.
        Ok(())
    }

    /// Un événement `SetFidelity` atteint par le curseur (voir l'en-tête du module).
    pub(crate) fn process_fidelity(
        &mut self,
        outcome: EventOutcome,
        t_e: f64,
    ) -> Result<Processed, WorldError> {
        let plan = match self.plan_fidelity(&outcome.changes, t_e) {
            Ok(plan) => plan,
            Err(e) => return Ok(Processed::Skipped(SkipReason::of(&e))),
        };
        // Snapshot « événement » : curseur avant E, en un point de synchronisation (ADR-0022 point 3.3).
        let before = Arc::new(self.capture());
        self.snapshots.record_event_shared(Arc::clone(&before));
        match self.switch_level(&plan, t_e) {
            Ok(()) => Ok(Processed::Applied(fidelity_report(
                outcome.report,
                plan.target,
                self.has_real_visitors(plan.rank),
            ))),
            Err(e) => {
                self.restore_snapshot(&before)?;
                Ok(Processed::Skipped(SkipReason::of(&e)))
            }
        }
    }

    fn has_real_visitors(&self, rank: usize) -> bool {
        let region = self.regions[rank].id;
        self.store
            .iter()
            .any(|o| o.region == region && pandora_events::is_real_visitor(o))
    }

    /// Étapes 2 à 4 : lecture exacte, propagateur neuf, échange. Le propagateur vivant n'est remplacé qu'en dernier ;
    /// la lecture exacte d'un N-corps le modifie déjà (coupe) : l'appelant restaure alors le snapshot « événement ».
    fn switch_level(&mut self, plan: &FidelityPlan, t_e: f64) -> Result<(), WorldError> {
        let rank = plan.rank;
        let states = self.engines[rank].propagator.exact_states_at(t_e)?;
        let bodies = self.region_bodies(rank, &states)?;
        let propagator: Box<dyn RegionPropagator> = match plan.target {
            Fidelity::NBody => self.nbody_region(rank, t_e, bodies)?,
            Fidelity::Analytic => self.analytic_region(rank, t_e, &bodies, &states)?,
            Fidelity::Frozen => Box::new(FrozenRegion::new(t_e, states)?.readable_from(t_e)),
        };
        self.engines[rank].propagator = propagator;
        Arc::make_mut(&mut self.regions)[rank].fidelity = plan.target;
        // Un propagateur N-corps neuf ignore le rayon et la masse d'impact des masses-tests (C4 du plan P6).
        self.sync_contact_props(rank)?;
        Ok(())
    }

    /// Région analytique née à `t_e` : GM du magasin (0 pour une masse-test), orbites liées seulement.
    fn analytic_region(
        &self,
        rank: usize,
        t_e: f64,
        bodies: &[RegionBody],
        states: &[StateVector],
    ) -> Result<Box<dyn RegionPropagator>, WorldError> {
        let primary = self.analytic_primary(rank)?;
        // Sur l'état exact (la vérification d'avant écriture a lu la sortie dense) : un cas limite est refusé ici.
        let groups = self.analytic_groups(bodies);
        if let Some(object) = first_unbound(primary, bodies, states, &groups, t_e) {
            return Err(refused(FidelityRefusal::UnboundOrbit(object)));
        }
        let gm = bodies.iter().map(|b| b.gm_m3_per_s2).collect();
        let region = AnalyticRegion::with_groups(t_e, primary, gm, states.to_vec(), &groups)?;
        Ok(Box::new(region.readable_from(t_e)))
    }

    /// Les systèmes à reformer dans une région N-corps née d'un changement de niveau (lot 1d d'E1.2, ADR-0029 § 4 : « pas de
    /// reformation d'un sous-système » vaut pour la dissolution d'une région qui continue ; un propagateur neuf repart des états
    /// absolus). Un système est formé si : ses constantes sont celles du magasin (GM et rayons de la planète et des lunes, sinon
    /// un événement les a changés et le système resterait inexact), tous ses membres sont massifs et présents, et aucun critère
    /// de rupture (`Unbound`, `HillExit`, `Intrusion`) n'est vrai à `t_e`. Les autres restent dans le bloc du global. `None`
    /// sans constantes de sous-système (scène d'E1.1, un seul bloc) ou sans système formé.
    fn formed_systems(&self, bodies: &[RegionBody]) -> Option<Arc<SystemsBuild>> {
        let context = Arc::clone(self.systems.as_ref()?);
        let find = |id: ObjectId| {
            bodies
                .iter()
                .find(|b| b.id == id && b.role == DynamicsRole::Massive)
        };
        let debris = self.debris_ids();
        let mut candidates: Vec<SystemBuild> = Vec::new();
        for (rank, def) in context.defs.iter().enumerate() {
            let Some(planet) = find(def.planet) else {
                continue;
            };
            let moons: Option<Vec<&RegionBody>> = def.members.iter().map(|m| find(*m)).collect();
            let Some(moons) = moons else { continue };
            // Planète rompue, ou lune rompue d'une façon qui dissout son système : pas de reformation (même règle
            // qu'à la rupture).
            let broken =
                debris.contains(&def.planet)
                    || def.members.iter().enumerate().any(|(k, m)| {
                        debris.contains(m) && cluster_dissolves(&context, rank, k + 1)
                    });
            if broken {
                continue;
            }
            let same = planet.gm_m3_per_s2.to_bits() == def.mu_planet_effective_m3_per_s2.to_bits()
                && planet.radius_m.to_bits() == def.planet_radius_m.to_bits()
                && moons.iter().enumerate().all(|(k, m)| {
                    m.gm_m3_per_s2.to_bits() == def.member_gm_m3_per_s2[k].to_bits()
                        && m.radius_m.to_bits() == def.member_radius_m[k].to_bits()
                });
            if !same {
                continue;
            }
            let gm: Vec<f64> = std::iter::once(planet.gm_m3_per_s2)
                .chain(moons.iter().map(|m| m.gm_m3_per_s2))
                .collect();
            let states: Vec<StateVector> = std::iter::once(planet.state)
                .chain(moons.iter().map(|m| m.state))
                .collect();
            let layout = AnalyticGroup {
                planet: 0,
                moons: (1..gm.len()).collect(),
                residual_gm_m3_per_s2: def.residual_gm_m3_per_s2,
            };
            let (centre, mu_s) = crate::region::analytic_group_barycentre(&gm, &states, &layout);
            candidates.push(SystemBuild {
                system: rank,
                barycentre: centre,
                gm_m3_per_s2: mu_s,
                // Constantes du magasin = celles des données : le point B porte `μ_S + δ_B` comme à la construction (§ 4.2).
                global_gm_m3_per_s2: def.global_gm_for(mu_s),
                rho: states
                    .iter()
                    .map(|s| StateVector {
                        position_m: minus(s.position_m, centre.position_m),
                        velocity_m_per_s: minus(s.velocity_m_per_s, centre.velocity_m_per_s),
                    })
                    .collect(),
            });
        }
        let kept = self.hierarchy_holds(&context, bodies, &candidates);
        (!kept.is_empty()).then(|| {
            // La région recompose le champ zonal depuis ces constantes : un amas n'y figure plus (EVA § 2.4).
            let context = if debris.is_empty() {
                context
            } else {
                Arc::new(SystemsContext {
                    oblate: Arc::new(crate::zonal::without_debris(&context.oblate, &debris)),
                    ..(*context).clone()
                })
            };
            Arc::new(SystemsBuild {
                context,
                systems: kept,
            })
        })
    }

    /// Ceux des `candidates` dont aucune rupture de hiérarchie n'est vraie à l'état de `bodies` (mêmes critères et même code que
    /// la surveillance d'un sous-système : `sim::subsystem::hierarchy::first_break`, global = non-membres et barycentres).
    fn hierarchy_holds(
        &self,
        context: &SystemsContext,
        bodies: &[RegionBody],
        candidates: &[SystemBuild],
    ) -> Vec<SystemBuild> {
        let mut global_pos: Vec<f64> = Vec::new();
        let mut global_vel: Vec<[f64; 3]> = Vec::new();
        let mut global_gm: Vec<f64> = Vec::new();
        let mut barycentre_index: Vec<(usize, usize)> = Vec::new();
        for b in bodies.iter().filter(|b| b.role == DynamicsRole::Massive) {
            let candidate = context.member_of(b.id).and_then(|(rank, member)| {
                candidates
                    .iter()
                    .find(|c| c.system == rank)
                    .map(|c| (c, member))
            });
            match candidate {
                Some((_, member)) if member > 0 => {}
                Some((c, _)) => {
                    barycentre_index.push((c.system, global_gm.len()));
                    global_pos.extend_from_slice(&c.barycentre.position_m);
                    global_vel.push(c.barycentre.velocity_m_per_s);
                    global_gm.push(c.gm_m3_per_s2);
                }
                None => {
                    global_pos.extend_from_slice(&b.state.position_m);
                    global_vel.push(b.state.velocity_m_per_s);
                    global_gm.push(b.gm_m3_per_s2);
                }
            }
        }
        // Le primaire de la région (indice local 0, massif et hors système) est le Soleil du critère de Hill.
        let sun = bodies
            .first()
            .filter(|b| b.role == DynamicsRole::Massive && context.member_of(b.id).is_none())
            .map(|_| 0);
        let watch = HierarchyWatch {
            hill_fraction: HILL_FRACTION,
            sun,
        };
        candidates
            .iter()
            .filter(|c| {
                let def = &context.defs[c.system];
                let gm: Vec<f64> = std::iter::once(def.mu_planet_effective_m3_per_s2)
                    .chain(def.member_gm_m3_per_s2.iter().copied())
                    .collect();
                let pos: Vec<f64> = c.rho.iter().flat_map(|s| s.position_m).collect();
                let vel: Vec<f64> = c.rho.iter().flat_map(|s| s.velocity_m_per_s).collect();
                let index = barycentre_index
                    .iter()
                    .find(|(rank, _)| *rank == c.system)
                    .map_or(0, |(_, i)| *i);
                let found = first_break(
                    &watch,
                    &gm,
                    &pos,
                    &vel,
                    &global_pos,
                    &global_gm,
                    index,
                    |j| global_vel[j],
                );
                found.is_none()
            })
            .cloned()
            .collect()
    }

    /// Région N-corps née à `t_e` : `t0 = t_g = t_e`, rôles et GM du magasin, prédicteurs neufs, `dt_max` des
    /// masses-tests par la règle D61 (`test_mass_dt_max_s`, classe `Massif`). Même intégrateur, mêmes forces et
    /// mêmes paramètres de pas que le constructeur de production (`solar_nbody_region`) ; le 1PN suit le primaire.
    fn nbody_region(
        &self,
        rank: usize,
        t_e: f64,
        bodies: Vec<RegionBody>,
    ) -> Result<Box<dyn RegionPropagator>, WorldError> {
        let primary = self.regions[rank].primary;
        // Sous-systèmes (lot 1d d'E1.2) : les systèmes dont la hiérarchie tient à `t_e` sont reformés ; D61 est évaluée sur l'état
        // GLOBAL (un barycentre à la place de la planète, sans lune, D110), comme à la construction de la région du produit.
        let systems = self.formed_systems(&bodies);
        let massive = global_massive(&bodies, systems.as_deref());
        let mut params = default_step_params(t_e, DEFAULT_EPS);
        params.dt_max_test_mass_s = test_mass_dt_max_s(&massive, primary.map(|_| 0));
        // Un amas de débris reste un point massif d'un niveau à l'autre (EVA § 2.4).
        let oblate = crate::zonal::without_debris(&self.oblate, &self.debris_ids());
        let zonal = crate::zonal::zonal_field_for(&bodies, &oblate)?;
        let non_gravity = crate::visitors::non_gravity_of(
            bodies.iter().filter_map(|b| self.store.get(b.id)),
            primary.and_then(|id| self.store.get(id)),
        );
        let build = RegionBuild {
            non_gravity,
            flat_planets: Arc::clone(&self.flat_planets),
            zonal,
            systems,
            t0_tdb_s: t_e,
            grid_epoch_tdb_s: t_e,
            primary,
            solar_1pn: primary.is_some(),
            bodies,
            test_mass_categories: self
                .categories
                .iter()
                .filter(|c| c.dynamics_role() == DynamicsRole::TestMass)
                .map(|c| c.id())
                .collect(),
        };
        let forces = ForceModel {
            kernel: ForceKernel::Pairwise,
            solar_1pn: build.solar_1pn,
        };
        let integrator = Ias15::new(Ias15Config {
            encounter_limiter: true,
            ..Ias15Config::default()
        })
        .map_err(WorldError::Sim)?;
        let region = NBodyRegion::new(&build, integrator, forces, params, self.cfg.threads)?;
        Ok(Box::new(region))
    }
}

/// Les corps massifs du GLOBAL d'une région à construire : sans sous-système, les corps massifs de `bodies` ; avec, la planète
/// d'un système formé est remplacée par son barycentre (GM `GM_B^glob = mu_S + delta_B`, § 4.2 ; rayon de la planète) et ses lunes n'y sont pas.
fn global_massive(bodies: &[RegionBody], systems: Option<&SystemsBuild>) -> Vec<BodyState> {
    let formed = |id: ObjectId| {
        systems.and_then(|s| {
            s.context.member_of(id).and_then(|(rank, member)| {
                s.systems
                    .iter()
                    .find(|b| b.system == rank)
                    .map(|b| (b, member))
            })
        })
    };
    bodies
        .iter()
        .filter(|b| b.role == DynamicsRole::Massive)
        .filter_map(|b| match formed(b.id) {
            Some((_, member)) if member > 0 => None,
            Some((sb, _)) => Some(BodyState {
                position_m: sb.barycentre.position_m,
                velocity_m_per_s: sb.barycentre.velocity_m_per_s,
                gm_m3_per_s2: sb.global_gm_m3_per_s2,
                radius_m: b.radius_m,
            }),
            None => Some(BodyState {
                position_m: b.state.position_m,
                velocity_m_per_s: b.state.velocity_m_per_s,
                gm_m3_per_s2: b.gm_m3_per_s2,
                radius_m: b.radius_m,
            }),
        })
        .collect()
}

/// Rapport de l'événement : vers l'analytique ou le figé, l'avertissement « non modélisé » (limites de
/// modele-dynamique.md : ni contacts, ni perturbations, ni orbite non liée) ; vers N-corps, rien à signaler.
fn fidelity_report(report: Option<Report>, target: Fidelity, visitors: bool) -> Option<Report> {
    if target == Fidelity::NBody {
        return report;
    }
    let mut report = report.unwrap_or_else(|| Report {
        title: MessageKey::from_static(REPORT_TITLE),
        items: Vec::new(),
        warnings: Vec::new(),
        system: None,
    });
    report
        .warnings
        .push(MessageKey::from_static(warning::FIDELITY_NOT_MODELLED));
    if visitors {
        report
            .warnings
            .push(MessageKey::from_static(warning::FIDELITY_NON_GRAVITY));
    }
    Some(report)
}
