//! CA-120 (volet ellipsoïde), `TOL-70` (b) : la fonction d'ombre du shader pour un occultant ELLIPSOÏDAL (Saturne, pck00011),
//! évaluée par un noyau de calcul sur l'adaptateur réel, contre le modèle CPU (`ellipsoid_fraction`, f64) évalué sur les
//! données EXACTES du GPU (f32 du `ShadowSet`). Le modèle CPU l'est lui-même à la quadrature de rayons (`ellipsoid_tests.rs`).

#![allow(clippy::disallowed_methods)]

use glam::DVec3;

use super::ellipsoid::tests::{
    EARTH_A, EARTH_C, SATURN_A, SATURN_C, earth_scene, ring_point_with_fraction, scene,
    try_ring_point_with_fraction,
};
use super::gpu_tests::{context, run_kernel};
use super::{MAX_OCCLUDERS, ShadowSet, cpu_sun_fraction};

/// `TOL-70 (b)` : écart absolu maximal GPU / CPU.
const TOL_70_B: f64 = 1.0e-4;

fn vec4(v: DVec3, w: f64) -> [f32; 4] {
    [v.x as f32, v.y as f32, v.z as f32, w as f32]
}

/// Ensemble de Saturne seul, au centre du repère du récepteur, Soleil à l'élévation `b_deg` au-dessus du plan des anneaux.
fn saturn_set(b_deg: f64) -> (ShadowSet, DVec3) {
    let (sun, _, s_hat) = scene(b_deg);
    let mut set = ShadowSet::EMPTY;
    set.sun = vec4(sun.center, sun.radius);
    let distance = sun.center.length();
    set.sun_dir = vec4(sun.center / distance, distance);
    set.info[0] = 1;
    set.occ[0] = vec4(DVec3::ZERO, SATURN_A);
    set.pole[0] = vec4(DVec3::Z, SATURN_C / SATURN_A);
    (set, s_hat)
}

fn gpu_and_cpu(sets: &[ShadowSet], points: &[DVec3]) -> Vec<(f64, f64)> {
    let gpu = context();
    let p: Vec<[f32; 4]> = points.iter().map(|&v| vec4(v, 0.0)).collect();
    let values = run_kernel(&gpu, "many", &[], sets, &p, points.len());
    values
        .iter()
        .enumerate()
        .map(|(i, &v)| {
            let x = DVec3::new(f64::from(p[i][0]), f64::from(p[i][1]), f64::from(p[i][2]));
            (f64::from(v), cpu_sun_fraction(&sets[i], x))
        })
        .collect()
}

#[test]
fn ca120_tol_70_b_the_gpu_ellipsoid_shadow_matches_the_cpu_model_at_the_five_points() {
    let (set, s_hat) = saturn_set(-6.29);
    let lateral = s_hat.cross(DVec3::Y).normalize();
    let sun_alpha = set.sun[3] as f64
        / DVec3::new(set.sun[0].into(), set.sun[1].into(), set.sun[2].into()).length();
    let annular_d = 2.4e11;
    let points = [
        ("pleine lumière", DVec3::new(0.0, 1.4e8, 0.0)),
        ("pleine ombre", -s_hat * 1.0e8),
        (
            "pénombre F = 0,3",
            ring_point_with_fraction(-6.29, 1.0e8, 0.3),
        ),
        (
            "pénombre F = 0,7",
            ring_point_with_fraction(-6.29, 1.4e8, 0.7),
        ),
        (
            "annulaire (R_o = 0,5)",
            -s_hat * annular_d + lateral * 0.3 * sun_alpha * annular_d,
        ),
    ];
    let coords: Vec<DVec3> = points.iter().map(|p| p.1).collect();
    let sets = vec![set; points.len()];
    let results = gpu_and_cpu(&sets, &coords);
    let mut worst: f64 = 0.0;
    for ((label, _), (gpu, cpu)) in points.iter().zip(&results) {
        let error = (gpu - cpu).abs();
        println!("{label} : GPU {gpu:.6}, CPU {cpu:.6}, écart {error:.2e}");
        worst = worst.max(error);
    }
    assert!(
        results[0].0 == 1.0 && results[1].0 == 0.0,
        "pleine lumière et pleine ombre exactes"
    );
    assert!(results[2].0 > 0.05 && results[2].0 < 0.95, "pénombre");
    assert!(
        results[4].0 > 0.05 && results[4].0 < 0.95,
        "annulaire partiel"
    );
    assert!(worst <= TOL_70_B, "TOL-70 (b) : {worst:.2e}");
    assert_eq!(MAX_OCCLUDERS, 4);
}

