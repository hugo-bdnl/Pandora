//! Banc B0 (lot 0d), TOL-72 / CA-109 en accélération INSTANTANÉE : `|a_barycentre - a_membres+J2|` à `R_PB` et `2 R_PB`,
//! 26 directions du cube (faces, arêtes, coins), pour chacun des cinq systèmes du banc, à trois instants réels.
//!
//! `a_barycentre` : le barycentre seul, `-mu_S x / |x|^3`. `a_membres+J2` : la somme des membres (planète effective et
//! lunes, positions de Horizons) et le zonal J2, J4 de la planète seule (pôle IAU de l'instant), c'est-à-dire ce que
//! `force_with_members` somme à `w = 1`. Contrairement à `crates/lab/src/b0/farcheck.rs`, aucune moyenne sur une période :
//! l'accélération est celle d'un instant, avec les lunes à leur place de cet instant.
//!
//! Critère (tolerances.md, TOL-72) : `<= 1e-13 m s^-2` à `R_PB`, `<= 1e-13 (R_PB / d)^4` au-delà.
//!
//! Données (aucune valeur n'est de mémoire) : les constantes et la construction des systèmes sont celles du banc
//! (`crates/lab/src/b0/systems.rs` et `data.rs`, inclus tels quels par `#[path]` : ce binaire n'a pas de bibliothèque) ; les
//! états des membres sont les vecteurs Horizons `500@b` de `measurements/b0/data/horizons-500b.json` à trois époques
//! (T0, T0 + 365,25 j, T0 + 3653 j). Le test est dans `pandora-lab` et non dans `pandora-sim` : `systems.rs` appelle `powf`
//! et `powi`, interdits par D3 dans les crates déterministes (`clippy::disallowed_methods`), et `sim` n'a pas `serde_json`.
#![allow(dead_code)]
#![allow(clippy::disallowed_methods)] // hors chemin déterministe (clippy.toml), comme `fma_discriminating.rs`

use std::collections::BTreeMap;
use std::fmt::Write as _;

use pandora_sim::subsystem::terms::zonal_acceleration;

/// Tolérance d'accélération du barycentre seul à `R_PB`, m s^-2 (TOL-72, `a_lim`).
const A_LIM_M_PER_S2: f64 = 1.0e-13;
/// Distances testées, en `R_PB`.
const DISTANCE_FACTORS: [f64; 2] = [1.0, 2.0];

#[path = "../src/b0/data.rs"]
mod data;
#[path = "../src/b0/systems.rs"]
mod systems;

use data::{Horizons, T0_JD_TDB, T0_TDB_S, Target};
use systems::{SystemBuild, build_all};

fn norm(v: [f64; 3]) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

/// Les 26 directions du cube unité (vecteurs de {-1, 0, 1}^3 sans l'origine), normalisées.
fn directions() -> Vec<[f64; 3]> {
    let mut out = Vec::new();
    for i in -1..=1 {
        for j in -1..=1 {
            for k in -1..=1 {
                if (i, j, k) != (0, 0, 0) {
                    let v = [f64::from(i), f64::from(j), f64::from(k)];
                    let n = norm(v);
                    out.push([v[0] / n, v[1] / n, v[2] / n]);
                }
            }
        }
    }
    out
}

/// Horizons restreint à l'époque `k` : `build_all` lit `states[0]`, il construit donc les systèmes à cette époque.
fn at_epoch(h: &Horizons, k: usize) -> Horizons {
    let keep = |g: &BTreeMap<u32, BTreeMap<u32, Target>>| {
        g.iter()
            .map(|(b, m)| {
                let m = m
                    .iter()
                    .map(|(n, t)| {
                        let t = Target {
                            source: t.source.clone(),
                            states: vec![t.states[k]],
                        };
                        (*n, t)
                    })
                    .collect();
                (*b, m)
            })
            .collect()
    };
    Horizons {
        epochs_jd_tdb: vec![h.epochs_jd_tdb[k]],
        members: keep(&h.members),
        folded: keep(&h.folded),
    }
}

