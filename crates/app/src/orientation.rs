//! Orientation des corps d'après les éléments de rotation IAU (WGCCRE, Archinal et al. 2018), tels que tabulés dans
//! NAIF `pck00011.tpc` (https://naif.jpl.nasa.gov/pub/naif/generic_kernels/pck/pck00011.tpc) et portés de
//! `src/render/orientation.ts` (prototype TypeScript, récupération du 2026-10-11) ; porté du prototype Rust `proto-departage-final`.
//!
//! Les dérives séculaires du pôle et de W (par siècle) sont ignorées, comme dans le TS : sous le degré sur la durée du
//! prototype. En particulier le pôle de la Terre est celui de J2000 (RA 0°, Dec 90°), sans précession ni nutation.
//!
//! Repère « sphère » (identique au TS) : +Y = pôle, +X = longitude 0 (u = 0,5 d'une carte équirectangulaire),
//! la longitude croît vers -Z. Passage à l'ICRF : R_z(α + 90°) R_x(90° − δ) R_z(W) R_x(+90°).

use pandora_coords::glam::{DQuat, DVec3};

const SECONDS_PER_DAY: f64 = 86_400.0;

/// Éléments de rotation IAU à J2000.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RotationElements {
    pub pole_ra_deg: f64,
    pub pole_dec_deg: f64,
    /// Angle du méridien origine à J2000 (°).
    pub w0_deg: f64,
    /// Vitesse du méridien origine (°/jour, négative = rétrograde).
    pub w_rate_deg_per_day: f64,
}

const fn el(ra: f64, dec: f64, w0: f64, rate: f64) -> RotationElements {
    RotationElements {
        pole_ra_deg: ra,
        pole_dec_deg: dec,
        w0_deg: w0,
        w_rate_deg_per_day: rate,
    }
}

/// Éléments de rotation d'un corps (clés = identifiants de la scène) ; `None` pour les petits corps sans éléments
/// dans le rapport WGCCRE 2015 retenu ici (Pallas), traités en sphères d'albédo uni. Cérès et Vesta ont leurs éléments
/// (pck00011, Archinal et al. 2018).
pub fn rotation_elements(id: &str) -> Option<RotationElements> {
    Some(match id {
        "sun" => el(286.13, 63.87, 84.176, 14.1844),
        "mercury" => el(281.0103, 61.4155, 329.5988, 6.1385108),
        "venus" => el(272.76, 67.16, 160.2, -1.4813688),
        "earth" => el(0.0, 90.0, 190.147, 360.9856235),
        "moon" => el(269.9949, 66.5392, 38.3213, 13.17635815),
        "mars" => el(317.269202, 54.432516, 176.049863, 350.891982443297),
        "jupiter" => el(268.056595, 64.495303, 284.95, 870.536),
        "saturn" => el(40.589, 83.537, 38.9, 810.7939024),
        "uranus" => el(257.311, -15.175, 203.81, -501.1600928),
        "neptune" => el(299.36, 43.46, 249.978, 541.1397757),
        "pluto" => el(132.993, -6.163, 302.695, 56.3625225),
        // Archinal et al. 2018 (rapport WGCCRE 2015), tel que dans NAIF `pck00011.tpc` : BODY2000001_POLE_RA 291.418,
        // _POLE_DEC 66.764, _PM 170.650 + 952.1532 d (Cérès) ; BODY2000004_POLE_RA 309.031, _POLE_DEC 42.235,
        // _PM 285.39 + 1617.3329428 d (Vesta). Récupération du 2026-11-03.
        "ceres" => el(291.418, 66.764, 170.650, 952.1532),
        "vesta" => el(309.031, 42.235, 285.39, 1617.3329428),
        _ => return None,
    })
}

/// Axe de rotation (unitaire) en ICRF.
pub fn pole_direction(el: &RotationElements) -> DVec3 {
    let (ra, dec) = (el.pole_ra_deg.to_radians(), el.pole_dec_deg.to_radians());
    DVec3::new(dec.cos() * ra.cos(), dec.cos() * ra.sin(), dec.sin())
}

