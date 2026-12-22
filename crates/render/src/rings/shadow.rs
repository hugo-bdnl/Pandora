//! Ombre des anneaux sur la planète (lot 2b d'E1.2, `docs/physics/ombres-eclipses.md` § 1.4, CA-121 « anneaux sur Saturne »,
//! `TOL-77`). Modèle CPU en f64 ; miroir WGSL : `shaders/shadows/ring_shadow.part.wgsl`.
//!
//! Un rayon qui traverse le plan des anneaux (couche mince) au rayon `r` est atténué de `T = exp(-tau_n(r) / |mu0|)`, `mu0` =
//! cosinus entre le rayon et la normale. La fraction du flux solaire reçue en `x` est la moyenne, pondérée par l'assombrissement
//! centre-bord, de `T` sur les rayons `x -> disque solaire` : [`ring_shadow_fraction`] (48 rayons en tournesol, comme le shader) ; la
//! référence indépendante [`ring_shadow_reference`] intègre sur `rings x sectors` rayons.

use glam::DVec3;

use super::{RING_LAYERS, RingSpec};
use crate::shadows::disc::{SphereM, limb_intensity};

/// Nombre d'échantillons du disque solaire (tournesol) et angle d'or (rad) : miroir de `RING_SAMPLES` et `RING_GOLDEN_ANGLE`.
pub const SAMPLES: usize = 48;
pub const GOLDEN_ANGLE_RAD: f64 = 2.399_963_229_728_653;

/// Transmission d'une traversée du plan sous le cosinus `mu0` depuis la normale (`TOL-77` (a)).
pub fn transmission(tau: f64, mu0: f64) -> f64 {
    (-tau / mu0.max(1.0e-4)).exp()
}

/// Traversée du plan (normale `n`, passant par l'origine) par le rayon `x + t d` : `(rayon dans le plan, t)` ; `None` si le
/// rayon est parallèle au plan (`TOL-77` (b)).
pub fn plane_hit(x: DVec3, d: DVec3, n: DVec3) -> Option<(f64, f64)> {
    let nd = n.dot(d);
    if nd.abs() < 1.0e-9 {
        return None;
    }
    let t = -n.dot(x) / nd;
    let in_plane = (x - n * n.dot(x)) + (d - n * nd) * t;
    Some((in_plane.length(), t))
}

/// Profondeur optique normale au rayon `radius_m` : zone de `spec` (`tau / <alpha>`), puis détail radial `alpha_at(u)` de la
/// bande de texture (`u` = coordonnée radiale de 0 à 1).
pub fn tau_at(spec: &RingSpec, radius_m: f64, alpha_at: &dyn Fn(f64) -> f64) -> f64 {
    let u = ((radius_m - spec.inner_m) / (spec.outer_m - spec.inner_m)).clamp(0.0, 1.0);
    let zone = spec.layers[..RING_LAYERS - 1]
        .iter()
        .position(|l| u < f64::from(l.u_max))
        .unwrap_or(RING_LAYERS - 1);
    let layer = &spec.layers[zone];
    f64::from(layer.tau) / f64::from(layer.mean_alpha).max(1.0e-6) * alpha_at(u)
}

/// Transmission d'un rayon `x -> direction d` jusqu'à la distance `max_t` (le Soleil), 1 s'il ne traverse pas les anneaux.
fn ray_transmission(
    spec: &RingSpec,
    alpha_at: &dyn Fn(f64) -> f64,
    x: DVec3,
    d: DVec3,
    n: DVec3,
    max_t: f64,
) -> f64 {
    match plane_hit(x, d, n) {
        Some((radius, t))
            if t > 0.0 && t < max_t && radius >= spec.inner_m && radius <= spec.edge_m =>
        {
            transmission(tau_at(spec, radius, alpha_at), n.dot(d).abs())
        }
        _ => 1.0,
    }
}

pub(crate) fn disc_basis(s_hat: DVec3, n: DVec3) -> (DVec3, DVec3) {
    // Base liée au plan des anneaux (e1 = n x s_hat, horizontal), miroir du shader : le motif de rayons ne dépend pas du repère.
    let c = n.cross(s_hat);
    let e1 = if c.length_squared() > 1.0e-6 {
        c.normalize()
    } else {
        let helper = if s_hat.x.abs() < 0.9 {
            DVec3::X
        } else {
            DVec3::Y
        };
        s_hat.cross(helper).normalize()
    };
    (e1, s_hat.cross(e1))
}

