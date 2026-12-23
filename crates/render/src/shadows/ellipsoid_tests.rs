//! `TOL-70` (a) pour l'occultant ellipsoïdal : modèle CPU (`ellipsoid_fraction`) contre la quadrature de rayons 3D
//! (`reference_rays_ellipsoid`, 4 096 anneaux x 4 096 secteurs, intersection rayon-ellipsoïde exacte). Saturne : demi-axes de
//! pck00011 (60 268 / 54 364 km, constantes.md), Soleil à 9,4628 au (géométrie de la capture (d), ombres-eclipses.md § 4).

#![allow(clippy::disallowed_methods)]

use glam::DVec3;

use super::{EllipsoidM, ellipsoid_fraction, reference_rays_ellipsoid};
use crate::photometry::{AU_M, SUN_RADIUS_M};
use crate::shadows::disc::SphereM;

pub(crate) const SATURN_A: f64 = 60_268.0e3;
pub(crate) const SATURN_C: f64 = 54_364.0e3;
const RINGS: usize = 4096;
const SECTORS: usize = 4096;

/// Soleil à l'élévation `b_deg` au-dessus du plan des anneaux (le pôle est +Z), à 9,4628 au ; Saturne à l'origine.
pub(crate) fn scene(b_deg: f64) -> (SphereM, EllipsoidM, DVec3) {
    let b = b_deg.to_radians();
    let s_hat = DVec3::new(b.cos(), 0.0, b.sin());
    let sun = SphereM {
        center: s_hat * 9.4628 * AU_M,
        radius: SUN_RADIUS_M,
    };
    let ell = EllipsoidM {
        center: DVec3::ZERO,
        pole: DVec3::Z,
        equatorial_m: SATURN_A,
        polar_m: SATURN_C,
    };
    (sun, ell, s_hat)
}

