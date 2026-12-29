//! Physique N-corps IAS15 (ADR-0009, ADR-0010) : intégrateur, forces, masses-tests, Kepler, hachage d'état.
//!
//! Lot P1 : noyau porté du prototype (`coefficients`, `compensated_sum`, `constants`, `det_math`, `forces`, `fp_env`,
//! `ias15`, `ias15_core`, `integrator`, `runner`, `state`, `state_hash`, `step_polynomial`). Lot P3 : `testmass/`
//! (masses-tests en pas découplés). `collision` (P6) reste un squelette de L0.
#![forbid(unsafe_code)]

pub mod aim;
pub mod codec;
pub mod coefficients;
pub mod collision;
pub mod compensated_sum;
pub mod constants;
pub mod det_math;
pub mod disruption;
pub mod earth_precession;
pub mod ellipsoid;
pub mod forces;
pub mod forces_zonal;
pub mod fp_env;
pub mod hyperbola;
pub mod ias15;
mod ias15_codec;
mod ias15_core;
pub mod iau_pole;
pub mod integrator;
pub mod kepler;
pub mod runner;
pub mod state;
pub mod state_hash;
pub mod step_polynomial;
pub mod subsystem;
pub mod testmass;
pub mod tidal;

pub use collision::{Contact, earliest_contact, earliest_contact_with_shapes};
pub use earth_precession::EARTH_PRECESSION_START_TDB_S;
pub use forces::{ForceKernel, ForceModel, PRIMARY_BODY_INDEX};
pub use forces_zonal::{ZonalBody, ZonalBodySpec, ZonalField};
pub use ias15::{Ias15, Ias15Config, Ias15Snapshot, StepResult};
pub use iau_pole::{IauPole, PoleAngle};
pub use integrator::{Integrator, StepParams};
pub use kepler::{ConicElements, elements_from_state, state_from_elements};
pub use state::{BodyState, SimError, State};
pub use state_hash::{combine_hashes, state_hash, to_hex};
pub use step_polynomial::StepPolynomial;
pub use testmass::{
    COMPANION_COST_PERIHELION_M, COMPANION_MIN_GM_M3_PER_S2, PolynomialRing, ShardStats,
    TestMassConfig, TestMassField, TestMassPropagator, TestMassSet, TestMassSnapshot,
    is_test_mass_dt_max_s, test_mass_dt_max_s,
};
