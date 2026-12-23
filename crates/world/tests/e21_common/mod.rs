//! Outils communs des tests du lot 1b-2 d'E2.1 : charges utiles de `create-body`, saisie et application au monde du
//! produit (26 corps), contexte d'évaluation tiré d'une vue publiée.
#![allow(dead_code)]

use std::sync::Arc;

use pandora_content::creator::{Evaluation, NewBody, evaluate_new_body};
use pandora_data::FIRST_RUNTIME_OBJECT_ID;
use pandora_events::{EventContext, EventError, Registries};
use pandora_model::{EventId, Object, ObjectId, PropertyKey, Provenance, StateVector};
use pandora_sim::constants::{
    AU_M, DAY_S, EARTH_MASS_KG, GM_SUN_NOMINAL_M3_PER_S2, GRAVITATIONAL_CONSTANT_M3_PER_KG_S2,
};
use pandora_world::{EventStatus, World};
use serde_json::{Value, json};

use crate::p8b_common::{kind, registries, t0};

pub const AU: f64 = AU_M;
pub const G: f64 = GRAVITATIONAL_CONSTANT_M3_PER_KG_S2;
pub const MSUN: f64 = GM_SUN_NOMINAL_M3_PER_S2;
pub const MEARTH_KG: f64 = EARTH_MASS_KG;
pub const DEG: f64 = std::f64::consts::PI / 180.0;
pub const PLACEHOLDER: u64 = 1 << 32;

/// Instant des événements des tests.
pub fn te() -> f64 {
    t0() + DAY_S
}

pub fn elements(a_m: f64, e: f64, i_deg: f64, m_deg: f64) -> Value {
    json!({ "semi_major_axis_m": a_m, "eccentricity": e, "inclination_rad": i_deg * DEG,
        "ascending_node_rad": 0.0, "arg_periapsis_rad": 0.0, "mean_anomaly_rad": m_deg * DEG })
}

pub fn orbital(center: ObjectId, plane: &str, elements: Value) -> Value {
    json!({ "frame": "orbital", "center": { "body": center.0 }, "plane": plane, "elements": elements })
}

pub fn around_pair(a: ObjectId, b: ObjectId, elements: Value) -> Value {
    json!({ "frame": "orbital", "center": { "pair": [a.0, b.0] }, "plane": "ecliptic_j2000",
        "elements": elements })
}

pub fn barycentric(position_m: [f64; 3], velocity_m_per_s: [f64; 3]) -> Value {
    json!({ "frame": "barycentric",
        "state": { "position_m": position_m, "velocity_m_per_s": velocity_m_per_s } })
}

pub fn relative(reference: ObjectId, position_m: [f64; 3], velocity_m_per_s: [f64; 3]) -> Value {
    json!({ "frame": "relative", "reference": reference.0,
        "state": { "position_m": position_m, "velocity_m_per_s": velocity_m_per_s } })
}

pub fn planet(name: &str, mass_kg: f64, ice: f64, gas: f64, trajectory: Value) -> Value {
    json!({ "object": PLACEHOLDER, "region": 0, "name": name, "body": "planet", "mass_kg": mass_kg,
        "ice_fraction": ice, "gas_fraction": gas, "trajectory": trajectory })
}

pub fn star(name: &str, solar: f64, trajectory: Value) -> Value {
    json!({ "object": PLACEHOLDER, "region": 0, "name": name, "body": "star", "mass_solar": solar,
        "trajectory": trajectory })
}

/// Ajoute des champs à une charge utile.
pub fn with(mut payload: Value, extra: Value) -> Value {
    let map = payload.as_object_mut().expect("objet");
    for (k, v) in extra.as_object().expect("objet") {
        map.insert(k.clone(), v.clone());
    }
    payload
}

/// Saisit à l'instant `t`, avance jusqu'à lui et exige que l'événement soit appliqué.
pub fn apply_at(w: &mut World, t: f64, kind_name: &str, payload: Value) -> EventId {
    let id = w
        .submit(kind(kind_name), t, payload.clone())
        .unwrap_or_else(|e| panic!("saisie {kind_name} {payload} : {e:?}"));
    w.advance_to(t).expect("avance");
    assert_eq!(
        w.event_status(id),
        Some(EventStatus::Applied),
        "{kind_name} {payload}"
    );
    id
}

pub fn id_of(w: &World, name: &str) -> ObjectId {
    w.objects()
        .iter()
        .find(|o| o.name == name)
        .unwrap_or_else(|| panic!("corps {name}"))
        .id
}

/// Crée un astre à `te()` et rend son identifiant.
pub fn create(w: &mut World, payload: Value) -> ObjectId {
    let name = payload["name"].as_str().expect("nom").to_owned();
    let t = te().max(w.time_tdb_s());
    apply_at(w, t, "create-body", payload);
    id_of(w, &name)
}

/// Modifie un astre à l'instant du monde.
pub fn modify(w: &mut World, id: ObjectId, fields: Value) -> EventId {
    let t = w.time_tdb_s();
    apply_at(w, t, "modify-body", with(json!({ "object": id.0 }), fields))
}

pub fn property(key: &str, value_si: f64, unit: &str) -> Value {
    json!({ "key": key, "value_si": value_si, "unit": unit })
}

pub fn object(w: &World, id: ObjectId) -> &Object {
    w.objects().get(id).expect("objet")
}

pub fn value(w: &World, id: ObjectId, key: &str) -> f64 {
    object(w, id).properties[&PropertyKey::new(key)].value_si
}

/// Provenance en vigueur : `rule` d'un `Modified`, sinon elle-même.
pub fn rule(w: &World, id: ObjectId, key: &str) -> Provenance {
    let mut p = object(w, id).properties[&PropertyKey::new(key)]
        .provenance
        .clone();
    while let Provenance::Modified { rule: Some(r), .. } = p {
        p = *r;
    }
    p
}

pub fn state(w: &World, id: ObjectId) -> StateVector {
    w.local_state_of(id, w.time_tdb_s()).expect("état")
}

pub fn bits(s: &StateVector) -> [u64; 6] {
    let v = s.position_m.iter().chain(&s.velocity_m_per_s);
    let mut out = [0; 6];
    for (o, x) in out.iter_mut().zip(v) {
        *o = x.to_bits();
    }
    out
}

/// Contexte d'évaluation du monde à son instant : celui que l'interface construit depuis la vue publiée.
pub fn with_ctx<R>(w: &World, f: impl FnOnce(&EventContext<'_>) -> R) -> R {
    let registries: Arc<Registries> = registries();
    let view = w.publication_view().expect("vue");
    let states = view.states_at(w.time_tdb_s());
    f(&EventContext {
        t_tdb_s: w.time_tdb_s(),
        event: EventId(0),
        objects: view.objects(),
        states: &states,
        categories: &registries.categories,
        first_runtime_object_id: FIRST_RUNTIME_OBJECT_ID,
        known_message_keys: &[],
    })
}

pub fn evaluate(w: &World, payload: &Value) -> Result<Evaluation, EventError> {
    let input: NewBody = serde_json::from_value(payload.clone()).expect("saisie");
    with_ctx(w, |ctx| evaluate_new_body(&input, ctx))
}

pub fn rel(measured: f64, reference: f64) -> f64 {
    (measured / reference - 1.0).abs()
}