/// Fraction du flux solaire transmise par les anneaux en `x` (relatif au centre de la planète), 48 rayons (miroir du shader).
pub fn ring_shadow_fraction(
    spec: &RingSpec,
    alpha_at: &dyn Fn(f64) -> f64,
    x: DVec3,
    sun: SphereM,
    n: DVec3,
) -> f64 {
    let s = sun.center - x;
    let ds = s.length();
    let (e1, e2) = disc_basis(s / ds, n);
    let (mut sum, mut weights) = (0.0, 0.0);
    for i in 0..SAMPLES {
        let rho = ((i as f64 + 0.5) / SAMPLES as f64).sqrt();
        let phi = i as f64 * GOLDEN_ANGLE_RAD;
        let weight = limb_intensity(rho);
        let point = s + (e1 * phi.cos() + e2 * phi.sin()) * (rho * sun.radius);
        sum += weight * ray_transmission(spec, alpha_at, x, point.normalize(), n, ds);
        weights += weight;
    }
    sum / weights
}

/// Référence indépendante (`TOL-77`) : rayons vers `rings x sectors` points du disque solaire (poids de l'angle solide et de
/// l'assombrissement centre-bord, comme `disc::reference_rays`), chacun traversant les anneaux exactement.
pub fn ring_shadow_reference(
    spec: &RingSpec,
    alpha_at: &dyn Fn(f64) -> f64,
    x: DVec3,
    sun: SphereM,
    n: DVec3,
    rings: usize,
    sectors: usize,
) -> f64 {
    let s = sun.center - x;
    let ds = s.length();
    let axis = s / ds;
    let (e1, e2) = disc_basis(axis, n);
    let sin_alpha = sun.radius / ds;
    let (mut seen, mut total) = (0.0, 0.0);
    let dphi = std::f64::consts::TAU / sectors as f64;
    for i in 0..rings {
        let rho = (i as f64 + 0.5) / rings as f64;
        let sin_beta = rho * sin_alpha;
        let cos_beta = (1.0 - sin_beta * sin_beta).sqrt();
        let weight = limb_intensity(rho) * rho / cos_beta / rings as f64 * dphi;
        for j in 0..sectors {
            let phi = (j as f64 + 0.5) * dphi;
            let dir = axis * cos_beta + (e1 * phi.cos() + e2 * phi.sin()) * sin_beta;
            total += weight;
            seen += weight * ray_transmission(spec, alpha_at, x, dir, n, ds);
        }
    }
    seen / total
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::photometry::{AU_M, SUN_RADIUS_M};
    use crate::rings::SATURN_RINGS;

    const SATURN_A: f64 = 60_268.0e3;
    const SATURN_C: f64 = 54_364.0e3;

    fn sun_at(b_deg: f64) -> SphereM {
        let b = b_deg.to_radians();
        SphereM {
            center: DVec3::new(b.cos(), 0.0, b.sin()) * 9.4628 * AU_M,
            radius: SUN_RADIUS_M,
        }
    }

    /// Point de la surface de l'ellipsoïde de Saturne à la latitude géocentrique `lat_deg`, longitude `lon_deg` (compté depuis
    /// la direction du Soleil projetée).
    fn surface_point(lat_deg: f64, lon_deg: f64) -> DVec3 {
        let (lat, lon) = (lat_deg.to_radians(), lon_deg.to_radians());
        let dir = DVec3::new(lat.cos() * lon.cos(), lat.cos() * lon.sin(), lat.sin());
        // Rayon de l'ellipsoïde dans la direction `dir`.
        let r = 1.0
            / ((dir.x * dir.x + dir.y * dir.y) / (SATURN_A * SATURN_A)
                + dir.z * dir.z / (SATURN_C * SATURN_C))
                .sqrt();
        dir * r
    }

    /// Profil radial de test : bande à alpha 1 partout (les zones de `SATURN_RINGS` donnent seules la profondeur optique).
    fn flat(_u: f64) -> f64 {
        1.0
    }

    #[test]
    fn no_ring_shadow_beyond_the_outer_edge_of_ring_a() {
        // NSSDC : bord extérieur de A à 136 780 km. `x` est placé derrière le point visé du plan, sur le rayon du Soleil.
        let sun = sun_at(-6.29);
        let fraction = |radius_m: f64| {
            let x = DVec3::new(0.0, radius_m, 0.0) - sun.center.normalize() * 2.0e7;
            ring_shadow_fraction(&SATURN_RINGS, &flat, x, sun, DVec3::Z)
        };
        assert!(fraction(135_500.0e3) < 0.5, "{}", fraction(135_500.0e3));
        for radius_m in [137_500.0e3, 139_000.0e3] {
            assert_eq!(fraction(radius_m), 1.0, "ombre à {radius_m} m");
        }
    }

    #[test]
    fn the_plane_hit_radius_is_exact_for_a_known_geometry() {
        // Rayon vers le Soleil à 30 degrés au-dessus du plan, depuis (0, 0, -1e7) : traverse le plan à 1e7 / tan(30 deg) du point.
        let d = DVec3::new(30f64.to_radians().cos(), 0.0, 30f64.to_radians().sin());
        let (radius, t) = plane_hit(DVec3::new(0.0, 5.0e7, -1.0e7), d, DVec3::Z).unwrap();
        let expected_t = 1.0e7 / 30f64.to_radians().sin();
        assert!((t - expected_t).abs() < 1.0e-6 * expected_t);
        let hit = DVec3::new(expected_t * d.x, 5.0e7, 0.0);
        assert!(
            (radius - hit.length()).abs() < 1.0e-3,
            "{radius} contre {}",
            hit.length()
        );
        assert!(plane_hit(DVec3::ZERO, DVec3::X, DVec3::Z).is_none());
    }

    #[test]
    fn the_forty_eight_ray_model_matches_the_disc_quadrature_on_the_globe() {
        let sun = sun_at(-6.29);
        let mut worst: f64 = 0.0;
        let mut non_trivial = 0;
        // Soleil au sud du plan (B < 0) : l'ombre des anneaux tombe sur l'hémisphère NORD, entre l'équateur et le terminateur.
        for lat in [0.3, 1.0, 2.0, 3.0, 4.0, 5.0] {
            for lon in [-40.0, 0.0, 40.0] {
                let x = surface_point(lat, lon);
                let model = ring_shadow_fraction(&SATURN_RINGS, &flat, x, sun, DVec3::Z);
                let reference =
                    ring_shadow_reference(&SATURN_RINGS, &flat, x, sun, DVec3::Z, 1024, 1024);
                if reference < 0.999 {
                    non_trivial += 1;
                }
                println!(
                    "lat {lat:6.1} lon {lon:6.1} : modèle {model:.5} référence {reference:.5} écart {:.1e}",
                    (model - reference).abs()
                );
                worst = worst.max((model - reference).abs());
            }
        }
        assert!(
            non_trivial >= 5,
            "l'ombre des anneaux doit toucher le globe : {non_trivial}"
        );
        assert!(worst < 2.0e-2, "écart du modèle à 48 rayons : {worst:.2e}");
    }

    /// Latitude (degrés) du méridien subsolaire où la fraction du modèle vaut `target`, entre `lo` et `hi` (F décroît avec la latitude).
    fn latitude_with_fraction(target: f64, lo: f64, hi: f64) -> f64 {
        let sun = sun_at(-6.29);
        let f = |lat: f64| {
            ring_shadow_fraction(&SATURN_RINGS, &flat, surface_point(lat, 0.0), sun, DVec3::Z)
        };
        let (mut lo, mut hi) = (lo, hi);
        for _ in 0..60 {
            let mid = 0.5 * (lo + hi);
            if f(mid) > target {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        0.5 * (lo + hi)
    }

    #[test]
    fn the_forty_eight_ray_model_stays_within_a_few_percent_inside_the_ring_edge_penumbra() {
        // Bord intérieur de l'anneau C (1,0 à 2,0 degrés de latitude ici) : la pénombre sur le globe ne fait que ~10 km.
        let sun = sun_at(-6.29);
        let mut worst: f64 = 0.0;
        for target in [0.9, 0.7, 0.5, 0.3, 0.15] {
            let lat = latitude_with_fraction(target, 1.0, 2.0);
            let x = surface_point(lat, 0.0);
            let model = ring_shadow_fraction(&SATURN_RINGS, &flat, x, sun, DVec3::Z);
            let reference =
                ring_shadow_reference(&SATURN_RINGS, &flat, x, sun, DVec3::Z, 2048, 2048);
            println!(
                "bord de C, F {target} : modèle {model:.4} référence {reference:.4} écart {:.1e}",
                (model - reference).abs()
            );
            worst = worst.max((model - reference).abs());
        }
        assert!(worst < 4.0e-2, "pénombre d'un bord : {worst:.2e}");
    }
}
