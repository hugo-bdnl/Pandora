//! Fil de simulation (ENF-20), jamais bloqué par la présentation (lot P4).
#![expect(unused_variables)]

use std::path::PathBuf;
use std::sync::Arc;

use pandora_data::{DataRoot, DataSet};
use pandora_events::{EventKind, Report};
use pandora_model::{EventId, MessageKey, ObjectId, ObjectStore, Region, SelectedState};
use pandora_scenario::ImportWarning;

use crate::error::WorldError;
use crate::frame_state::FrameState;
use crate::snapshots::SnapshotStats;
use crate::world::World;

#[derive(Debug, Clone, PartialEq)]
pub enum HostCommand {
    SetWarp(f64),
    Pause(bool),
    Submit {
        kind: EventKind,
        epoch_tdb_s: f64,
        payload: serde_json::Value,
    },
    Cancel(EventId),
    Rewind(f64),
    Jump(f64),
    Export(PathBuf),
    Import(PathBuf),
    Shutdown,
}

#[derive(Debug, Clone, PartialEq)]
pub enum HostNotice {
    EventApplied(EventId),
    Report(EventId, Report),
    Imported(Vec<ImportWarning>),
    Exported(PathBuf),
    Progress {
        replay_fraction: f64,
    },
    /// `MessageKey(Cow::Borrowed(err.message_key()))`, `err.message_args()`.
    Rejected {
        key: MessageKey,
        args: Vec<(String, String)>,
    },
    Fatal {
        key: MessageKey,
        args: Vec<(String, String)>,
    },
}

/// Canaux + double tampon `FrameState`.
pub struct HostHandle {
    _private: (),
}

pub fn spawn(world: World, root: DataRoot, ds: Arc<DataSet>) -> Result<HostHandle, WorldError> {
    unimplemented!("lot P4")
}

impl HostHandle {
    pub fn send(&self, c: HostCommand) -> Result<(), WorldError> {
        unimplemented!("lot P4")
    }

    pub fn latest_into(&self, t_present_tdb_s: f64, out: &mut FrameState) -> bool {
        unimplemented!("lot P4")
    }

    pub fn notices(&self) -> Vec<HostNotice> {
        unimplemented!("lot P4")
    }

    /// Copie `Arc`, pour l'UI.
    pub fn objects(&self) -> ObjectStore {
        unimplemented!("lot P4")
    }

    pub fn regions(&self) -> Vec<Region> {
        unimplemented!("lot P4")
    }

    /// Dernier état publié.
    pub fn state_of(&self, id: ObjectId) -> Option<SelectedState> {
        unimplemented!("lot P4")
    }

    /// `run.json`, CA-30.
    pub fn snapshot_stats(&self) -> SnapshotStats {
        unimplemented!("lot P4")
    }

    pub fn stop(self) -> Result<(), WorldError> {
        unimplemented!("lot P4")
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
