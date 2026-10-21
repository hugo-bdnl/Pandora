//! Intégrateur IAS15 (lot P1, porté).
#![expect(unused_variables)]

use crate::forces::ForceModel;
use crate::integrator::Integrator;
use crate::state::{SimError, State};
use crate::step_polynomial::StepPolynomial;

/// Résultat d'un pas (champs du prototype).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StepResult {
    pub t_start_tdb_s: f64,
    pub t_end_tdb_s: f64,
    pub dt_s: f64,
    pub iterations: usize,
    pub rejections: usize,
}

/// Intégrateur IAS15.
#[derive(Debug)]
pub struct Ias15 {
    _private: (),
}

/// État de reprise complet d'IAS15 (lot P1).
#[derive(Debug, Clone)]
pub struct Ias15Snapshot {
    _private: (),
}

impl Integrator for Ias15 {
    type Snapshot = Ias15Snapshot;

    fn reset(&mut self, initial: &State, forces: ForceModel) -> Result<(), SimError> {
        unimplemented!("lot P1")
    }

    fn step_toward(&mut self, t_tdb_s: f64) -> Result<StepResult, SimError> {
        unimplemented!("lot P1")
    }

    fn time_tdb_s(&self) -> f64 {
        unimplemented!("lot P1")
    }

    fn state(&self) -> State {
        unimplemented!("lot P1")
    }

    fn step_polynomial(&self) -> &StepPolynomial {
        unimplemented!("lot P1")
    }

    fn snapshot(&self) -> Self::Snapshot {
        unimplemented!("lot P1")
    }

    fn restore(&mut self, s: &Self::Snapshot) {
        unimplemented!("lot P1")
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
