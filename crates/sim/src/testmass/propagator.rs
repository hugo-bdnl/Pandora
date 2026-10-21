//! Propagateur de masses-tests (lot P3, ADR-0009).
#![expect(unused_variables)]

use crate::state::SimError;
use crate::step_polynomial::StepPolynomial;

/// Jeu de masses-tests, SoA : x, v, résidus, état de prédicteur par particule (lot P3).
#[derive(Debug, Clone)]
pub struct TestMassSet {
    _private: (),
}

/// Configuration du propagateur (lot P3 : champs à définir ; type absent du contrat).
#[derive(Debug, Clone)]
pub struct TestMassConfig {
    _private: (),
}

/// Anneau, blocs dyadiques, `t_g` (lot P3).
#[derive(Debug)]
pub struct TestMassPropagator {
    _private: (),
}

/// État de reprise des masses-tests : environ 52 `f64` par particule + `t_g` (lot P3).
#[derive(Debug, Clone)]
pub struct TestMassSnapshot {
    _private: (),
}

impl TestMassPropagator {
    pub fn new(set: TestMassSet, config: TestMassConfig) -> Result<Self, SimError> {
        unimplemented!("lot P3")
    }

    pub fn push_polynomial(&mut self, p: &StepPolynomial) {
        unimplemented!("lot P3")
    }

    pub fn advance_validated_to(&mut self, t_tdb_s: f64) -> Result<(), SimError> {
        unimplemented!("lot P3")
    }

    pub fn sample_into(
        &self,
        t_tdb_s: f64,
        out_position_m: &mut [[f64; 3]],
    ) -> Result<(), SimError> {
        unimplemented!("lot P3")
    }

    pub fn snapshot(&self) -> TestMassSnapshot {
        unimplemented!("lot P3")
    }

    pub fn restore(&mut self, s: &TestMassSnapshot) {
        unimplemented!("lot P3")
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