/// Point du plan des anneaux à la distance `r` du centre dont l'azimut (compté depuis l'anti-Soleil) donne `F = target`,
/// trouvé par balayage puis bissection sur le modèle (la cible ne sert qu'à CHOISIR le point : la comparaison à la référence est
/// ensuite faite en ce point). `None` : le cercle de rayon `r` ne traverse pas cette valeur de `F`.
pub(crate) fn try_ring_point_with_fraction(b_deg: f64, r: f64, target: f64) -> Option<DVec3> {
    let (sun, ell, _) = scene(b_deg);
    let at = |dtheta: f64| {
        // anti-Soleil = -X ; un azimut `pi + dtheta` écarte le point de l'axe.
        let th = std::f64::consts::PI + dtheta;
        DVec3::new(r * th.cos(), r * th.sin(), 0.0)
    };
    let f = |dtheta: f64| ellipsoid_fraction(at(dtheta), sun, ell);
    let steps = 3000;
    let mut previous = 0.0;
    for i in 1..=steps {
        let current = 1.5 * f64::from(i) / f64::from(steps);
        if f(previous) < target && f(current) >= target {
            let (mut lo, mut hi) = (previous, current);
            for _ in 0..80 {
                let mid = 0.5 * (lo + hi);
                if f(mid) < target {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            return Some(at(0.5 * (lo + hi)));
        }
        previous = current;
    }
    None
}

pub(crate) fn ring_point_with_fraction(b_deg: f64, r: f64, target: f64) -> DVec3 {
    try_ring_point_with_fraction(b_deg, r, target).expect("F cible atteinte sur ce cercle")
}

#[test]
fn full_light_and_full_shadow_are_exact() {
    let (sun, ell, s_hat) = scene(-6.29);
    // Pleine lumière : côté Soleil, et très loin de l'axe.
    assert_eq!(ellipsoid_fraction(s_hat * 1.0e8, sun, ell), 1.0);
    assert_eq!(
        ellipsoid_fraction(DVec3::new(0.0, 1.4e8, 0.0), sun, ell),
        1.0
    );
    // Pleine ombre : sur l'axe derrière Saturne, anneaux compris.
    for r in [7.3e7, 1.0e8, 1.4e8] {
        let x = -s_hat * r;
        assert_eq!(ellipsoid_fraction(x, sun, ell), 0.0, "r = {r}");
    }
    // Dans l'ellipsoïde.
    assert_eq!(
        ellipsoid_fraction(DVec3::new(0.0, 0.0, 5.0e7), sun, ell),
        0.0
    );
}

fn compare(label: &str, x: DVec3, sun: SphereM, ell: EllipsoidM) -> f64 {
    let model = ellipsoid_fraction(x, sun, ell);
    let reference = reference_rays_ellipsoid(x, sun, ell, RINGS, SECTORS);
    let error = (model - reference).abs();
    println!("{label} : modèle {model:.6}, référence {reference:.6}, écart {error:.2e}");
    error
}

#[test]
fn tol_70_a_penumbra_on_the_ring_plane_matches_the_ray_quadrature() {
    let mut worst: f64 = 0.0;
    for (b_deg, r, target) in [
        (-6.29, 1.0e8, 0.2),
        (-6.29, 1.0e8, 0.5),
        (-6.29, 1.0e8, 0.8),
        (-6.29, 1.4e8, 0.5),
        (-6.29, 7.3e7, 0.5),
        (-26.7, 9.0e7, 0.35),
        (3.58, 1.2e8, 0.65),
    ] {
        let (sun, ell, _) = scene(b_deg);
        let x = ring_point_with_fraction(b_deg, r, target);
        worst = worst.max(compare(
            &format!("B {b_deg}, r {r:e}, F {target}"),
            x,
            sun,
            ell,
        ));
    }
    assert!(worst <= 1.0e-4, "TOL-70 (a) : {worst:.2e}");
}

#[test]
fn tol_70_a_annular_eclipse_behind_the_ellipsoid_matches_the_ray_quadrature() {
    // Éclipse annulaire de Saturne (silhouette elliptique de 0,3 à 0,8 rayon solaire, centre dans le disque solaire).
    let (sun, ell, s_hat) = scene(-6.29);
    let sun_alpha = SUN_RADIUS_M / (9.4628 * AU_M);
    let lateral = s_hat.cross(DVec3::Y).normalize();
    let mut worst: f64 = 0.0;
    for (distance, offset) in [(1.5e11, 0.0), (2.4e11, 0.0), (2.4e11, 0.5), (4.0e11, 0.3)] {
        let x = -s_hat * distance + lateral * offset * sun_alpha * distance;
        worst = worst.max(compare(
            &format!("annulaire d {distance:e}, décalage {offset}"),
            x,
            sun,
            ell,
        ));
    }
    assert!(worst <= 1.0e-4, "TOL-70 (a), annulaire : {worst:.2e}");
}

#[test]
#[ignore = "mesure du domaine (imprime le tableau de measurements/e12-2b/README.md)"]
fn sweep_behind_saturn_prints_the_error_per_regime() {
    let (sun, ell, s_hat) = scene(-6.29);
    let sun_alpha = SUN_RADIUS_M / (9.4628 * AU_M);
    // Direction perpendiculaire à l'axe, dans le plan du pôle.
    let lateral = s_hat.cross(DVec3::Y).normalize();
    for distance in [
        3.0e9, 1.0e10, 2.0e10, 5.0e10, 1.0e11, 1.5e11, 2.4e11, 4.0e11,
    ] {
        let r_o = (SATURN_A / distance) / sun_alpha;
        for offset_sun_radii in [0.0, 0.3, 0.8, 1.5, 3.0, 6.0] {
            let x = -s_hat * distance + lateral * offset_sun_radii * sun_alpha * distance;
            let model = ellipsoid_fraction(x, sun, ell);
            let reference = reference_rays_ellipsoid(x, sun, ell, 1536, 1536);
            println!(
                "d {distance:.1e} R_o {r_o:7.2} décalage {offset_sun_radii:3.1} : modèle {model:.5} réf {reference:.5} écart {:.1e}",
                (model - reference).abs()
            );
        }
    }
}

#[test]
#[ignore = "mesure du domaine (imprime le tableau de measurements/e12-2b/README.md)"]
fn sweep_penumbra_edge_prints_the_worst_error_per_apparent_size() {
    let (sun, ell, s_hat) = scene(-6.29);
    let sun_alpha = SUN_RADIUS_M / (9.4628 * AU_M);
    let lateral = s_hat.cross(DVec3::Y).normalize();
    for distance in [4.0e9, 6.0e9, 1.0e10, 1.5e10, 2.0e10, 3.0e10] {
        let r_o = (SATURN_A / distance) / sun_alpha;
        let mut worst: f64 = 0.0;
        let mut worst_f = 0.0;
        for step in 0..=24 {
            let offset = r_o * (0.9 + 0.2 * f64::from(step) / 24.0);
            let x = -s_hat * distance + lateral * offset * sun_alpha * distance;
            let model = ellipsoid_fraction(x, sun, ell);
            if model <= 1e-9 || model >= 1.0 - 1e-9 {
                continue;
            }
            let reference = reference_rays_ellipsoid(x, sun, ell, 3072, 3072);
            if (model - reference).abs() > worst {
                worst = (model - reference).abs();
                worst_f = reference;
            }
        }
        println!("d {distance:.1e} R_o {r_o:6.2} : pire écart {worst:.1e} (F {worst_f:.3})");
    }
}

// ---- Lot 2c : la Lune dans la pénombre d'une Terre ELLIPSOÏDALE (condition de l'astrophysicien sur `TOL-70` (a)) -----------------
//
// Terre : pck00011 `BODY399_RADII` (6 378,1366 / 6 356,7519 km, constantes.md « Formes et rayons »), Soleil à 1 au, Lune à son périgée
// moyen (356 500 km), sa distance moyenne (384 400 km) et son apogée moyen (406 700 km) : silhouette de `R_o` = 3,4 à 3,9 rayons solaires,
// centre HORS du disque solaire dans la pénombre (domaine du cercle osculateur, `ombres-eclipses.md` § 1.3). Écart attendu ~2e-6 (la
// silhouette de la Terre est presque un cercle : aplatissement 3,4e-3).

pub(crate) const EARTH_A: f64 = 6_378_136.6;
pub(crate) const EARTH_C: f64 = 6_356_751.9;

pub(crate) fn earth_scene(tilt_deg: f64, enlargement: f64) -> (SphereM, EllipsoidM, DVec3, DVec3) {
    // Soleil sur +X ; pôle de la Terre incliné de `tilt_deg` sur le plan perpendiculaire à la direction du Soleil (obliquité de ±23,44° aux
    // solstices), dans le plan XZ.
    let tilt = tilt_deg.to_radians();
    let pole = DVec3::new(tilt.sin(), 0.0, tilt.cos()).normalize();
    let sun = SphereM {
        center: DVec3::X * AU_M,
        radius: SUN_RADIUS_M,
    };
    let ell = EllipsoidM {
        center: DVec3::ZERO,
        pole,
        equatorial_m: EARTH_A * enlargement,
        polar_m: EARTH_C * enlargement,
    };
    // Direction transversale : le long de la projection du pôle sur le plan de l'ombre, et le long de l'équateur (Y).
    let along_pole = (pole - DVec3::X * pole.dot(DVec3::X)).normalize();
    (sun, ell, along_pole, DVec3::Y)
}

/// Point à la distance `d` derrière la Terre, décalé le long de `dir`, où le modèle donne `F = target` (bissection).
fn moon_point_with_fraction(
    sun: SphereM,
    ell: EllipsoidM,
    d: f64,
    dir: DVec3,
    target: f64,
) -> DVec3 {
    let at = |lam: f64| -DVec3::X * d + dir * lam;
    let f = |lam: f64| ellipsoid_fraction(at(lam), sun, ell);
    let (mut lo, mut hi) = (0.0, 2.0 * ell.equatorial_m);
    assert!(f(lo) < target && f(hi) > target);
    for _ in 0..80 {
        let mid = 0.5 * (lo + hi);
        if f(mid) < target {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    at(0.5 * (lo + hi))
}

#[test]
fn tol_70_a_moon_in_the_penumbra_of_an_ellipsoidal_earth_matches_the_ray_quadrature() {
    let sun_alpha = SUN_RADIUS_M / AU_M;
    let mut worst: f64 = 0.0;
    let mut count = 0;
    // `enlargement` : 1 (pck00011) et 1,02 (règle de Danjon, ombre agrandie de la Terre à atmosphère).
    for enlargement in [1.0, 1.02] {
        for tilt_deg in [0.0, 23.44] {
            let (sun, ell, along_pole, equatorial) = earth_scene(tilt_deg, enlargement);
            for d in [356_500.0e3, 384_400.0e3, 406_700.0e3] {
                let r_o = ell.equatorial_m / d / sun_alpha;
                for (name, dir) in [("pôle", along_pole), ("équateur", equatorial)] {
                    for target in [0.2, 0.5, 0.8] {
                        let x = moon_point_with_fraction(sun, ell, d, dir, target);
                        let error = compare(
                            &format!(
                                "Terre x{enlargement} inclinée de {tilt_deg} deg, d {d:.4e}, R_o {r_o:.2}, décalage {name}, F {target}"
                            ),
                            x,
                            sun,
                            ell,
                        );
                        worst = worst.max(error);
                        count += 1;
                    }
                }
            }
        }
    }
    println!("Terre ellipsoïdale, Lune dans la pénombre : {count} points, pire écart {worst:.2e}");
    assert!(worst <= 1.0e-4, "TOL-70 (a), Terre-Lune : {worst:.2e}");
}
