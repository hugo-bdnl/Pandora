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
    worst_over(b, &b.init.rho_m, t_tdb_s, d_m, &directions()).0
}

/// Pire `|a_B - a_membres+J2|` sur les directions `dirs` à la distance `d_m` du barycentre, m s^-2, pour les membres placés en
/// `rho` (planète effective d'abord, repère barycentrique), et l'indice de la direction qui le réalise.
fn worst_over(
    b: &SystemBuild,
    rho: &[[f64; 3]],
    t_tdb_s: f64,
    d_m: f64,
    dirs: &[[f64; 3]],
) -> (f64, usize) {
    let sys = &b.pb;
    let pole = sys.pole.direction_at(t_tdb_s);
    let mu_s = b.mu_system_m3_per_s2;
    let (mut worst, mut at) = (0.0_f64, 0);
    for (index, dir) in dirs.iter().enumerate() {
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
        if diff > worst {
            (worst, at) = (diff, index);
        }
    }
    (worst, at)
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
// ------------------------------------------------------------------------------------------------ protocole final (lot 1d)

/// Nombre de directions de la sphère dense (protocole de CA-109 : au moins 10 000).
const SPHERE_DIRECTIONS: usize = 10_000;
/// Configurations de phases par système (protocole : au moins 60).
const PHASE_CONFIGS: usize = 60;

/// `n` directions presque uniformes sur la sphère (spirale de Fibonacci).
fn fibonacci_sphere(n: usize) -> Vec<[f64; 3]> {
    let golden = std::f64::consts::PI * (3.0 - 5.0_f64.sqrt());
    (0..n)
        .map(|i| {
            let z = 1.0 - 2.0 * (i as f64 + 0.5) / n as f64;
            let r = (1.0 - z * z).sqrt();
            let phi = golden * i as f64;
            [r * phi.cos(), r * phi.sin(), z]
        })
        .collect()
}

/// splitmix64 : tirages reproductibles (aucune dépendance), pour les angles du balayage des phases.
struct SplitMix(u64);

impl SplitMix {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Angle uniforme dans `[0, 2 pi[`.
    fn angle(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1_u64 << 53) as f64 * std::f64::consts::TAU
    }
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// Les membres du système après avoir tourné chaque lune de `angles[k]` dans son plan orbital osculateur de T0 (autour de la
/// planète effective, axe `r x v` planétocentrique, formule de Rodrigues) ; le barycentre est recalculé avec les GM de la
/// construction et les positions rendues sont relatives à lui (planète effective d'abord).
fn rotated_members(b: &SystemBuild, angles: &[f64]) -> Vec<[f64; 3]> {
    let (rho, drho) = (&b.init.rho_m, &b.init.drho_m_per_s);
    let gm = &b.pb.member_gm_m3_per_s2;
    let mut relative: Vec<[f64; 3]> = vec![[0.0; 3]];
    for k in 1..rho.len() {
        let r: [f64; 3] = std::array::from_fn(|c| rho[k][c] - rho[0][c]);
        let v: [f64; 3] = std::array::from_fn(|c| drho[k][c] - drho[0][c]);
        let h = cross(r, v);
        let hn = norm(h);
        let axis = h.map(|x| x / hn);
        let (sin, cos) = angles[k - 1].sin_cos();
        let ar = cross(axis, r);
        let ax = axis[0] * r[0] + axis[1] * r[1] + axis[2] * r[2];
        relative.push(std::array::from_fn(|c| {
            r[c] * cos + ar[c] * sin + axis[c] * ax * (1.0 - cos)
        }));
    }
    let mu_s: f64 = gm.iter().sum();
    let centre: [f64; 3] =
        std::array::from_fn(|c| relative.iter().zip(gm).map(|(r, g)| g * r[c]).sum::<f64>() / mu_s);
    relative
        .iter()
        .map(|r| std::array::from_fn(|c| r[c] - centre[c]))
        .collect()
}

/// Pire marge `tolérance / écart` du système `b` sur `rho` à `factor R_PB` (avec `R_PB` mis à l'échelle de `r_pb_scale`) et
/// direction qui la réalise.
fn margin_on(
    b: &SystemBuild,
    rho: &[[f64; 3]],
    t_tdb_s: f64,
    factor: f64,
    r_pb_scale: f64,
    dirs: &[[f64; 3]],
) -> (f64, usize) {
    let r_pb = r_pb_scale * b.pb.r_pb_m;
    let d = factor * r_pb;
    let (worst, at) = worst_over(b, rho, t_tdb_s, d, dirs);
    (tolerance(r_pb, d) / worst, at)
}

/// Protocole final de CA-109 (tolerances.md, TOL-72, points 1 à 5) : sphère dense et balayage des phases, à `R_PB` et
/// `2 R_PB`. Rend `(nombre de points hors critère, marge minimale, description du point de marge minimale)`.
fn dense_protocol(r_pb_scale: f64, sweep: bool) -> (usize, f64, String) {
    let horizons = data::load_horizons().expect("Horizons lisible");
    let sphere = fibonacci_sphere(SPHERE_DIRECTIONS);
    let (mut failures, mut min_margin, mut point) = (0, f64::INFINITY, String::new());
    let mut record = |margin: f64, what: String| {
        failures += usize::from(margin < 1.0);
        if margin < min_margin {
            (min_margin, point) = (margin, what);
        }
    };
    // (2a) sphère dense, lunes à leur place de Horizons, aux trois époques.
    for k in 0..horizons.epochs_jd_tdb.len() {
        let t = T0_TDB_S + (horizons.epochs_jd_tdb[k] - T0_JD_TDB) * 86_400.0;
        for b in &build_all(&at_epoch(&horizons, k)).expect("systèmes construits") {
            for factor in DISTANCE_FACTORS {
                let (m, at) = margin_on(b, &b.init.rho_m, t, factor, r_pb_scale, &sphere);
                record(
                    m,
                    format!(
                        "{} JD {} {factor} R_PB direction {at}",
                        b.source.name, horizons.epochs_jd_tdb[k]
                    ),
                );
            }
        }
    }
    if !sweep {
        return (failures, min_margin, point);
    }
    // (2b) balayage des phases à T0 : lunes tournées d'un angle tiré dans leur plan orbital, barycentre recalculé.
    let t0 = T0_TDB_S + (horizons.epochs_jd_tdb[0] - T0_JD_TDB) * 86_400.0;
    let builds = build_all(&at_epoch(&horizons, 0)).expect("systèmes construits");
    for (s, b) in builds.iter().enumerate() {
        let mut rng = SplitMix(0x5EED_0000 + s as u64);
        for config in 0..PHASE_CONFIGS {
            let angles: Vec<f64> = (1..b.init.rho_m.len()).map(|_| rng.angle()).collect();
            let rho = rotated_members(b, &angles);
            for factor in DISTANCE_FACTORS {
                let (m, at) = margin_on(b, &rho, t0, factor, r_pb_scale, &sphere);
                record(
                    m,
                    format!(
                        "{} phases {config} {factor} R_PB direction {at}",
                        b.source.name
                    ),
                );
            }
        }
    }
    (failures, min_margin, point)
}

/// CA-109 (lot 1d) : sphère dense de 10 000 directions et 60 configurations de phases par système, critère de `TOL-72`
/// inchangé sur chaque point ; la marge minimale et son point sont imprimés.
#[test]
fn dense_sphere_and_phase_sweep_are_within_tol_72() {
    let (failures, margin, point) = dense_protocol(1.0, true);
    println!(
        "TOL-72, sphère de {SPHERE_DIRECTIONS} directions et {PHASE_CONFIGS} phases par système : marge minimale {margin:.4} ({point}), {failures} point(s) hors critère"
    );
    assert_eq!(
        failures, 0,
        "TOL-72 dépassée, marge minimale {margin} ({point})"
    );
}

/// Contre-test du protocole dense : avec `R_PB` divisé par 2, le même critère est violé (le protocole n'est pas vacant).
#[test]
fn the_dense_protocol_fails_with_half_r_pb() {
    let (failures, margin, point) = dense_protocol(0.5, false);
    println!(
        "contre-test R_PB / 2 : {failures} point(s) hors critère, marge minimale {margin:.4} ({point})"
    );
    assert!(failures > 0);
}

/// La rotation de phase conserve les distances planétocentriques des lunes (contrôle du balayage) et recentre le barycentre.
#[test]
fn the_phase_rotation_keeps_the_planetocentric_distances_and_recentres_the_barycentre() {
    let horizons = data::load_horizons().expect("Horizons lisible");
    let builds = build_all(&at_epoch(&horizons, 0)).expect("systèmes construits");
    let mut rng = SplitMix(7);
    for b in &builds {
        let angles: Vec<f64> = (1..b.init.rho_m.len()).map(|_| rng.angle()).collect();
        let rho = rotated_members(b, &angles);
        let gm = &b.pb.member_gm_m3_per_s2;
        let mu_s: f64 = gm.iter().sum();
        let extent = (1..rho.len())
            .map(|k| norm(std::array::from_fn(|c| rho[k][c] - rho[0][c])))
            .fold(0.0_f64, f64::max);
        for c in 0..3 {
            let moment: f64 = rho.iter().zip(gm).map(|(r, g)| g * r[c]).sum();
            assert!(
                moment.abs() <= 1e-9 * extent * mu_s,
                "{} : barycentre non centré",
                b.source.name
            );
        }
        for k in 1..rho.len() {
            let before = norm(std::array::from_fn(|c| {
                b.init.rho_m[k][c] - b.init.rho_m[0][c]
            }));
            let after = norm(std::array::from_fn(|c| rho[k][c] - rho[0][c]));
            assert!(
                (before - after).abs() <= 1e-9 * before,
                "{} lune {k}",
                b.source.name
            );
        }
    }
}
