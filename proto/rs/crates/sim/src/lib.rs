//! Physique N-corps IAS15 (spec 002, F9/F10) : intégrateur, noyaux de force, chargement de scène, hachage d'état.
#![forbid(unsafe_code)]

pub mod coefficients;
pub mod compensated_sum;
pub mod constants;
pub mod det_math;
pub mod forces;
pub mod fp_env;
pub mod ias15;
mod ias15_core;
pub mod runner;
pub mod scene;
pub mod state_hash;
pub mod step_polynomial;

pub use ias15::{ForceKernel, Ias15, Ias15Config, Snapshot, StepResult};
pub use scene::{BodyState, Scene, SimError, State, load_scene, parse_scene};
pub use state_hash::{state_hash, to_hex};
pub use step_polynomial::StepPolynomial;
