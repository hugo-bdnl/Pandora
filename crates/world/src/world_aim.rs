//! Branchement de la visée dans le monde (lot P6d2 ; EF-23, CA-43 ; ADR-0023 point 5 ; modele-dynamique.md § Tir visé et
//! § Domaine du tir visé) : `StateLookup::aimed_state` d'un événement `spawn-body` visé est répondu par le bac à sable
//! de [`pandora_sim::aim`], posé sur la région N-corps de la cible.
//!
//! Entrées du bac à sable, toutes lues à `t_e` (le monde y est déjà) : l'état de chaque corps massif de la région dans
//! la sortie dense (repère local de la région, ordre des indices locaux, donc de l'état de l'intégrateur), `GM` et
//! rayon du magasin, le primaire et le 1PN de `field_report`, `dt_max` des masses-tests par la règle D61
//! (`test_mass_dt_max_s`) et les paramètres de pas de production (`default_step_params`, `DEFAULT_EPS`).
//!
//! La réponse est une fonction pure de ces entrées et de la requête (ADR-0005) : rien n'est écrit dans le monde, ni dans
//! la région (aucune coupe), et aucune horloge n'intervient. Elle ne dépend donc ni du nombre de fils, ni de la cadence
//! d'`advance_to`, ni d'un retour arrière (les états massifs à `t_e` sont ceux des polynômes de la grille fixe).
//!
//! Erreurs : `AimFailed(motif)` quand la visée n'aboutit pas ou que le bac à sable échoue (l'événement est alors ignoré
//! avec ce motif, ADR-0021 règle 6, jamais refusé à la saisie) ; `AimUnavailable` hors région N-corps ; cible inconnue
//! ou sans dynamique massive : erreur de modèle ou `AimFailed`.

use pandora_events::{AimQuery, EventError};
use pandora_model::{DynamicsRole, ModelError, ObjectId, PropertyKey, StateVector, keys};
use pandora_sim::aim::{AimError, AimRequest, aimed_initial_state_with};
use pandora_sim::constants::DEFAULT_EPS;
use pandora_sim::testmass::ResidualPoint;
use pandora_sim::{BodyState, ForceKernel, ForceModel, State, test_mass_dt_max_s};

use crate::error::WorldError;
use crate::region::nbody::default_step_params;
use crate::world::World;

fn aim_failed(reason: impl Into<String>) -> WorldError {
    WorldError::Event(EventError::AimFailed(reason.into()))
}

impl World {
    /// Bac à sable de la région N-corps de la cible à `t_e` (états massifs lus à `t_e`, GM et rayons du magasin,
    /// primaire, 1PN de `field_report`, `dt_max` par `test_mass_dt_max_s`) : état initial du projectile à `t_e`, dans le
    /// repère local de la région, tel qu'il touche la cible à `query.impact_epoch_tdb_s` à `TOL-24` près.
    ///
    /// # Errors
    /// Cible inconnue ; région qui n'est pas N-corps (`AimUnavailable`) ; cible sans dynamique massive ; visée qui
    /// n'aboutit pas (`AimFailed`, motif en clair) ; échec numérique du bac à sable (`Sim`).
    pub(crate) fn aimed_state(
        &self,
        query: &AimQuery,
        t_e_tdb_s: f64,
    ) -> Result<StateVector, WorldError> {
        let &(rank, _) = self
            .index
            .get(&query.target)
            .ok_or(WorldError::Model(ModelError::UnknownObject(query.target)))?;
        let report = self.engines[rank]
            .propagator
            .field_report()
            .ok_or(WorldError::Event(EventError::AimUnavailable))?;
        let (start, ids, locals) = self.massive_start(rank, t_e_tdb_s, query.target)?;
        let mut model = self.engines[rank]
            .propagator
            .aim_model(&locals)?
            .unwrap_or_default();
        let target = ids
            .iter()
            .position(|id| *id == query.target)
            .ok_or_else(|| aim_failed("la cible n'est pas un corps massif de sa région"))?;
        // `delta_B` du système de la cible : sur le projectile seul (règle 4), jamais sur les lunes du bac à sable (voir `massive_start`).
        if let Some(context) = &self.systems {
            for (system, def) in context.defs.iter().enumerate() {
                let of_target = def.planet == query.target || def.members.contains(&query.target);
                if def.residual_gm_m3_per_s2 == 0.0
                    || !of_target
                    || !self.engines[rank].propagator.has_live_subsystem(system)
                {
                    continue;
                }
                // Point au centroïde courant `Somme mu_i r_i / mu_S` des corps du système présents dans le bac à sable (§ 4.2 règle 4).
                let bodies: Vec<usize> = std::iter::once(def.planet)
                    .chain(def.members.iter().copied())
                    .filter_map(|id| ids.iter().position(|i| *i == id))
                    .collect();
                if !bodies.is_empty() {
                    model.projectile_residuals.push(ResidualPoint {
                        bodies,
                        gm_m3_per_s2: def.residual_gm_m3_per_s2,
                    });
                }
            }
        }
        let mut params = default_step_params(t_e_tdb_s, DEFAULT_EPS);
        params.dt_max_test_mass_s = test_mass_dt_max_s(&start.bodies, report.primary);
        let forces = ForceModel {
            kernel: ForceKernel::Pairwise,
            solar_1pn: report.forces_1pn,
        };
        let request = AimRequest {
            target,
            t_impact_tdb_s: query.impact_epoch_tdb_s,
            impact_speed_m_per_s: query.impact_speed_m_per_s,
            arrival_direction: query.arrival_direction,
            impact_parameter: query.impact_parameter,
            azimuth_rad: query.azimuth_rad,
            projectile_radius_m: query.projectile_radius_m,
            projectile_gm_m3_per_s2: query.projectile_gm_m3_per_s2,
        };
        match aimed_initial_state_with(&start, forces, report.primary, &params, &request, &model) {
            Ok((position_m, velocity_m_per_s)) => Ok(StateVector {
                position_m,
                velocity_m_per_s,
            }),
            Err(AimError::Failed(failure)) => Err(aim_failed(failure.to_string())),
            Err(AimError::Sim(e)) => Err(WorldError::Sim(e)),
        }
    }

