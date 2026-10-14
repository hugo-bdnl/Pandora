//! Physique N-corps IAS15 (spec 002, F9/F10). Squelette L0 : API vides, à remplir par P2/P3.
#![forbid(unsafe_code)]

pub mod coefficients;
pub mod compensated_sum;
pub mod constants;
pub mod det_math;
pub mod forces;
pub mod ias15;
pub mod runner;
pub mod scene;
pub mod state_hash;

pub use ias15::{ForceKernel, Ias15, Ias15Config, Snapshot};
pub use scene::{BodyState, Scene, SimError, State, load_scene};
pub use state_hash::state_hash;
