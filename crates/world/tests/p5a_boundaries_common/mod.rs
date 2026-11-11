//! Aide partagée de `p5a_boundaries.rs` et `p5a_boundaries_host.rs`.

#![allow(dead_code, unused_imports)]

use super::p5a_common;
use super::support;

pub use std::sync::Arc;

pub use p5a_common::{
    Fixture, advance_sliced, all_objects, concrete_region, default_policy, kind, modify_state,
    new_bare_world, new_bare_world_at, new_world, new_world_registries, region_build, registries,
    registries_with, state_bits, state_json, t, tm_ids,
};
pub use pandora_events::{Change, EventEnvelope, EventKey, EventKind, EventLog, EventOrigin};
pub use pandora_model::galactic::solar_system_origin;
pub use pandora_model::{
    CategoryRegistry, DynamicsRole, EventId, Fidelity, ObjectId, ObjectStore, Region, RegionId,
    RenderHint, StateVector,
};
pub use pandora_sim::constants::DAY_S;
pub use pandora_world::world::RegionSlot;
pub use pandora_world::{EventClass, EventStatus, FrozenRegion, ReplaySlice, World, WorldError};
pub use serde_json::json;

pub fn json_state(s: StateVector) -> serde_json::Value {
    serde_json::to_value(s).unwrap()
}

/// État d'un corps dans le repère local, lu dans un monde sans masse-test avancé à `days`.
pub fn body_at(fx: &Fixture, id: ObjectId, days: f64) -> StateVector {
    let mut w = new_bare_world(fx, 1);
    w.advance_to(t(days)).unwrap();
    w.local_state_of(id, t(days)).unwrap()
}

pub fn shifted(s: StateVector, dr: [f64; 3], dv: [f64; 3]) -> StateVector {
    StateVector {
        position_m: [0, 1, 2].map(|k| s.position_m[k] + dr[k]),
        velocity_m_per_s: [0, 1, 2].map(|k| s.velocity_m_per_s[k] + dv[k]),
    }
}

/// L'événement de simulation unique du journal : l'impact (type, origine, époque), appliqué, après la cause.
pub fn only_impact(w: &World, cause: EventId, epoch_tdb_s: f64, what: &str) -> EventEnvelope {
    let impacts: Vec<EventEnvelope> = w
        .event_log()
        .iter()
        .filter(|e| e.origin == EventOrigin::Simulation)
        .cloned()
        .collect();
    assert_eq!(impacts.len(), 1, "{what} : un seul impact, {impacts:?}");
    let impact = impacts[0].clone();
    assert_eq!(impact.kind.0, "impact", "{what}");
    assert_eq!(
        impact.epoch_tdb_s.to_bits(),
        epoch_tdb_s.to_bits(),
        "{what} : époque = t_e"
    );
    let cause_key = EventKey::from(w.event_log().get(cause).expect("cause"));
    assert!(
        EventKey::from(&impact) > cause_key,
        "{what} : l'utilisateur passe d'abord"
    );
    assert_eq!(
        w.event_status(impact.id),
        Some(EventStatus::Applied),
        "{what}"
    );
    impact
}
