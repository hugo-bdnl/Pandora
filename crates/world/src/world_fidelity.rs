//! Changement de niveau de fidélité d'une région (lot P5d, ADR-0013 points 3 à 5, ENF-22, CA-51) : méthodes de
//! [`World`], fichier séparé de `world_events.rs` et `world_massive.rs`.
//!
//! Séquence de `process_fidelity` (plan-p5d.md § S3) :
//! 1. refus AVANT toute écriture (région inconnue, niveau inchangé, `SetFidelity` accompagné d'autres changements,
//!    vers l'analytique sans primaire ou avec une orbite non liée, vers N-corps sans corps massif, avec un objet
//!    statique, primaire hors de l'indice local 0, recouvrement de sphères) : l'événement est ignoré, le monde et son
//!    hachage sont intacts ;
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
use pandora_sim::{BodyState, ForceKernel, ForceModel, Ias15, Ias15Config, test_mass_dt_max_s};

use crate::error::{FidelityRefusal, WorldError};
use crate::event_status::SkipReason;
use crate::region::nbody::default_step_params;
use crate::region::{AnalyticRegion, FrozenRegion, NBodyRegion, RegionPropagator, invalid};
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

/// Premier orbiteur (hors primaire) dont l'orbite autour du primaire n'est pas liée : énergie spécifique du mouvement
/// relatif `v^2 / 2 - mu / r >= 0` avec `mu = GM_primaire + GM_objet` (même `mu` que la région analytique).
fn first_unbound(
    primary: usize,
    bodies: &[RegionBody],
    states: &[StateVector],
) -> Option<ObjectId> {
    let (p_state, p_gm) = (states.get(primary)?, bodies.get(primary)?.gm_m3_per_s2);
    bodies
        .iter()
        .zip(states)
        .enumerate()
        .find_map(|(i, (b, s))| {
            if i == primary {
                return None;
            }
            let (mut r2, mut v2) = (0.0_f64, 0.0_f64);
            for k in 0..3 {
                let (dr, dv) = (
                    s.position_m[k] - p_state.position_m[k],
                    s.velocity_m_per_s[k] - p_state.velocity_m_per_s[k],
                );
                r2 += dr * dr;
                v2 += dv * dv;
            }
            let energy = 0.5 * v2 - (p_gm + b.gm_m3_per_s2) / r2.sqrt();
            // Seule une énergie strictement négative est liée ; une énergie non finie est refusée aussi.
            (!matches!(energy.partial_cmp(&0.0), Some(std::cmp::Ordering::Less))).then_some(b.id)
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

    fn check_toward_analytic(&self, rank: usize, t_e: f64) -> Result<(), WorldError> {
        let primary = self.analytic_primary(rank)?;
        let states = self.read_region_states(rank, t_e)?;
        let bodies = self.region_bodies(rank, &states)?;
        match first_unbound(primary, &bodies, &states) {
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
        check_region_overlap(&bodies)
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
            ))),
            Err(e) => {
                self.restore_snapshot(&before)?;
                Ok(Processed::Skipped(SkipReason::of(&e)))
            }
        }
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
        if let Some(object) = first_unbound(primary, bodies, states) {
            return Err(refused(FidelityRefusal::UnboundOrbit(object)));
        }
        let gm = bodies.iter().map(|b| b.gm_m3_per_s2).collect();
        let region = AnalyticRegion::with_masses(t_e, primary, gm, states.to_vec())?;
        Ok(Box::new(region.readable_from(t_e)))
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
        let massive: Vec<BodyState> = bodies
            .iter()
            .filter(|b| b.role == DynamicsRole::Massive)
            .map(|b| BodyState {
                position_m: b.state.position_m,
                velocity_m_per_s: b.state.velocity_m_per_s,
                gm_m3_per_s2: b.gm_m3_per_s2,
                radius_m: b.radius_m,
            })
            .collect();
        let mut params = default_step_params(t_e, DEFAULT_EPS);
        params.dt_max_test_mass_s = test_mass_dt_max_s(&massive, primary.map(|_| 0));
        let build = RegionBuild {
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
        let integrator = Ias15::new(Ias15Config::default()).map_err(WorldError::Sim)?;
        let region = NBodyRegion::new(&build, integrator, forces, params, self.cfg.threads)?;
        Ok(Box::new(region))
    }
}

/// Recouvrement de sphères à `t_e` sur TOUTE la région au retour en N-corps (décision O-2, jusqu'au lot P6) : pour
/// chaque paire dont un corps au moins est massif, `d <= R_a + R_b`. Une paire de masses-tests n'a pas de sphère.
fn check_region_overlap(bodies: &[RegionBody]) -> Result<(), WorldError> {
    for (i, a) in bodies.iter().enumerate() {
        for b in &bodies[i + 1..] {
            if a.role != DynamicsRole::Massive && b.role != DynamicsRole::Massive {
                continue;
            }
            let d2: f64 = (0..3)
                .map(|k| {
                    let d = a.state.position_m[k] - b.state.position_m[k];
                    d * d
                })
                .sum();
            let reach = a.radius_m + b.radius_m;
            if d2 <= reach * reach {
                return Err(WorldError::EventOverlap {
                    object: a.id,
                    body: b.id,
                });
            }
        }
    }
    Ok(())
}

/// Rapport de l'événement : vers l'analytique ou le figé, l'avertissement « non modélisé » (limites de
/// modele-dynamique.md : ni contacts, ni perturbations, ni orbite non liée) ; vers N-corps, rien à signaler.
fn fidelity_report(report: Option<Report>, target: Fidelity) -> Option<Report> {
    if target == Fidelity::NBody {
        return report;
    }
    let mut report = report.unwrap_or_else(|| Report {
        title: MessageKey::from_static(REPORT_TITLE),
        items: Vec::new(),
        warnings: Vec::new(),
    });
    report
        .warnings
        .push(MessageKey::from_static(warning::FIDELITY_NOT_MODELLED));
    Some(report)
}
