//! CA-246 (spec 006, lot A5a ; EF-38 (1), `TOL-94`) : les trois visiteurs réels contre JPL Horizons.
//!
//! `tests/fixtures/visitors/horizons.json` (produit par `tools/data/cli.py visitors`, jamais par le simulateur) : états
//! Horizons au départ (environ un an avant le passage), puis au passage + 30 j, + 1 an et + 10 ans, et l'état
//! héliocentrique à l'instant de passage du § 3.1 de `docs/physics/evenements-astres.md` : le passage de référence est
//! le zéro de `r·v` de CET état (à deux corps sur quelques secondes), qui doit aussi redonner la valeur tabulée.

mod p8b_common;

use p8b_common::*;
use pandora_data::visitors::{Visitor, VisitorSet};
use pandora_model::{ObjectId, StateVector};
use pandora_sim::constants::{DAY_S, GM_SUN_M3_PER_S2};
use pandora_sim::testmass::{NonGravLaw, NonGravity};
use pandora_world::World;
use pandora_world::region::testmass_start::{propagate_test_masses, propagate_with_non_gravity};
use serde_json::Value;

/// `TOL-94` : (a) instant et distance du passage ; (b) position à + 1 an ; (c) à + 10 ans ; (d) contrôle négatif.
const TOL_94_TIME_S: f64 = 1.0;
const TOL_94_DISTANCE_M: f64 = 10.0e3;
const TOL_94_ONE_YEAR_M: f64 = 20.0e3;
const TOL_94_TEN_YEARS_M: f64 = 200.0e3;
const TOL_94_REVERSED_DT_M: f64 = 1.0e8;

struct Control {
    key: String,
    t_tdb_s: Vec<f64>,
    states: Vec<StateVector>,
    /// Instant (s TDB) et distance (m) du passage selon Horizons.
    passage: (f64, f64),
}

/// Zéro de `r·v` depuis un état héliocentrique pris à quelques secondes de lui.
fn passage_of(t_tdb_s: f64, s: &[f64]) -> (f64, f64) {
    let dot = |a: &[f64], b: &[f64]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let (r, v) = (&s[..3], &s[3..]);
    let distance = dot(r, r).sqrt();
    let dt = -dot(r, v) / (dot(v, v) - GM_SUN_M3_PER_S2 / distance);
    let at: Vec<f64> = (0..3).map(|k| r[k] + v[k] * dt).collect();
    let bend = 0.5 * dt * dt * GM_SUN_M3_PER_S2 / (distance * distance);
    (t_tdb_s + dt, dot(&at, &at).sqrt() - bend)
}

fn controls() -> Vec<Control> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/visitors/horizons.json"
    );
    let doc: Value =
        serde_json::from_str(&std::fs::read_to_string(path).expect("fixture")).unwrap();
    doc["visitors"]
        .as_array()
        .expect("visiteurs")
        .iter()
        .map(|v| Control {
            passage: passage_of(
                (v["passage_jd_tdb"].as_f64().unwrap() - 2_451_545.0) * DAY_S,
                &v["passage_heliocentric_state"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|c| c.as_f64().unwrap())
                    .collect::<Vec<_>>(),
            ),
            key: v["key"].as_str().unwrap().to_owned(),
            t_tdb_s: v["jd_tdb"]
                .as_array()
                .unwrap()
                .iter()
                .map(|j| (j.as_f64().unwrap() - 2_451_545.0) * DAY_S)
                .collect(),
            states: v["states"]
                .as_array()
                .unwrap()
                .iter()
                .map(|s| {
                    let x: Vec<f64> = s
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|c| c.as_f64().unwrap())
                        .collect();
                    StateVector {
                        position_m: [x[0], x[1], x[2]],
                        velocity_m_per_s: [x[3], x[4], x[5]],
                    }
                })
                .collect(),
        })
        .collect()
}

fn env() -> (Env, std::sync::Arc<VisitorSet>) {
    let mut env = Env::load();
    env.ds = env.ds.with_visitors(&env.root).expect("visiteurs");
    let set = env.ds.visitors.clone().expect("visiteurs");
    (env, set)
}

fn law(v: &Visitor) -> NonGravLaw {
    let s = &v.solution;
    NonGravLaw {
        a1_au_per_d2: s.a1_au_per_d2,
        a2_au_per_d2: s.a2_au_per_d2,
        a3_au_per_d2: s.a3_au_per_d2,
        dt_d: s.dt_d,
        aln: s.aln,
        nm: s.nm,
        nn: s.nn,
        nk: s.nk,
        r0_au: s.r0_au,
    }
}

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

/// Écarts à Horizons à + 30 j, + 1 an et + 10 ans d'une propagation depuis l'état Horizons de départ.
fn errors_m(env: &Env, control: &Control, force: Option<NonGravity>) -> [f64; 3] {
    let start = [control.states[0]];
    std::array::from_fn(|k| {
        let to = control.t_tdb_s[k + 1];
        let got = match force {
            Some(f) => propagate_with_non_gravity(
                &env.root,
                &env.ds,
                control.t_tdb_s[0],
                &start,
                &[f],
                to,
                1,
                &mut Vec::new(),
            ),
            None => propagate_test_masses(&env.root, &env.ds, control.t_tdb_s[0], &start, to, 1),
        }
        .expect("propagation");
        distance(got[0].position_m, control.states[k + 1].position_m)
    })
}

