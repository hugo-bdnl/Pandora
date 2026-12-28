//! `HostCommand::SystemReport` (EF-66) : rapport à la demande, sans toucher ni l'horloge ni la vue.

use std::sync::Arc;

use super::{HostNotice, Worker, lock};
use crate::error::WorldError;

impl Worker {
    pub(super) fn system_report(&mut self) {
        let present_tdb_s = self.clock.bounded_target_tdb_s(self.wall_s()).0;
        let world = lock(&self.shared.world);
        let report = world.system_report(present_tdb_s);
        let refusal = if world.is_suspended() {
            WorldError::AdvanceInProgress
        } else {
            WorldError::EventsUnavailable
        };
        drop(world);
        match report {
            Some(report) => self.push(HostNotice::SystemReport(Arc::new(report))),
            None => self.reject(&refusal),
        }
    }
}
