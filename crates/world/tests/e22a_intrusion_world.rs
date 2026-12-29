//! `Intrusion` dans un système non lié à l'étoile (lunes-et-aplatissement.md § 6.0, tableau des tests).
//!
//! | Test | Montage |
//! |---|---|
//! | `h1_...` | Soleil de 15 M☉ à T0 + 1 j, supernova 1 h après (graine 1), 120 ans, lunes non suivies : aucune intrusion |
//! | `h8_...` | Jupiter libre (Soleil à 150 au), corps de GM 3,794 × 10¹⁶ posé à 6 au : dissolution à `R_E` = 0,391 au |
//! | `h10_...` | Soleil retiré à T0 + 1 j, 120 ans : aucune intrusion |
//!
//! H1 et H10 emploient l'avance longue à lunes non suivies (systèmes figés, surveillés par le même `first_break`) pour rester
//! sous 60 s.

mod p8b_common;

use p8b_common::*;
use pandora_events::EventOrigin;
use pandora_model::{ObjectId, StateVector};
use pandora_sim::constants::{
    AU_M, DAY_S, GM_SUN_NOMINAL_M3_PER_S2 as GM_SUN, GRAVITATIONAL_CONSTANT_M3_PER_KG_S2 as G,
    JULIAN_YEAR_S,
};
use pandora_world::{EventStatus, LONG_ADVANCE_KIND, World};
use serde_json::{Value, json};

const SUN: u64 = 0;
const BLOCK_S: f64 = 32.0 * DAY_S;
const SPAN_S: f64 = 120.0 * JULIAN_YEAR_S;
const PLACEHOLDER: u64 = 1 << 32;

fn apply(w: &mut World, k: &str, t: f64, payload: Value) {
    let id = w.submit(kind(k), t, payload).expect("saisie");
    w.advance_to(t).expect("avance");
    assert_eq!(w.event_status(id), Some(EventStatus::Applied), "{k}");
}

/// `(instant, motif)` des dissolutions consignées par la simulation.
fn dissolutions(w: &World) -> Vec<(f64, String)> {
    w.event_log()
        .iter()
        .filter(|e| e.kind.0 == "dissolve-subsystem" && e.origin == EventOrigin::Simulation)
        .filter(|e| e.payload.get("notice").is_none())
        .map(|e| {
            let motif = e.payload["motif"].as_str().expect("motif");
            (e.epoch_tdb_s, motif.to_owned())
        })
        .collect()
}

fn advance_without_moons(w: &mut World, span_s: f64) {
    let target = w.time_tdb_s() + span_s;
    let id = w
        .submit(
            kind(LONG_ADVANCE_KIND),
            w.time_tdb_s(),
            json!({ "until_tdb_s": target, "follow_moons": false }),
        )
        .expect("saisie");
    while w.time_tdb_s() < target {
        w.advance_to(target.min(w.time_tdb_s() + BLOCK_S))
            .expect("avance");
    }
    assert_eq!(w.event_status(id), Some(EventStatus::Applied));
}

fn assert_no_intrusion(w: &World) {
    let intrusions: Vec<_> = dissolutions(w)
        .into_iter()
        .filter(|(_, motif)| motif == "intrusion")
        .map(|(t, _)| (t - t0()) / JULIAN_YEAR_S)
        .collect();
    assert!(
        intrusions.is_empty(),
        "intrusions (années) : {intrusions:?}"
    );
}

#[test]
fn h1_the_moons_of_a_system_freed_by_a_kicked_supernova_see_no_intrusion() {
    let mut w = Env::load().world(4);
    let te = t0() + DAY_S;
    let heavier = json!({ "object": SUN,
        "properties": [ { "key": "gm", "value_si": 15.0 * GM_SUN, "unit": "M3PerS2" } ] });
    apply(&mut w, "modify-body", te, heavier);
    apply(
        &mut w,
        "supernova",
        te + 3600.0,
        json!({ "object": SUN, "seed": 1 }),
    );
    advance_without_moons(&mut w, SPAN_S);
    assert_no_intrusion(&w);
}

#[test]
fn h10_without_a_star_no_system_sees_an_intrusion() {
    let mut w = Env::load().world(4);
    apply(
        &mut w,
        "remove-body",
        t0() + DAY_S,
        json!({ "object": SUN }),
    );
    advance_without_moons(&mut w, SPAN_S);
    assert_no_intrusion(&w);
}

fn state(w: &World, id: ObjectId) -> StateVector {
    w.local_state_of(id, w.time_tdb_s()).expect("état")
}