#[test]
fn tol_70_b_sweep_of_ring_plane_and_annular_configurations() {
    let mut sets = Vec::new();
    let mut points = Vec::new();
    // Plan des anneaux : r de 72 633 à 140 886 km, F cible de 0,05 à 0,95, trois élévations du Soleil.
    for b_deg in [-26.7, -6.29, 3.58] {
        let (set, _) = saturn_set(b_deg);
        for r in [7.3e7, 9.0e7, 1.1e8, 1.4e8] {
            for target in [0.05, 0.25, 0.5, 0.75, 0.95] {
                if let Some(point) = try_ring_point_with_fraction(b_deg, r, target) {
                    sets.push(set);
                    points.push(point);
                }
            }
        }
    }
    let penumbra = sets.len();
    // Derrière Saturne, de la pénombre aux éclipses annulaires.
    let (set, s_hat) = saturn_set(-6.29);
    let lateral = s_hat.cross(DVec3::Y).normalize();
    let sun_alpha = set.sun[3] as f64
        / DVec3::new(set.sun[0].into(), set.sun[1].into(), set.sun[2].into()).length();
    for distance in [1.5e11, 2.4e11, 4.0e11] {
        for offset in [0.0, 0.1, 0.3, 0.5, 0.8] {
            sets.push(set);
            points.push(-s_hat * distance + lateral * offset * sun_alpha * distance);
        }
    }
    let results = gpu_and_cpu(&sets, &points);
    let (mut worst_pen, mut worst_ann): (f64, f64) = (0.0, 0.0);
    for (i, (gpu, cpu)) in results.iter().enumerate() {
        let error = (gpu - cpu).abs();
        if i < penumbra {
            if error > 3.0e-5 {
                println!("  point {i} : GPU {gpu:.6}, CPU {cpu:.6}, écart {error:.2e}");
            }
            worst_pen = worst_pen.max(error);
        } else {
            worst_ann = worst_ann.max(error);
        }
    }
    println!(
        "balayage : pénombre {penumbra} points, pire écart {worst_pen:.2e} ; annulaire {} points, pire écart {worst_ann:.2e}",
        results.len() - penumbra
    );
    assert!(worst_pen <= TOL_70_B, "pénombre : {worst_pen:.2e}");
    assert!(worst_ann <= TOL_70_B, "annulaire : {worst_ann:.2e}");
}

/// Le rayon de `x` vers le CENTRE du Soleil traverse-t-il l'ellipsoïde de Saturne ? Référence f64 de `TOL-77` (c).
fn center_ray_hits(x: DVec3, sun_center: DVec3) -> bool {
    let stretch = |v: DVec3| DVec3::new(v.x, v.y, v.z * SATURN_A / SATURN_C);
    let d = (sun_center - x).normalize();
    let (o, dd) = (stretch(-x), stretch(d));
    let along = o.dot(dd) / dd.dot(dd);
    let h2 = (SATURN_A * SATURN_A - (o - dd * along).length_squared()) / dd.dot(dd);
    h2 >= 0.0 && along - h2.sqrt() > 0.0
}

