//! Région N-corps : massif `I` + masses-tests (lot P3).
#![expect(unused_variables)]

use std::marker::PhantomData;

use pandora_events::Change;
use pandora_model::{Fidelity, ModelId, StateVector};
use pandora_sim::{Contact, Integrator, StepParams, TestMassSnapshot};

use super::{PropagatorSnapshot, RegionPropagator};
use crate::error::WorldError;

/// Massif `I` + `TestMassPropagator` + `StepParams`.
pub struct NBodyRegion<I: Integrator> {
    _integrator: PhantomData<I>,
}

/// Snapshot en un point de synchronisation `t_S` : massif = état de reprise au début du pas qui contient `t_S`
/// (ADR-0009 règle 7) ; masses-tests = état commun à `t_S`. Les trois champs sont obligatoires.
pub struct NBodySnapshot<I: Integrator> {
    pub massive: I::Snapshot,
    pub test_masses: TestMassSnapshot,
    pub params: StepParams,
}

impl<I: Integrator> RegionPropagator for NBodyRegion<I> {
    fn fidelity(&self) -> Fidelity {
        unimplemented!("lot P3")
    }

    fn model(&self) -> ModelId {
        unimplemented!("lot P3")
    }

    fn time_tdb_s(&self) -> f64 {
        unimplemented!("lot P3")
    }

    fn advance_to(&mut self, t_tdb_s: f64) -> Result<Vec<Contact>, WorldError> {
        unimplemented!("lot P3")
    }

    fn state(&self, local: usize, t_tdb_s: f64) -> Result<StateVector, WorldError> {
        unimplemented!("lot P3")
    }

    fn apply(&mut self, change: &Change, local: Option<usize>) -> Result<(), WorldError> {
        unimplemented!("lot P3")
    }

    fn snapshot(&self) -> Box<dyn PropagatorSnapshot> {
        unimplemented!("lot P3")
    }

    fn restore(&mut self, s: &dyn PropagatorSnapshot) -> Result<(), WorldError> {
        unimplemented!("lot P3")
    }

    fn hash_into(&self, h: &mut sha2::Sha256) {
        unimplemented!("lot P3")
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
