//! Lot Q4, CA-21 (ENF-06) : banc de précision contre Horizons à T0 + 1, + 10 et + 100 années juliennes.
//!
//! Test long, ignoré par défaut. Commande exacte (depuis la racine du dépôt, une seule commande cargo à la fois) :
//!
//! ```text
//! cargo nextest run -p pandora-sim --locked --release --run-ignored ignored-only --no-capture q4_horizons_long
//! ```
//!
//! Protocole : `docs/physics/validation.md` (« Banc de précision contre Horizons »), seuils `TOL-01` à `TOL-06` de
//! `docs/physics/tolerances.md` (colonnes + 1 an, + 10 ans, + 100 ans). Modèle : Newton + 1PN du Soleil, 14 corps
//! de la scène r1 (GM de `r1-massive.json`), IAS15 ε = 1e-9. Les états de départ ET de référence sont ceux de
//! `data/ephemeris/AAAA.json` (Horizons, requête unique 1976 à 2076, jamais produits par le simulateur).
//!
//! Écarts au protocole, déclarés :
//! - la grille Horizons est quotidienne à 00:00 TDB ; T0 + 1 an (365,25 j) et + 10 ans (3652,5 j) tombent entre deux
//!   nœuds. Chaque horizon est donc mesuré aux deux nœuds qui l'encadrent (jour entier inférieur et supérieur, soit
//!   ± 0,25 j ou ± 0,5 j), le verdict retient le pire des deux ; + 100 ans = 36 525 j exactement ;
//! - la plage `data/ephemeris` s'arrête au 2076-12-31 : T0 = 1976-01-01 et 1976-07-01 portent 1, 10 et 100 ans ;
//!   T0 = 2026-01-01 porte 1 et 10 ans (le + 100 ans tomberait en 2126) ; T0 = 2076-01-01 ne porte que 365 j.
//!   Les cellules hors plage sont imprimées `HORS-PLAGE` et ne sont ni tenues ni non tenues ;
//! - T0 = 2026-01-01 + 50 ans (2076-01-01) est une ligne d'information, sans seuil.
//!
//! Sortie : une ligne `Q4H ...` par corps et par nœud (T0, jour, corps, écart km, seuil km, TOL, verdict).

mod common;

use std::collections::HashMap;

use common::*;
use pandora_sim::{BodyState, Integrator, State};

const DAY_S: f64 = 86_400.0;
const KM_TO_M: f64 = 1000.0;
const JULIAN_YEAR_DAYS: f64 = 365.25;
/// Dernière date de `data/ephemeris` : 2076-12-31 00:00 TDB (`validation.md`, plage de T0).
const LAST_EPHEMERIS_EPOCH_TDB_S: f64 = 2_429_870_400.0;
const FIRST_EPHEMERIS_EPOCH_TDB_S: f64 = -757_425_600.0;

/// (corps, identifiant TOL, seuils km à + 1, + 10, + 100 ans), dans l'ordre de la scène r1.
const TOLERANCES: [(&str, &str, [f64; 3]); 14] = [
    ("sun", "TOL-06", [1.0, 3.0, 100.0]),
    ("mercury", "TOL-01", [1.0, 10.0, 100.0]),
    ("venus", "TOL-01", [1.0, 10.0, 100.0]),
    ("earth", "TOL-01", [1.0, 10.0, 100.0]),
    ("moon", "TOL-04", [60.0, 600.0, 5000.0]),
    ("mars", "TOL-01", [1.0, 10.0, 100.0]),
    ("jupiter", "TOL-02", [1.0, 50.0, 500.0]),
    ("saturn", "TOL-02", [1.0, 50.0, 500.0]),
    ("uranus", "TOL-02", [1.0, 50.0, 500.0]),
    ("neptune", "TOL-03", [1.0, 50.0, 3000.0]),
    ("pluto", "TOL-03", [1.0, 50.0, 3000.0]),
    ("ceres", "TOL-05", [3.0, 60.0, 6000.0]),
    ("pallas", "TOL-05", [3.0, 60.0, 6000.0]),
    ("vesta", "TOL-05", [3.0, 60.0, 6000.0]),
];

/// Un fichier annuel : époque du premier nœud, puis par corps la suite des états (m, m/s).
type YearFile = (f64, Vec<Vec<[f64; 6]>>);

/// Cache des fichiers annuels de `data/ephemeris`.
struct Ephemeris {
    years: HashMap<i32, YearFile>,
}

impl Ephemeris {
    fn new() -> Self {
        Self {
            years: HashMap::new(),
        }
    }

