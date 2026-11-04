//! Façade `World` : régions, temps, snapshots (ADR-0013, ADR-0015), fil de simulation. Sans GPU.
#![forbid(unsafe_code)]
#![allow(
    dead_code,
    unused_variables,
    unreachable_code,
    clippy::diverging_sub_expression
)] // squelette L0 : corps `unimplemented!()`, à retirer par le lot propriétaire

pub mod error;
pub mod frame_state;
pub mod host;
pub mod region;
pub mod snapshots;
pub mod solar_build;
pub mod time;
mod time_travel;
pub mod world;

pub use error::WorldError;
pub use frame_state::{FrameState, ObjectSample};
pub use host::{HostCommand, HostHandle, HostNotice, spawn};
pub use region::{
    AnalyticRegion, FrozenRegion, NBodyRegion, NBodySnapshot, PropagatorSnapshot, RegionPropagator,
};
pub use snapshots::{SnapshotClass, SnapshotPolicy, SnapshotStats};
pub use solar_build::{SolarBuild, solar_initial_conditions, test_mass_object};
pub use time::{SimClock, TimeError, UtcDateTime, tdb_s_to_utc, utc_to_tdb_s};
pub use world::{AdvanceReport, World, WorldConfig};

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
