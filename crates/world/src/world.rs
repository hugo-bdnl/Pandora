//! Façade `World` (lots P7, P3, P4, P5, P6, P8 en chaîne).
#![expect(unused_variables)]

use std::sync::Arc;

use pandora_coords::UniversePos;
use pandora_data::{DataRoot, DataSet, InitialConditions};
use pandora_events::{EventKind, Registries, Report};
use pandora_model::{EventId, ObjectId, ObjectStore, Region, SelectedState};
use pandora_scenario::Scenario;

use crate::error::WorldError;
use crate::frame_state::FrameState;
use crate::snapshots::{SnapshotPolicy, SnapshotStats};

#[derive(Debug, Clone)]
pub struct WorldConfig {
    pub snapshot_policy: SnapshotPolicy,
    pub threads: usize,
}

/// Magasin, régions + propagateurs, journal, snapshots, registres.
pub struct World {
    _private: (),
}

#[derive(Debug, Clone)]
pub struct AdvanceReport {
    pub applied: Vec<EventId>,
    pub reports: Vec<(EventId, Report)>,
    pub contacts: Vec<EventId>,
}

impl World {
    pub fn new(
        reg: Arc<Registries>,
        init: InitialConditions,
        solar_system_origin: UniversePos,
        cfg: WorldConfig,
    ) -> Result<Self, WorldError> {
        unimplemented!("lot P7")
    }

    /// EF-31.
    pub fn from_scenario(
        reg: Arc<Registries>,
        root: &DataRoot,
        ds: &DataSet,
        s: &Scenario,
        cfg: WorldConfig,
    ) -> Result<Self, WorldError> {
        unimplemented!("lot P8")
    }

    pub fn to_scenario(&self) -> Scenario {
        unimplemented!("lot P8")
    }

    pub fn time_tdb_s(&self) -> f64 {
        unimplemented!("lot P7")
    }

    /// Applique les événements dus à leur instant exact.
    pub fn advance_to(&mut self, t_tdb_s: f64) -> Result<AdvanceReport, WorldError> {
        unimplemented!("lot P7")
    }

    pub fn submit(
        &mut self,
        kind: EventKind,
        epoch_tdb_s: f64,
        payload: serde_json::Value,
    ) -> Result<EventId, WorldError> {
        unimplemented!("lot P5")
    }

    /// EF-15.
    pub fn cancel(&mut self, id: EventId) -> Result<(), WorldError> {
        unimplemented!("lot P5")
    }

    /// EF-08.
    pub fn rewind_to(&mut self, t_tdb_s: f64) -> Result<(), WorldError> {
        unimplemented!("lot P4")
    }

    /// EF-07, nouvelle ancre.
    pub fn jump_to(
        &mut self,
        root: &DataRoot,
        ds: &DataSet,
        t_tdb_s: f64,
    ) -> Result<(), WorldError> {
        unimplemented!("lot P4")
    }

    pub fn objects(&self) -> &ObjectStore {
        unimplemented!("lot P7")
    }

    pub fn regions(&self) -> &[Region] {
        unimplemented!("lot P7")
    }

    pub fn state_of(&self, id: ObjectId) -> Option<SelectedState> {
        unimplemented!("lot P7")
    }

    /// Échantillonne les polynômes, ne coupe aucun pas.
    pub fn publish(&self, t_tdb_s: f64, out: &mut FrameState) -> Result<(), WorldError> {
        unimplemented!("lot P7")
    }

    pub fn state_hash(&self) -> [u8; 32] {
        unimplemented!("lot P7")
    }

    pub fn snapshot_stats(&self) -> SnapshotStats {
        unimplemented!("lot P4")
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