    fn load_year(&mut self, year: i32) -> &YearFile {
        self.years.entry(year).or_insert_with(|| {
            let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../data/ephemeris")
                .join(format!("{year}.json"));
            let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path:?} : {e}"));
            let f = Json::parse(&text).expect("JSON d'éphéméride");
            let first = f.get("first_epoch_tdb_s").f64();
            let step = f.get("step_s").f64();
            assert_eq!(step, DAY_S, "pas quotidien");
            let count = f.get("count").u64() as usize;
            let bodies: Vec<Vec<[f64; 6]>> = f
                .get("bodies")
                .array()
                .iter()
                .map(|b| {
                    let states: Vec<[f64; 6]> = b
                        .get("states")
                        .array()
                        .iter()
                        .map(|s| {
                            let a = s.array();
                            assert_eq!(a.len(), 6);
                            [0, 1, 2, 3, 4, 5].map(|k| a[k].f64())
                        })
                        .collect();
                    assert_eq!(states.len(), count);
                    states
                })
                .collect();
            (first, bodies)
        })
    }

    /// État (m, m/s) de tous les corps au nœud `epoch_tdb_s` (multiple de jour à 00:00 TDB), `None` hors plage.
    fn nodes_at(&mut self, epoch_tdb_s: f64) -> Option<Vec<[f64; 6]>> {
        if !(FIRST_EPHEMERIS_EPOCH_TDB_S..=LAST_EPHEMERIS_EPOCH_TDB_S).contains(&epoch_tdb_s) {
            return None;
        }
        let guess = 1976
            + ((epoch_tdb_s - FIRST_EPHEMERIS_EPOCH_TDB_S) / (JULIAN_YEAR_DAYS * DAY_S)) as i32;
        for year in [guess - 1, guess, guess + 1] {
            if !(1976..=2076).contains(&year) {
                continue;
            }
            let (first, bodies) = self.load_year(year);
            let k = (epoch_tdb_s - first) / DAY_S;
            if k >= 0.0 && k.fract() == 0.0 && (k as usize) < bodies[0].len() {
                return Some(
                    bodies
                        .iter()
                        .map(|b| b[k as usize].map(|x| x * 1.0))
                        .collect(),
                );
            }
        }
        None
    }
}

/// Scène r1 (GM, rayons) dont position et vitesse sont remplacées par l'état Horizons au nœud `t0`.
fn scene_at(eph: &mut Ephemeris, t0: f64) -> State {
    let base = r1_scene();
    let nodes = eph.nodes_at(t0).expect("T0 dans la plage");
    let bodies = base
        .state
        .bodies
        .iter()
        .zip(&nodes)
        .map(|(b, n)| BodyState {
            position_m: [n[0], n[1], n[2]],
            velocity_m_per_s: [n[3], n[4], n[5]],
            gm_m3_per_s2: b.gm_m3_per_s2,
            radius_m: b.radius_m,
        })
        .collect();
    State {
        t_tdb_s: t0,
        bodies,
    }
}

