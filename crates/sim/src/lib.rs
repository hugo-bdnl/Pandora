//! Physique N-corps IAS15 (ADR-0009, ADR-0010) : intégrateur, forces, masses-tests, Kepler, hachage d'état.
#![forbid(unsafe_code)]
#![allow(
    dead_code,
    unused_variables,
    unreachable_code,
    clippy::diverging_sub_expression
)] // squelette L0 : corps `unimplemented!()`, à retirer par le lot propriétaire

pub mod coefficients;
pub mod collision;
pub mod compensated_sum;
pub mod constants;
pub mod det_math;
pub mod forces;
pub mod fp_env;
pub mod ias15;
mod ias15_core;
pub mod integrator;
pub mod kepler;
pub mod runner;
pub mod state;
pub mod state_hash;
pub mod step_polynomial;
pub mod testmass;

pub use collision::{Contact, earliest_contact};
pub use forces::{ForceKernel, ForceModel};
pub use ias15::{Ias15, Ias15Snapshot, StepResult};
pub use integrator::{Integrator, StepParams};
pub use kepler::{ConicElements, elements_from_state, state_from_elements};
pub use state::{BodyState, SimError, State};
pub use state_hash::state_hash;
pub use step_polynomial::StepPolynomial;
pub use testmass::{TestMassConfig, TestMassPropagator, TestMassSet, TestMassSnapshot};

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