#[test]
fn tol_77_c_ring_points_in_saturns_shadow_are_classified_like_the_f64_ray_test_outside_a_10_km_band()
 {
    const BAND_M: f64 = 10_000.0;
    let mut sets = Vec::new();
    let mut points = Vec::new();
    for b_deg in [-26.7, -6.29, 3.58] {
        let (set, _) = saturn_set(b_deg);
        let (sun, _, _) = scene(b_deg);
        // Anneaux : r de 72 633 à 140 886 km, azimuts autour de l'anti-Soleil (le bord de l'ombre y passe).
        for i in 0..40 {
            for j in 0..40 {
                let r = 7.2633e7 + (1.40886e8 - 7.2633e7) * f64::from(i) / 39.0;
                let th = std::f64::consts::PI + (f64::from(j) / 39.0 - 0.5) * 1.6;
                let x = DVec3::new(r * th.cos(), r * th.sin(), 0.0);
                // Hors d'une bande de 10 km : la classification ne change sous aucun des 8 décalages de 10 km dans le plan.
                let class = center_ray_hits(x, sun.center);
                let stable = (0..8).all(|k| {
                    let a = f64::from(k) * std::f64::consts::FRAC_PI_4;
                    center_ray_hits(x + DVec3::new(a.cos(), a.sin(), 0.0) * BAND_M, sun.center)
                        == class
                });
                if stable {
                    sets.push(set);
                    points.push((x, class));
                }
            }
        }
    }
    let coords: Vec<DVec3> = points.iter().map(|p| p.0).collect();
    let results = gpu_and_cpu(&sets, &coords);
    let shadowed = points.iter().filter(|p| p.1).count();
    let mismatches = points
        .iter()
        .zip(&results)
        .filter(|((_, class), (gpu, _))| (*gpu < 0.5) != *class)
        .count();
    println!(
        "TOL-77 (c) : {} points hors bande ({shadowed} dans l'ombre, {} éclairés), {mismatches} classifications différentes",
        points.len(),
        points.len() - shadowed
    );
    assert!(
        shadowed > 200 && points.len() - shadowed > 200,
        "les deux classes doivent être représentées"
    );
    assert_eq!(mismatches, 0, "TOL-77 (c)");
}

/// `TOL-70` (b), chemin des cordes (lot 2c) : la Lune dans la pénombre de la Terre ellipsoïdale, balayage DENSE (400 positions
/// transversales couvrant toute la pénombre, soit F de 0 à 1), GPU contre modèle CPU sur les données f32 du `ShadowSet`.
#[test]
fn tol_70_b_dense_sweep_of_the_chord_path_moon_in_the_penumbra_of_the_earth() {
    let mut worst = (0.0_f64, 0.0_f64, 0.0_f64);
    for tilt_deg in [0.0, 23.44] {
        let (sun, ell, along_pole, equatorial) = earth_scene(tilt_deg, 1.0);
        let mut set = ShadowSet::EMPTY;
        set.sun = vec4(sun.center, sun.radius);
        let distance = sun.center.length();
        set.sun_dir = vec4(sun.center / distance, distance);
        set.info[0] = 1;
        set.occ[0] = vec4(DVec3::ZERO, EARTH_A);
        set.pole[0] = vec4(ell.pole, EARTH_C / EARTH_A);
        for d in [356_500.0e3, 384_400.0e3, 406_700.0e3] {
            for dir in [along_pole, equatorial] {
                let points: Vec<DVec3> = (0..400)
                    .map(|i| -DVec3::X * d + dir * (EARTH_A * (0.6 + 0.8 * f64::from(i) / 399.0)))
                    .collect();
                let results = gpu_and_cpu(&vec![set; points.len()], &points);
                for (gpu, cpu) in results {
                    if (gpu - cpu).abs() > worst.0 {
                        worst = ((gpu - cpu).abs(), cpu, d);
                    }
                }
            }
        }
    }
    println!(
        "chemin des cordes, balayage dense : pire écart GPU / CPU {:.2e} (F CPU {:.4}, d {:.4e})",
        worst.0, worst.1, worst.2
    );
    assert!(worst.0 <= TOL_70_B, "TOL-70 (b), cordes : {:.2e}", worst.0);
}