/// Pire `|a_B - a_membres+J2|` sur les 26 directions à la distance `d_m` du barycentre, m s^-2.
fn worst_difference(b: &SystemBuild, t_tdb_s: f64, d_m: f64) -> f64 {
    let sys = &b.pb;
    let rho = &b.init.rho_m;
    let pole = sys.pole.at(t_tdb_s);
    let mu_s = b.mu_system_m3_per_s2;
    let mut worst = 0.0_f64;
    for dir in directions() {
        let x: [f64; 3] = std::array::from_fn(|c| d_m * dir[c]);
        let mut a_members = zonal_acceleration(
            std::array::from_fn(|c| x[c] - rho[0][c]),
            pole,
            sys.mu_planet_alone_m3_per_s2,
            sys.r_ref_m,
            sys.j2,
            sys.j4,
        );
        for (m, r) in rho.iter().enumerate() {
            let dx: [f64; 3] = std::array::from_fn(|c| r[c] - x[c]);
            let n = norm(dx);
            let f = sys.member_gm_m3_per_s2[m] / (n * n * n);
            for c in 0..3 {
                a_members[c] += f * dx[c];
            }
        }
        let r3 = d_m * d_m * d_m;
        let diff = norm(std::array::from_fn(|c| -mu_s * x[c] / r3 - a_members[c]));
        worst = worst.max(diff);
    }
    worst
}

/// Tolérance à la distance `d` pour un `R_PB` donné, m s^-2.
fn tolerance(r_pb_m: f64, d_m: f64) -> f64 {
    let q = r_pb_m / d_m;
    A_LIM_M_PER_S2 * q * q * q * q
}

/// Table des pires écarts et nombre de dépassements, avec `r_pb_scale` appliqué à `R_PB` (1 en production).
fn measure(r_pb_scale: f64) -> (String, usize, f64) {
    let horizons = data::load_horizons().expect("Horizons lisible");
    let mut table = String::from(
        "| Système | Époque | `d` | Pire écart (m/s^2) | Tolérance (m/s^2) | Marge (tol / écart) |\n|---|---|---|---|---|---|\n",
    );
    let (mut failures, mut min_margin) = (0, f64::INFINITY);
    for k in 0..horizons.epochs_jd_tdb.len() {
        let t = T0_TDB_S + (horizons.epochs_jd_tdb[k] - T0_JD_TDB) * 86_400.0;
        let builds = build_all(&at_epoch(&horizons, k)).expect("systèmes construits");
        for b in &builds {
            let r_pb = r_pb_scale * b.pb.r_pb_m;
            for factor in DISTANCE_FACTORS {
                let d = factor * r_pb;
                let worst = worst_difference(b, t, d);
                let tol = tolerance(r_pb, d);
                failures += usize::from(worst > tol);
                min_margin = min_margin.min(tol / worst);
                let _ = writeln!(
                    table,
                    "| {} | JD {} | {factor} `R_PB` | {worst:.3e} | {tol:.3e} | {:.2} |",
                    b.source.name,
                    horizons.epochs_jd_tdb[k],
                    tol / worst
                );
            }
        }
    }
    (table, failures, min_margin)
}

/// TOL-72 / CA-109 : l'accélération instantanée des membres + J2 ne s'écarte pas du barycentre seul de plus de `a_lim`.
#[test]
fn instantaneous_barycentre_vs_members_acceleration_is_within_tol_72() {
    let (table, failures, min_margin) = measure(1.0);
    println!("{table}\nmarge minimale : {min_margin:.3}");
    assert_eq!(
        failures, 0,
        "TOL-72 dépassée (critère non relâché) :\n{table}"
    );
}

/// Le contrôle discrimine : avec un `R_PB` réduit de moitié, le même critère est violé (pas de test vacant).
#[test]
fn the_check_fails_with_a_wrong_r_pb() {
    let (_, failures, _) = measure(0.5);
    assert!(failures > 0, "le contrôle n'a rien détecté à 0,5 R_PB");
}