/// (étiquette, T0 en TDB s depuis J2000) : 1976-01-01 = JD 2442778,5 ; 2026-01-01 ; 2076-01-01 (= T0 + 36 525 j).
fn t0_list() -> [(&'static str, f64); 4] {
    let t_1976 = FIRST_EPHEMERIS_EPOCH_TDB_S;
    [
        ("1976-01-01", t_1976),
        ("1976-07-01", t_1976 + 182.0 * DAY_S),
        ("2026-01-01", 820_497_600.0),
        ("2076-01-01", t_1976 + 36_525.0 * DAY_S),
    ]
}

struct Row {
    t0: &'static str,
    horizon: &'static str,
    day: u64,
    body: &'static str,
    tol_id: &'static str,
    err_km: f64,
    tol_km: Option<f64>,
}

#[test]
#[ignore = "banc long Q4 (CA-21) : voir la commande en tête de fichier"]
fn q4_horizons_long() {
    let mut eph = Ephemeris::new();
    let mut rows: Vec<Row> = Vec::new();
    let mut out_of_range: Vec<String> = Vec::new();
    // (étiquette d'horizon, jours entiers encadrants, index de colonne TOL ou None pour l'information)
    let horizons: [(&'static str, f64, Option<usize>); 4] = [
        ("1 an", 1.0, Some(0)),
        ("10 ans", 10.0, Some(1)),
        ("50 ans (info)", 50.0, None),
        ("100 ans", 100.0, Some(2)),
    ];
    for (label, t0) in t0_list() {
        let state0 = scene_at(&mut eph, t0);
        let n = state0.bodies.len();
        let mut it = started(&state0, true);
        for (hlabel, years, col) in horizons {
            let exact_days = years * JULIAN_YEAR_DAYS;
            let mut days = vec![exact_days.floor() as u64];
            if exact_days.fract() != 0.0 {
                days.push(exact_days.ceil() as u64);
            }
            for d in days {
                let t = t0 + d as f64 * DAY_S;
                let Some(reference) = eph.nodes_at(t) else {
                    out_of_range.push(format!("{label} + {hlabel} (jour {d})"));
                    println!(
                        "Q4H {label} | {hlabel} | jour {d} | HORS-PLAGE (au-delà du 2076-12-31)"
                    );
                    continue;
                };
                let (pos, _) = dense_at(&mut it, t, n);
                for (i, (body, tol_id, tols)) in TOLERANCES.iter().enumerate() {
                    let r = [reference[i][0], reference[i][1], reference[i][2]];
                    let err_km = dist(pos[i], r) / KM_TO_M;
                    let tol_km = col.map(|c| tols[c]);
                    println!(
                        "Q4H {label} | {hlabel} | jour {d} | {body} | {tol_id} | écart_km {err_km:.6} | seuil_km {}",
                        tol_km.map_or("-".to_string(), |t| t.to_string())
                    );
                    rows.push(Row {
                        t0: label,
                        horizon: hlabel,
                        day: d,
                        body,
                        tol_id,
                        err_km,
                        tol_km,
                    });
                }
            }
        }
    }
    // Résumé : pire corps par (T0, horizon), rapport écart / seuil.
    let mut failures = Vec::new();
    for r in &rows {
        if let Some(tol) = r.tol_km
            && r.err_km > tol
        {
            failures.push(format!(
                "{} + {} (jour {}) {} : {:.4} km > {} km ({})",
                r.t0, r.horizon, r.day, r.body, r.err_km, tol, r.tol_id
            ));
        }
    }
    println!(
        "Q4H RÉSUMÉ : {} mesures, {} cellules hors plage, {} dépassements",
        rows.len(),
        out_of_range.len(),
        failures.len()
    );
    for f in &failures {
        println!("Q4H NON TENU : {f}");
    }
    assert!(failures.is_empty(), "CA-21 non tenu : {failures:#?}");
}

/// Seuils de conservation (ENF-07), colonne « Seuil » de `docs/physics/tolerances.md`.
const TOL_10_ENERGY: f64 = 1e-12;
const TOL_11_ANGULAR_MOMENTUM: f64 = 1e-12;
const TOL_12_MOMENTUM: f64 = 1e-14;
const TOL_13_BARYCENTRE_M: f64 = 1.0;
const TOL_14_ENERGY_1PN: f64 = 1e-8;
const SAMPLE_INTERVAL_YEARS: f64 = 0.1;

/// Conservation sur 100 ans à des T0 différents de celui de `conservation.rs` (2026-01-01) : 1976-01-01 et
/// 2076-01-01, états de départ Horizons de `data/ephemeris`. Échantillon tous les 0,1 an (1000 points).
#[test]
#[ignore = "banc long Q4 (CA-22, autres T0) : voir la commande en tête de fichier"]
fn q4_conservation_other_t0() {
    use pandora_sim::constants::JULIAN_YEAR_S;
    let mut eph = Ephemeris::new();
    let mut failures = Vec::new();
    for (label, t0) in [t0_list()[0], t0_list()[3]] {
        for pn in [false, true] {
            let state0 = scene_at(&mut eph, t0);
            let mut it = started(&state0, pn);
            let i0 = invariants(&it.state());
            let l0 = norm(i0.angular_momentum);
            let (mut de, mut dl, mut dp, mut dr) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
            for k in 1..=1000 {
                it.advance_past(t0 + k as f64 * SAMPLE_INTERVAL_YEARS * JULIAN_YEAR_S)
                    .expect("avance");
                let s = it.state();
                let inv = invariants(&s);
                let t = s.t_tdb_s - t0;
                let expected =
                    [0, 1, 2].map(|c| i0.barycentre_m[c] + i0.momentum[c] / i0.total_mu * t);
                de = de.max(((inv.energy - i0.energy) / i0.energy).abs());
                dl = dl.max(diff_norm(inv.angular_momentum, i0.angular_momentum) / l0);
                dp = dp.max(diff_norm(inv.momentum, i0.momentum) / i0.momentum_scale);
                dr = dr.max(diff_norm(inv.barycentre_m, expected));
            }
            let model = if pn { "1PN" } else { "Newton" };
            println!(
                "Q4C {label} | {model} | 100 ans | |dE/E0| {de:.3e} | |dL|/|L0| {dl:.3e} | |dP|/sum|mu v| {dp:.3e} | barycentre_m {dr:.3e}"
            );
            if pn {
                if de > TOL_14_ENERGY_1PN {
                    failures.push(format!("{label} 1PN TOL-14 : {de:e}"));
                }
            } else {
                for (v, tol, id) in [
                    (de, TOL_10_ENERGY, "TOL-10"),
                    (dl, TOL_11_ANGULAR_MOMENTUM, "TOL-11"),
                    (dp, TOL_12_MOMENTUM, "TOL-12"),
                    (dr, TOL_13_BARYCENTRE_M, "TOL-13"),
                ] {
                    if v > tol {
                        failures.push(format!("{label} Newton {id} : {v:e} > {tol:e}"));
                    }
                }
            }
        }
    }
    assert!(failures.is_empty(), "CA-22 non tenu : {failures:#?}");
}

/// Côté Pandora de la comparaison à l'oracle REBOUND (CA-24, ENF-15, `TOL-20`). Ce test n'importe pas REBOUND
/// (GPL) : il imprime les états de départ (`init`) et les états à + 1 et + 100 années juliennes de trois
/// configurations de `validation.md`, section « Oracle REBOUND » :
/// (a) 14 corps Newton, (b) 14 corps Newton + 1PN, (c) Kepler e = 0,9 (configuration de `kepler.rs`, départ au
/// périastre). Un script local, hors du dépôt, lit ces lignes `Q4R`, rejoue les départs sous REBOUND et compare.
/// Commande : celle de l'en-tête avec le filtre `q4_rebound_pandora_side`.
#[test]
#[ignore = "banc long Q4 (CA-24, côté Pandora) : voir la commande en tête de fichier"]
fn q4_rebound_pandora_side() {
    use pandora_sim::constants::{AU_M, GM_SUN_M3_PER_S2, JULIAN_YEAR_S};
    fn dump(case: &str, label: &str, bodies: &[BodyState]) {
        for (i, b) in bodies.iter().enumerate() {
            println!(
                "Q4R {case} {label} {i} {:?} {:?} {:?} {:?} {:?} {:?} {:?}",
                b.gm_m3_per_s2,
                b.position_m[0],
                b.position_m[1],
                b.position_m[2],
                b.velocity_m_per_s[0],
                b.velocity_m_per_s[1],
                b.velocity_m_per_s[2]
            );
        }
    }
    let scene = r1_scene();
    let t0 = scene.epoch_tdb_s;
    let kepler = KeplerOrbit {
        mu: GM_SUN_M3_PER_S2 + 1.0,
        a: AU_M,
        e: 0.9,
        mean_anomaly_at_epoch: 0.0,
        rotation: rotation(0.7, 0.3, 0.4),
    };
    let (p, v) = kepler.state(0.0);
    let kepler_start = State {
        t_tdb_s: t0,
        bodies: vec![
            BodyState {
                gm_m3_per_s2: GM_SUN_M3_PER_S2,
                radius_m: 1.0,
                position_m: [0.0; 3],
                velocity_m_per_s: [0.0; 3],
            },
            BodyState {
                gm_m3_per_s2: 1.0,
                radius_m: 1.0,
                position_m: p,
                velocity_m_per_s: v,
            },
        ],
    };
    let cases: [(&str, &State, bool); 3] = [
        ("newton", &scene.state, false),
        ("1pn", &scene.state, true),
        ("kepler", &kepler_start, false),
    ];
    for (case, start, pn) in cases {
        dump(case, "init", &start.bodies);
        let n = start.bodies.len();
        let mut it = started(start, pn);
        for (label, years) in [("1y", 1.0), ("100y", 100.0)] {
            let t = t0 + years * JULIAN_YEAR_S;
            let (pos, vel) = dense_at(&mut it, t, n);
            let bodies: Vec<BodyState> = (0..n)
                .map(|i| BodyState {
                    gm_m3_per_s2: start.bodies[i].gm_m3_per_s2,
                    radius_m: 1.0,
                    position_m: pos[i],
                    velocity_m_per_s: vel[i],
                })
                .collect();
            dump(case, label, &bodies);
        }
    }
}
