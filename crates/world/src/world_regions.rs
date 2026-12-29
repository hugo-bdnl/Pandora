//! Régions créées à l'exécution (E2.1 lot 5, ADR-0030) : application de `AddRegion`, instant de naissance d'une région et
//! décalage d'une origine depuis celle du système solaire. Méthodes de [`World`], fichier séparé de `world.rs`.

use std::collections::BTreeMap;
use std::sync::Arc;

use pandora_coords::UniversePos;
use pandora_events::{Change, EventEnvelope, EventOutcome, MAX_CREATED_REGIONS};
use pandora_model::{DynamicsRole, Fidelity, Object, Region, RegionId, StateVector, keys};

use crate::error::WorldError;
use crate::event_status::{EventStatus, SkipReason};
use crate::region::{RegionPropagator, invalid};
use crate::world::{
    Engine, RegionBody, RegionBuild, SOLAR_SYSTEM_REGION, World, solar_nbody_region,
};
use crate::world_events::Processed;

/// Décalage de l'origine de `region` depuis celle de la région 0, m.
pub(crate) fn region_offset_m(regions: &[Region], region: RegionId) -> Option<[f64; 3]> {
    let origin = |id: RegionId| regions.iter().find(|r| r.id == id).map(|r| r.origin);
    Some(UniversePos::delta_m(origin(SOLAR_SYSTEM_REGION)?, origin(region)?).to_array())
}

impl World {
    /// Prochain `RegionId` libre (monotone, jamais restauré, jamais réutilisé).
    pub fn next_region_id(&self) -> u32 {
        self.next_region_id
    }

    /// Instant de création de chaque région créée par un événement du journal. Vide dans un monde à une seule région et sans
    /// lecture du journal.
    pub(crate) fn region_births(&self) -> BTreeMap<RegionId, f64> {
        let Some(registries) = self.registries.as_ref() else {
            return BTreeMap::new();
        };
        if self.regions.len() < 2 {
            return BTreeMap::new();
        }
        let mut births = BTreeMap::new();
        for envelope in self.log.iter() {
            let Some(event_type) = registries.events.get(&envelope.kind) else {
                continue;
            };
            for id in event_type.created_region_ids(&envelope.payload) {
                births.insert(RegionId(id), envelope.epoch_tdb_s);
            }
        }
        births
    }

    /// Événements du journal qui créent (ou créeront) une région, ignorés exclus.
    pub(crate) fn region_creations(&self) -> usize {
        let Some(registries) = self.registries.as_ref() else {
            return 0;
        };
        self.log
            .iter()
            .filter(|e| !matches!(self.statuses.get(&e.id), Some(EventStatus::Skipped(_))))
            .filter(|e| {
                registries
                    .events
                    .get(&e.kind)
                    .is_some_and(|t| !t.created_region_ids(&e.payload).is_empty())
            })
            .count()
    }

    /// Propagateur d'une région neuve : un seul corps, son primaire, N-corps, ancré à `t_e`.
    fn new_region_propagator(
        &self,
        region: &Region,
        object: &Object,
        state: StateVector,
        t_e: f64,
    ) -> Result<Box<dyn RegionPropagator>, WorldError> {
        if region.id == SOLAR_SYSTEM_REGION || self.regions.iter().any(|r| r.id == region.id) {
            return Err(invalid(format!("région {} déjà présente", region.id.0)));
        }
        if self
            .regions
            .iter()
            .filter(|r| r.id != SOLAR_SYSTEM_REGION)
            .count()
            >= MAX_CREATED_REGIONS
        {
            return Err(WorldError::TooManyRegions {
                max: MAX_CREATED_REGIONS,
            });
        }
        let massive = self
            .categories
            .get(&object.category)
            .is_some_and(|c| c.dynamics_role() == DynamicsRole::Massive);
        if !massive
            || object.region != region.id
            || region.primary != Some(object.id)
            || region.fidelity != Fidelity::NBody
        {
            return Err(invalid("région créée : primaire massif N-corps exigé"));
        }
        let quantity = |key: &str| {
            object
                .properties
                .get(&pandora_model::PropertyKey::new(key))
                .map_or(0.0, |q| q.value_si)
        };
        let build = RegionBuild {
            // Une région créée à l'exécution ne contient jamais de visiteur réel.
            non_gravity: Vec::new(),
            t0_tdb_s: t_e,
            grid_epoch_tdb_s: t_e,
            primary: Some(object.id),
            bodies: vec![RegionBody {
                id: object.id,
                role: DynamicsRole::Massive,
                state,
                gm_m3_per_s2: quantity(keys::GM),
                radius_m: quantity(keys::RADIUS),
            }],
            solar_1pn: true,
            test_mass_categories: self
                .categories
                .iter()
                .filter(|c| c.dynamics_role() == DynamicsRole::TestMass)
                .map(|c| c.id())
                .collect(),
            zonal: None,
            systems: None,
            flat_planets: Arc::default(),
        };
        solar_nbody_region(&build, self.cfg.threads)
    }

    /// `AddRegion` suivi de l'`AddObject` de son primaire, à `t_e` : tout ou rien, rien n'est écrit avant que la région
    /// soit construite et l'objet validé. La région prend sa place dans l'ordre des `RegionId`.
    pub(crate) fn process_add_region(
        &mut self,
        envelope: &EventEnvelope,
        outcome: EventOutcome,
        t_e: f64,
    ) -> Result<Processed, WorldError> {
        let skip = |e: &WorldError| Ok(Processed::Skipped(SkipReason::of(e)));
        let [
            Change::AddRegion { region },
            Change::AddObject {
                object,
                state: Some(state),
            },
        ] = outcome.changes.as_slice()
        else {
            return skip(&invalid(
                "AddRegion : un AddObject avec état doit le suivre",
            ));
        };
        let propagator = match self.new_region_propagator(region, object, *state, t_e) {
            Ok(p) => p,
            Err(e) => return skip(&e),
        };
        let store = match self.store.with_object(object.clone(), &self.categories) {
            Ok(store) => store,
            Err(e) => return skip(&WorldError::Model(e)),
        };
        let before = Arc::new(self.capture());
        self.snapshots.record_event_shared(before);
        let rank = self.regions.partition_point(|r| r.id < region.id);
        Arc::make_mut(&mut self.regions).insert(rank, region.clone());
        self.engines.insert(
            rank,
            Engine {
                propagator,
                locals: Arc::new(vec![object.id]),
            },
        );
        self.store = store;
        self.creations.insert(object.id, envelope.id);
        self.next_runtime_object_id = self
            .next_runtime_object_id
            .max(object.id.0.saturating_add(1));
        self.next_region_id = self.next_region_id.max(region.id.0.saturating_add(1));
        self.rebuild_index();
        Ok(Processed::Applied(outcome.report))
    }
}