    /// État massif de la région `rank` à `t_e` (sortie dense, repère local) et identifiants des corps, dans l'ordre des
    /// indices locaux : c'est l'ordre de l'état de l'intégrateur de la région (primaire à l'indice 0).
    fn massive_start(
        &self,
        rank: usize,
        t_e_tdb_s: f64,
        target: ObjectId,
    ) -> Result<(State, Vec<ObjectId>, Vec<usize>), WorldError> {
        let quantity = |object: &pandora_model::Object, key: &str| {
            object
                .properties
                .get(&PropertyKey::new(key))
                .map_or(0.0, |q| q.value_si)
        };
        let engine = &self.engines[rank];
        let (mut bodies, mut ids, mut locals) = (Vec::new(), Vec::new(), Vec::new());
        for (local, id) in engine.locals.iter().enumerate() {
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
            if role != DynamicsRole::Massive {
                continue;
            }
            let state = engine.propagator.state(local, t_e_tdb_s)?;
            bodies.push(BodyState {
                position_m: state.position_m,
                velocity_m_per_s: state.velocity_m_per_s,
                gm_m3_per_s2: quantity(object, keys::GM),
                radius_m: quantity(object, keys::RADIUS),
            });
            ids.push(*id);
            locals.push(local);
        }
        // Bac à sable à un bloc, sans point B : `delta_B` des systèmes vivants autres que celui de la cible est porté par la planète
        // (règle 8 du § 4.2 ; pour un corps extérieur l'écart est dipolaire, négligeable). Celui du système de la cible n'agit que sur
        // le projectile (`AimModel::projectile_residuals`, au centroïde courant du système) : porté par la planète du bac à sable, il ferait
        // dériver les lunes de `2 delta_B / mu_S` pour un état initial fixé (6,4e-6 pour Saturne : Titan à 23,6 s de `TOL-24`, mesuré), ce
        // que le produit ne fait pas.
        if let Some(context) = &self.systems {
            for (rank, def) in context.defs.iter().enumerate() {
                let of_target = def.planet == target || def.members.contains(&target);
                if def.residual_gm_m3_per_s2 == 0.0
                    || of_target
                    || !engine.propagator.has_live_subsystem(rank)
                {
                    continue;
                }
                if let Some(at) = ids.iter().position(|id| *id == def.planet) {
                    bodies[at].gm_m3_per_s2 += def.residual_gm_m3_per_s2;
                }
            }
        }
        Ok((
            State {
                t_tdb_s: t_e_tdb_s,
                bodies,
            },
            ids,
            locals,
        ))
    }
}
