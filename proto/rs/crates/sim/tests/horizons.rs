//! Précision contre Horizons à T0 + 1 an (colonne « + 1 an » de TOL-01 à TOL-06, tolerances.md), Newton + 1PN,
//! IAS15 ε = 1e-9. T0 = 2026-01-01 00:00 TDB ; l'état à T1 = T0 + 365,25 j est la sortie dense du pas naturel
//! qui contient T1. Fixtures : `proto/shared/data/fixtures/horizons/` (jamais produites par le simulateur).
//! Les corps sont appariés par indice (même ordre que la scène ; les identifiants diffèrent : `mars-system`...).

mod common;

use common::*;

const KM_TO_M: f64 = 1000.0;

/// (identifiant TOL, seuil + 1 an en km) par indice de corps de la scène r1.
const TOL_PLUS_1Y_KM: [(&str, f64); 14] = [
    ("TOL-06 Soleil", 1.0),
    ("TOL-01 Mercure", 1.0),
    ("TOL-01 Vénus", 1.0),
    ("TOL-01 Terre", 1.0),
    ("TOL-04 Lune", 60.0),
    ("TOL-01 Mars (B)", 1.0),
    ("TOL-02 Jupiter (B)", 1.0),
    ("TOL-02 Saturne (B)", 1.0),
    ("TOL-02 Uranus (B)", 1.0),
    ("TOL-03 Neptune (B)", 1.0),
    ("TOL-03 Pluton (B)", 1.0),
    ("TOL-05 Cérès", 3.0),
    ("TOL-05 Pallas", 3.0),
    ("TOL-05 Vesta", 3.0),
];

/// (position m, vitesse m/s) par corps.
type BodyVectors = Vec<([f64; 3], [f64; 3])>;

fn fixture_state(rel: &str) -> (f64, BodyVectors) {
    let f = json(rel);
    let t = f["header"]["tdbSecondsSinceJ2000"].as_f64().expect("t");
    let vec3 = |v: &serde_json::Value| {
        let a = v.as_array().expect("tableau");
        [
            a[0].as_f64().expect("f64"),
            a[1].as_f64().expect("f64"),
            a[2].as_f64().expect("f64"),
        ]
    };
    let bodies = f["bodies"]
        .as_array()
        .expect("corps")
        .iter()
        .map(|b| {
            let p = vec3(&b["positionKm"]).map(|x| x * KM_TO_M);
            let v = vec3(&b["velocityKmPerS"]).map(|x| x * KM_TO_M);
            (p, v)
        })
        .collect();
    (t, bodies)
}

#[test]
fn sun_gm_constant_equals_the_de440_conversion_stored_in_the_scenes() {
    let scene = r1_scene();
    assert_eq!(
        scene.bodies[0].gm_m3_per_s2.to_bits(),
        pandora_sim::constants::GM_SUN_M3_PER_S2.to_bits()
    );
}

#[test]
fn scene_starts_from_the_horizons_t0_states() {
    let scene = r1_scene();
    let (t0, bodies) = fixture_state("data/fixtures/horizons/t0-2026-01-01.json");
    assert_eq!(t0, scene.epoch_tdb_s);
    assert_eq!(bodies.len(), scene.bodies.len());
    for (b, (p, v)) in scene.bodies.iter().zip(&bodies) {
        for c in 0..3 {
            assert!(
                (b.position_m[c] - p[c]).abs() <= 1e-9 * p[c].abs() + 1e-3,
                "{} position",
                b.id
            );
            assert!(
                (b.velocity_m_per_s[c] - v[c]).abs() <= 1e-9 * v[c].abs() + 1e-9,
                "{} vitesse",
                b.id
            );
        }
    }
}

#[test]
fn positions_at_t0_plus_one_julian_year_are_within_tol_01_to_06() {
    let scene = r1_scene();
    let (t1, reference) = fixture_state("data/fixtures/horizons/t0-plus-365.25d.json");
    assert_eq!(t1, year(&scene, 1.0), "T1 = T0 + 365,25 j");
    let n = scene.bodies.len();
    let mut it = started(&scene.initial_state(), true);
    let (pos, _) = dense_at(&mut it, t1, n);
    println!(
        "{:<22}{:>16}{:>16}  résultat",
        "corps", "écart (km)", "seuil (km)"
    );
    let mut failures = Vec::new();
    for (i, (tol_id, tol_km)) in TOL_PLUS_1Y_KM.iter().enumerate() {
        let err_km = dist(pos[i], reference[i].0) / KM_TO_M;
        let ok = err_km <= *tol_km;
        println!(
            "{:<22}{:>16.4}{:>16}  {} ({tol_id}, + 1 an)",
            scene.bodies[i].id,
            err_km,
            tol_km,
            if ok { "PASS" } else { "FAIL" }
        );
        if !ok {
            failures.push(format!("{tol_id} : {err_km} km > {tol_km} km"));
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
}
