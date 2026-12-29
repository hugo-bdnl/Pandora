//! Scènes choisies des tests de la supernova : une étoile à l'origine et quelques corps, sans 1PN.
#![allow(dead_code)]

use std::sync::Arc;

use pandora_content::events::supernova::Record;
use pandora_data::InitialConditions;
use pandora_events::EventEnvelope;
use pandora_model::galactic::solar_system_origin;
use pandora_model::{EventId, ObjectId, StateVector};
use pandora_sim::constants::GM_SUN_NOMINAL_M3_PER_S2 as GM_SUN;
use pandora_world::world::{RegionBuild, solar_nbody_region};
use pandora_world::{AdvanceReport, EventStatus, World};
use serde_json::Value;

use crate::p6c_common::{categories, config, massive, norm};
use crate::p8b_common::kind;

pub const STAR: u64 = 0;
pub const BODY: u64 = 1;
pub const R_STAR_M: f64 = 6.957e8;

pub fn state(x: [f64; 3], v: [f64; 3]) -> StateVector {
    StateVector {
        position_m: x,
        velocity_m_per_s: v,
    }
}

/// Étoile de `star_solar` à l'origine et les corps donnés `(id, catégorie, GM, rayon, état)`, sans 1PN.
pub fn scene(star_solar: f64, others: &[(u64, &str, f64, f64, StateVector)]) -> World {
    let mut objects = vec![massive(
        STAR,
        "star",
        star_solar * GM_SUN,
        R_STAR_M,
        state([0.0; 3], [0.0; 3]),
    )];
    objects.extend(
        others
            .iter()
            .map(|&(id, category, gm, radius, s)| massive(id, category, gm, radius, s)),
    );
    let init = InitialConditions {
        t0_tdb_s: 0.0,
        grid_epoch_tdb_s: 0.0,
        objects,
        systems: Vec::new(),
        oblate: Vec::new(),
        digests: Vec::new(),
    };
    World::new_with_factory(
        categories(),
        init,
        solar_system_origin(),
        config(1),
        move |build: &RegionBuild| {
            let mut build = build.clone();
            build.solar_1pn = false;
            solar_nbody_region(&build, 1)
        },
    )
    .expect("monde")
    .with_registries(Arc::new(pandora_content::builtin().expect("registres")))
}

/// Planète d'essai à `r` sur l'axe x, vitesse `(0, v, 0)`.
pub fn planet(r: f64, v: f64) -> (u64, &'static str, f64, f64, StateVector) {
    (
        BODY,
        "planet",
        1.0,
        1.0,
        state([r, 0.0, 0.0], [0.0, v, 0.0]),
    )
}

pub fn at(w: &World, id: u64) -> StateVector {
    w.local_state_of(ObjectId(id), w.time_tdb_s())
        .expect("état")
}

pub fn submit(w: &mut World, k: &str, t: f64, payload: Value) -> EventId {
    w.submit(kind(k), t, payload).expect("saisie")
}

pub fn run(w: &mut World, t: f64, id: EventId) -> AdvanceReport {
    let out = w.advance_to(t).expect("avance");
    assert_eq!(
        w.event_status(id),
        Some(EventStatus::Applied),
        "{:?}",
        out.skipped
    );
    out
}

pub fn record_of(w: &World, id: EventId) -> Record {
    let e: &EventEnvelope = w.event_log().get(id).expect("événement");
    serde_json::from_value(e.payload["record"].clone()).expect("record")
}

pub fn warns(out: &AdvanceReport, id: EventId, key: &str) -> bool {
    let report = &out
        .reports
        .iter()
        .find(|(e, _)| *e == id)
        .expect("rapport")
        .1;
    report.warnings.iter().any(|w| w.0 == key)
}

pub fn category(w: &World, id: u64) -> String {
    w.objects()
        .get(ObjectId(id))
        .expect("objet")
        .category
        .0
        .clone()
}

/// `(a, e)` de l'orbite à deux corps.
pub fn elements(r: [f64; 3], v: [f64; 3], mu: f64) -> (f64, f64) {
    let (d, speed) = (norm(r), norm(v));
    let a = 1.0 / (2.0 / d - speed * speed / mu);
    let rv: f64 = (0..3).map(|k| r[k] * v[k]).sum();
    let e: [f64; 3] = std::array::from_fn(|k| ((speed * speed - mu / d) * r[k] - rv * v[k]) / mu);
    (a, norm(e))
}
