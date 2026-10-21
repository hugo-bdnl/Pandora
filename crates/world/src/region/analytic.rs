//! Région analytique : `ConicElements` par objet autour du primaire (lot P7).
#![expect(unused_variables)]

use pandora_events::Change;
use pandora_model::{Fidelity, ModelId, StateVector};
use pandora_sim::Contact;

use super::{PropagatorSnapshot, RegionPropagator};
use crate::error::WorldError;

pub struct AnalyticRegion {
    _private: (),
}

impl RegionPropagator for AnalyticRegion {
    fn fidelity(&self) -> Fidelity {
        unimplemented!("lot P7")
    }

    fn model(&self) -> ModelId {
        unimplemented!("lot P7")
    }

    fn time_tdb_s(&self) -> f64 {
        unimplemented!("lot P7")
    }

    fn advance_to(&mut self, t_tdb_s: f64) -> Result<Vec<Contact>, WorldError> {
        unimplemented!("lot P7")
    }

    fn state(&self, local: usize, t_tdb_s: f64) -> Result<StateVector, WorldError> {
        unimplemented!("lot P7")
    }

    fn apply(&mut self, change: &Change, local: Option<usize>) -> Result<(), WorldError> {
        unimplemented!("lot P7")
    }

    fn snapshot(&self) -> Box<dyn PropagatorSnapshot> {
        unimplemented!("lot P7")
    }

    fn restore(&mut self, s: &dyn PropagatorSnapshot) -> Result<(), WorldError> {
        unimplemented!("lot P7")
    }

    fn hash_into(&self, h: &mut sha2::Sha256) {
        unimplemented!("lot P7")
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