/// (b), (c) et (d) pour un visiteur.
fn errors_stay_within_tolerance(key: &str) {
    let (env, set) = env();
    let control = controls()
        .into_iter()
        .find(|c| c.key == key)
        .expect("contrôle");
    let v = set
        .visitors
        .iter()
        .find(|v| v.key == key)
        .expect("visiteur");
    let force = NonGravity {
        law: law(v),
        scale: 1.0,
    };
    let got = errors_m(&env, &control, Some(force));
    let none = errors_m(&env, &control, None);
    println!(
        "TOL-94 {key} : + 30 j {:.3} km, + 1 an {:.3} km, + 10 ans {:.3} km ; sans la force : {:.4e} km à + 10 ans",
        got[0] / 1e3,
        got[1] / 1e3,
        got[2] / 1e3,
        none[2] / 1e3
    );
    assert!(got[1] <= TOL_94_ONE_YEAR_M, "+ 1 an : {}", got[1]);
    assert!(got[2] <= TOL_94_TEN_YEARS_M, "+ 10 ans : {}", got[2]);
    assert!(none[2] > TOL_94_REVERSED_DT_M, "sans force : {}", none[2]);
    if v.solution.dt_d != 0.0 {
        let mut reversed = force;
        reversed.law.dt_d = -reversed.law.dt_d;
        let wrong = errors_m(&env, &control, Some(reversed));
        println!(
            "TOL-94 (d) {key} : signe de DT inversé, {:.4e} km à + 10 ans",
            wrong[2] / 1e3
        );
        assert!(wrong[2] > TOL_94_REVERSED_DT_M, "{}", wrong[2]);
    }
}

#[test]
fn ca246_oumuamua_positions_match_horizons() {
    errors_stay_within_tolerance("1I");
}

#[test]
fn ca246_borisov_positions_match_horizons() {
    errors_stay_within_tolerance("2I");
}

#[test]
fn ca246_atlas_positions_match_horizons() {
    errors_stay_within_tolerance("3I");
}

fn relative(w: &World, id: ObjectId, sun: ObjectId, t: f64) -> ([f64; 3], [f64; 3]) {
    let (b, s) = (
        w.local_state_of(id, t).expect("visiteur"),
        w.local_state_of(sun, t).expect("Soleil"),
    );
    (
        std::array::from_fn(|k| b.position_m[k] - s.position_m[k]),
        std::array::from_fn(|k| b.velocity_m_per_s[k] - s.velocity_m_per_s[k]),
    )
}

fn advance(w: &mut World, to: f64) {
    while w.time_tdb_s() < to {
        w.advance_to(to.min(w.time_tdb_s() + 32.0 * DAY_S))
            .expect("avance");
    }
}

/// Passage au plus près du Soleil : le zéro de `r·v` sur la sortie dense, et la distance à cet instant.
fn passage(w: &mut World, id: ObjectId, sun: ObjectId, expected_tdb_s: f64) -> (f64, f64) {
    advance(w, expected_tdb_s + DAY_S);
    let radial = |w: &World, t: f64| {
        let (r, v) = relative(w, id, sun, t);
        r[0] * v[0] + r[1] * v[1] + r[2] * v[2]
    };
    let (mut lo, mut hi) = (expected_tdb_s - 3_600.0, expected_tdb_s + 3_600.0);
    assert!(
        radial(w, lo) < 0.0 && radial(w, hi) > 0.0,
        "passage hors de l'heure attendue"
    );
    for _ in 0..40 {
        let mid = 0.5 * (lo + hi);
        if radial(w, mid) < 0.0 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let (r, _) = relative(w, id, sun, lo);
    (lo, distance(r, [0.0; 3]))
}

/// Le chemin du produit : monde construit au départ avec les visiteurs, puis avancé.
fn product_world_matches(key: &str) {
    let (env, set) = env();
    let control = controls()
        .into_iter()
        .find(|c| c.key == key)
        .expect("contrôle");
    let v = set
        .visitors
        .iter()
        .find(|v| v.key == key)
        .expect("visiteur");
    let mut w = env.world_at(control.t_tdb_s[0], 4);
    let sun = w
        .objects()
        .iter()
        .find(|o| o.horizons_id.as_deref() == Some("10"))
        .unwrap()
        .id;
    let error = |w: &World, k: usize| {
        let t = control.t_tdb_s[k];
        distance(
            w.local_state_of(v.id, t).unwrap().position_m,
            control.states[k].position_m,
        )
    };

    let (t, q) = passage(&mut w, v.id, sun, v.passage_tdb_s);
    println!(
        "TOL-94 (a) {key} : passage à {:+.3} s de Horizons, distance {:+.3} km ; à {:+.3} s et {:+.3} km du tableau du § 3.1",
        t - control.passage.0,
        (q - control.passage.1) / 1e3,
        t - v.passage_tdb_s,
        (q - v.passage_distance_m) / 1e3
    );
    for (instant, distance_m) in [control.passage, (v.passage_tdb_s, v.passage_distance_m)] {
        assert!((t - instant).abs() <= TOL_94_TIME_S);
        assert!((q - distance_m).abs() <= TOL_94_DISTANCE_M);
    }

    let mut got = [0.0; 3];
    for (k, slot) in got.iter_mut().enumerate() {
        advance(&mut w, control.t_tdb_s[k + 1]);
        *slot = error(&w, k + 1);
    }
    println!(
        "TOL-94 {key}, monde du produit : + 30 j {:.3} km, + 1 an {:.3} km, + 10 ans {:.3} km",
        got[0] / 1e3,
        got[1] / 1e3,
        got[2] / 1e3
    );
    assert!(got[1] <= TOL_94_ONE_YEAR_M);
    assert!(got[2] <= TOL_94_TEN_YEARS_M);
}

#[test]
fn ca246_the_product_world_passes_oumuamua_like_horizons() {
    product_world_matches("1I");
}

#[test]
fn ca246_the_product_world_passes_borisov_like_horizons() {
    product_world_matches("2I");
}

#[test]
fn ca246_the_product_world_passes_atlas_like_horizons() {
    product_world_matches("3I");
}
