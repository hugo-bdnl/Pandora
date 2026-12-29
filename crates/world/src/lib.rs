//! Façade `World` : régions, temps, snapshots (ADR-0013, ADR-0015), fil de simulation. Sans GPU.
#![forbid(unsafe_code)]

mod classify;
pub mod error;
pub mod event_status;
pub mod frame_state;
pub mod host;
pub mod light_time;
pub mod orientation;
pub mod publish_view;
pub mod region;
pub mod snapshots;
pub mod solar_build;
pub mod solar_systems;
pub mod time;
mod time_travel;
mod view_states;
pub mod visitors;
pub mod world;
mod world_advance;
mod world_aim;
mod world_contacts;
mod world_events;
mod world_fidelity;
mod world_field;
mod world_massive;
mod world_regions;
mod world_report;
mod world_save;
mod world_scenario;
mod world_suspend;
pub mod zonal;

pub use classify::EventClass;
pub use error::{FidelityRefusal, WorldError};
pub use event_status::{EventStatus, JumpLoss, MASSIVE_UNSUPPORTED_KEY, ReplaySlice, SkipReason};
pub use frame_state::{FrameState, ObjectSample};
pub use host::{HostCommand, HostHandle, HostNotice, TakenFrame, ViewDiagnostics, spawn};
pub use light_time::{LIGHT_TIME_ITERATIONS, LightTime, Retarded, solve_light_time};
pub use publish_view::PublishView;
pub use region::SystemOffsets;
pub use region::{
    AnalyticRegion, ContactResolution, FrozenRegion, NBodyRegion, NBodySnapshot, Occurrence,
    PropagatorSnapshot, RegionPropagator,
};
pub use snapshots::{SnapshotClass, SnapshotPolicy, SnapshotStats};
pub use solar_build::{
    SolarBuild, solar_initial_conditions, solar_initial_conditions_tweaked, test_mass_object,
};
pub use time::{SimClock, TimeError, UtcDateTime, tdb_s_to_utc, utc_to_tdb_s};
pub use view_states::ViewStates;
pub use world::Origin;
pub use world::{AdvanceReport, World, WorldConfig};
#[doc(hidden)]
pub use world_advance::contact_nudges;
pub use world_contacts::SIMULATION_SEQ_BASE;
pub use world_events::EventsView;
pub use world_massive::{ChangedBody, massive_warnings, warning};
pub use world_save::{GameMeta, GameSource};
pub use world_scenario::ScenarioMeta;
pub use world_suspend::{LONG_ADVANCE_KIND, LONG_ADVANCE_THRESHOLD_S};
pub use zonal::{ZonalConstants, ZonalStatus};

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