fn by_horizons(w: &World, id: &str) -> ObjectId {
    w.objects()
        .iter()
        .find(|o| o.horizons_id.as_deref() == Some(id))
        .expect("corps")
        .id
}

fn shifted(s: StateVector, dp: [f64; 3], dv: [f64; 3]) -> Value {
    let p: [f64; 3] = std::array::from_fn(|k| s.position_m[k] + dp[k]);
    let v: [f64; 3] = std::array::from_fn(|k| s.velocity_m_per_s[k] + dv[k]);
    json!({ "position_m": p, "velocity_m_per_s": v })
}

/// Barycentre du système de Jupiter (planète et quatre Galiléennes, pondéré par les GM).
fn jupiter_barycentre(w: &World) -> [f64; 3] {
    let mut sum = [0.0; 3];
    let mut total = 0.0;
    for h in ["599", "501", "502", "503", "504"] {
        let id = by_horizons(w, h);
        let object = w.objects().get(id).expect("objet");
        let gm = object.properties[&pandora_model::PropertyKey::new("gm")].value_si;
        let p = state(w, id).position_m;
        sum = std::array::from_fn(|k| sum[k] + gm * p[k]);
        total += gm;
    }
    sum.map(|x| x / total)
}

fn squared_distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|k| (a[k] - b[k]) * (a[k] - b[k])).sum()
}

/// `R_E = (3 Q / a_lim)^(1/4)` du système de Jupiter à l'instant du monde (§ 6.0, intrus plus léger que le système).
fn quadrupole_radius_m(w: &World) -> f64 {
    let planet = state(w, by_horizons(w, "599")).position_m;
    let q: f64 = ["501", "502", "503", "504"]
        .iter()
        .map(|h| {
            let id = by_horizons(w, h);
            let object = w.objects().get(id).expect("lune");
            let gm = object.properties[&pandora_model::PropertyKey::new("gm")].value_si;
            let p = state(w, id).position_m;
            gm * squared_distance(p, planet)
        })
        .sum();
    (3.0 * q / 1.0e-11).sqrt().sqrt()
}

#[test]
fn h8_a_free_jupiter_dissolves_when_the_intruder_reaches_the_quadrupole_radius() {
    let mut w = Env::load().world(4);
    let te = t0() + DAY_S;
    w.advance_to(te).expect("avance");
    let jupiter = by_horizons(&w, "599");
    // Le Soleil à 150 au de Jupiter, à 10 km/s d'elle (libération : 3,4 km/s).
    let far = shifted(
        state(&w, jupiter),
        [0.0, -150.0 * AU_M, 0.0],
        [0.0, 0.0, 1.0e4],
    );
    apply(
        &mut w,
        "modify-body",
        te,
        json!({ "object": SUN, "state": far }),
    );
    let posed = shifted(
        state(&w, jupiter),
        [6.0 * AU_M, 0.1 * AU_M, 0.0],
        [-2.0e4, 0.0, 0.0],
    );
    let body = json!({ "object": PLACEHOLDER, "region": 0, "name": "Intrus", "body": "planet",
        "mass_kg": 3.794e16 / G, "ice_fraction": 0.0, "gas_fraction": 1.0,
        "trajectory": { "frame": "barycentric", "state": posed } });
    apply(&mut w, "create-body", te, body);
    assert_eq!(dissolutions(&w), Vec::new(), "rien à 6 au");

    w.advance_to(te + 520.0 * DAY_S).expect("avance");
    let found = dissolutions(&w);
    let intruder = w
        .objects()
        .iter()
        .find(|o| o.name == "Intrus")
        .expect("intrus")
        .id;
    let (t_d, motif) = found.first().expect("une dissolution").clone();
    assert_eq!(motif, "intrusion", "{found:?}");
    w.rewind_to(t_d).expect("retour");
    let (b, x) = (jupiter_barycentre(&w), state(&w, intruder).position_m);
    let d = squared_distance(x, b).sqrt();
    let days = (t_d - te) / DAY_S;
    let radius = quadrupole_radius_m(&w);
    println!("H8 : dissolution à {days:.1} j, d = {d:.6e} m, R_E = {radius:.6e} m");
    // Le seuil suit les lunes : le tableau du § 6.0 donne 5,856e10 m au 2026-01-01, à moins de 0,5 % près ensuite. La
    // rupture est constatée à la fin du premier pas sous le seuil (un pas à 20 km/s : moins de 1e8 m).
    assert!((radius / 5.856e10 - 1.0).abs() < 5.0e-3, "R_E = {radius:e}");
    assert!(
        d < radius && d > radius - 1.0e8,
        "d = {d:e}, R_E = {radius:e}"
    );
    assert!((470.0..500.0).contains(&days), "{days}");
}