/// Angle du méridien origine W (rad, dans [0 ; 2π)) à `t_tdb_s` secondes depuis J2000 TDB.
pub fn prime_meridian_rad(el: &RotationElements, t_tdb_s: f64) -> f64 {
    let days = t_tdb_s / SECONDS_PER_DAY;
    let w = (el.w0_deg + el.w_rate_deg_per_day * days).rem_euclid(360.0);
    w.to_radians()
}

/// Rotation repère « sphère » -> ICRF à `t_tdb_s`.
pub fn sphere_to_icrf(el: &RotationElements, t_tdb_s: f64) -> DQuat {
    DQuat::from_rotation_z((el.pole_ra_deg + 90.0).to_radians())
        * DQuat::from_rotation_x((90.0 - el.pole_dec_deg).to_radians())
        * DQuat::from_rotation_z(prime_meridian_rad(el, t_tdb_s))
        * DQuat::from_rotation_x(std::f64::consts::FRAC_PI_2)
}

/// Orientation d'un corps ; identité pour les corps sans éléments de rotation.
pub fn body_orientation(id: &str, t_tdb_s: f64) -> DQuat {
    rotation_elements(id).map_or(DQuat::IDENTITY, |el| sphere_to_icrf(&el, t_tdb_s))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_y_axis_maps_to_the_pole() {
        for id in ["sun", "earth", "moon", "mars", "uranus", "pluto"] {
            let el = rotation_elements(id).expect("éléments");
            let pole = sphere_to_icrf(&el, 123_456_789.0) * DVec3::Y;
            assert!((pole - pole_direction(&el)).length() < 1.0e-12, "{id}");
        }
    }

    #[test]
    fn earth_pole_is_icrf_z_and_rotates_once_per_sidereal_day() {
        let el = rotation_elements("earth").expect("terre");
        assert!((pole_direction(&el) - DVec3::Z).length() < 1.0e-12);
        let sidereal_day_s = SECONDS_PER_DAY * 360.0 / 360.9856235;
        let x0 = sphere_to_icrf(&el, 0.0) * DVec3::X;
        let x1 = sphere_to_icrf(&el, sidereal_day_s) * DVec3::X;
        assert!((x0 - x1).length() < 1.0e-9);
    }

    #[test]
    fn ceres_and_vesta_follow_the_iau_2015_elements() {
        // Valeurs de NAIF pck00011.tpc (Archinal et al. 2018) : pôle, W0 et vitesse.
        let ceres = rotation_elements("ceres").expect("cérès");
        assert_eq!(
            (
                ceres.pole_ra_deg,
                ceres.pole_dec_deg,
                ceres.w0_deg,
                ceres.w_rate_deg_per_day
            ),
            (291.418, 66.764, 170.650, 952.1532)
        );
        let vesta = rotation_elements("vesta").expect("vesta");
        assert_eq!(
            (
                vesta.pole_ra_deg,
                vesta.pole_dec_deg,
                vesta.w0_deg,
                vesta.w_rate_deg_per_day
            ),
            (309.031, 42.235, 285.39, 1617.3329428)
        );
        for (el, id) in [(ceres, "ceres"), (vesta, "vesta")] {
            let pole = sphere_to_icrf(&el, 3.0e8) * DVec3::Y;
            assert!((pole - pole_direction(&el)).length() < 1.0e-12, "{id}");
            assert_ne!(body_orientation(id, 0.0), DQuat::IDENTITY, "{id}");
        }
        // Période de rotation : Cérès 9,074 h, Vesta 5,342 h.
        assert!((360.0_f64 / 952.1532 * 24.0 - 9.074).abs() < 1.0e-3);
        assert!((360.0_f64 / 1617.3329428 * 24.0 - 5.342).abs() < 1.0e-3);
    }

    #[test]
    fn bodies_without_elements_stay_unrotated() {
        assert!(rotation_elements("pallas").is_none());
        assert_eq!(body_orientation("pallas", 0.0), DQuat::IDENTITY);
    }
}
