//! Lot 4d d'E1.2 (CA-123) : géométrie des cinq cadrages vérifiée sans GPU, sur les scènes du monde du produit (`measurements/4d/scenes`)
//! contre `docs/physics/ombres-eclipses.md` § 4 et § 4.1 (références NASA GSFC, Horizons, Tholen et al. 1987).
//!
//! | Test | Invariant |
//! |---|---|
//! | `the_scenes_are_at_the_dates_of_the_captures` | instant TDB et UTC de chaque scène |
//! | `a_the_umbra_axis_hits_the_earth_where_nasa_puts_the_greatest_eclipse` | point de l'axe : 65°13′N 25°13′O à 0,3° près ; caméra écartée de 5 à 15° |
//! | `b_the_moon_is_inside_the_umbra_and_the_centre_is_north_east` | Lune dans l'ombre (axe à moins de 0,8° de la Lune vue de la Terre), centre de l'ombre à 30° ± 8° à l'est du nord |
//! | `c_io_shadow_axis_matches_the_reference_offset` | axe de l'ombre d'Io à 0,148 R_eq ± 0,02 du centre de Jupiter ; latitude -7° ± 1,5° |
//! | `d_the_ring_shadow_is_north_only_and_the_camera_is_far_enough_south` | Soleil à -6,29° ± 0,05° ; caméra à -20° au moins ; ombre des anneaux au nord seulement |
//! | `e_charon_shadow_axis_is_58_km_from_the_centre_of_pluto` | axe à 58 km ± 20 km ; caméra à 10 à 20° du Soleil |
//! | `e_charon_looks_about_0_6_pluto_radius_and_both_discs_are_clear` | rayon apparent de Charon ~0,6 R_P ; disques entiers, disjoints |

#![allow(clippy::disallowed_methods)]

mod e12_4d_common;
mod support;

use e12_4d_common::framings::{self, solar_umbra_point};
use e12_4d_common::{
    CHARON, EARTH, IO, JUPITER, MOON, PLUTO, Scene, angle_deg, lat_lon_deg, ray_body, unit,
};
use pandora_render::markers::project_to_px;
use support::pos;
use support::scene::SIZE;

/// 2026-08-12 17:47:05 TDB ; 2026-03-03 11:34:52 ; 2026-01-13 04:19 ; 2026-07-01 00:00 ; 1988-01-07 01:20 (secondes depuis J2000).
const INSTANTS: [(&str, f64, &str); 5] = [
    ("a_solar_eclipse", 839_828_825.0, "2026-08-12T17:45:55.8"),
    ("b_lunar_eclipse", 825_809_692.0, "2026-03-03T11:33:42.8"),
    ("c_io_shadow", 821_549_940.0, "2026-01-13T04:17:50.8"),
    ("d_saturn_rings", 836_136_000.0, "2026-06-30T23:58:50.8"),
    ("e_charon_shadow", -378_211_200.0, "1988-01-07T01:19:03.8"),
];

#[test]
fn the_scenes_are_at_the_dates_of_the_captures() {
    for (id, t, utc) in INSTANTS {
        let scene = Scene::load(id);
        assert_eq!(scene.t_tdb_s, t, "{id}");
        assert!(
            scene.utc.starts_with(utc),
            "{id} : UTC {} attendu {utc}",
            scene.utc
        );
        assert_eq!(scene.bodies.len(), 26, "{id} : 26 corps du produit");
    }
}

#[test]
fn a_the_umbra_axis_hits_the_earth_where_nasa_puts_the_greatest_eclipse() {
    let scene = Scene::load("a_solar_eclipse");
    let earth = scene.body(EARTH);
    let spot = solar_umbra_point(&scene).expect("tache");
    let [lat, lon] = lat_lon_deg(earth, spot);
    // NASA GSFC : 65°13′N, 25°13′O.
    assert!((lat - (65.0 + 13.0 / 60.0)).abs() < 0.3, "latitude {lat}");
    assert!(
        (lon - (-(25.0 + 13.0 / 60.0))).abs() < 0.3,
        "longitude {lon}"
    );
    let f = framings::framing("a_solar_eclipse", &scene);
    let tilt = angle_deg(f.eye - earth.position, scene.sun - earth.position);
    assert!(
        (5.0..=15.0).contains(&tilt),
        "écart à la ligne Soleil-Terre {tilt}°"
    );
}

#[test]
fn b_the_moon_is_inside_the_umbra_and_the_centre_is_north_east() {
    let scene = Scene::load("b_lunar_eclipse");
    let moon = scene.body(MOON);
    let sun = scene.retarded_sun(MOON);
    let earth_r = scene.retarded(MOON, EARTH);
    let axis = unit(earth_r - sun);
    let rel = moon.position - earth_r;
    let off = (rel - axis * rel.dot(axis)).length();
    // Rayon de l'ombre à la Lune : 0,6983° vu de la Terre (règle de Danjon, NASA) ; la Lune (0,26° de rayon) est entière dedans.
    let umbra_m = rel.length() * 0.6983_f64.to_radians().tan();
    assert!(
        off + moon.radius_m < umbra_m,
        "Lune non entière dans l'ombre : {off} m, rayon de l'ombre {umbra_m} m"
    );
    // Le nord céleste (haut de l'image) : pôle de la Terre ; est à gauche.
    let f = framings::framing("b_lunar_eclipse", &scene);
    let fwd = unit(f.target - f.eye);
    let right = unit(fwd.cross(f.up));
    let up = right.cross(fwd);
    let d = (earth_r + axis * rel.dot(axis)) - moon.position;
    let angle = (-d.dot(right)).atan2(d.dot(up)).to_degrees();
    assert!(
        (angle - 30.0).abs() < 8.0,
        "direction du centre de l'ombre {angle}° à l'est du nord"
    );
}

#[test]
fn c_io_shadow_axis_matches_the_reference_offset() {
    let scene = Scene::load("c_io_shadow");
    let jup = scene.body(JUPITER);
    let r_eq = jup.shape.expect("Jupiter aplatie").equatorial_m;
    let sun = scene.retarded_sun(JUPITER);
    let io = scene.retarded(JUPITER, IO);
    let u = unit(io - sun);
    let to_c = jup.position - io;
    let miss = (to_c - u * to_c.dot(u)).length() / r_eq;
    assert!(
        (miss - 0.148).abs() < 0.02,
        "axe à {miss} R_eq du centre (référence 0,148)"
    );
    let hit = ray_body(jup, io, u).expect("l'axe touche Jupiter");
    let [lat, _] = lat_lon_deg(jup, hit);
    assert!((lat + 7.0).abs() < 1.5, "latitude de l'ombre {lat}°");
}

#[test]
fn d_the_ring_shadow_is_north_only_and_the_camera_is_far_enough_south() {
    let scene = Scene::load("d_saturn_rings");
    let sat = scene.body(e12_4d_common::SATURN);
    let n = sat.orientation * glam::DVec3::Y;
    let s = unit(scene.retarded_sun(e12_4d_common::SATURN) - sat.position);
    let elevation = s.dot(n).asin().to_degrees();
    assert!(
        (elevation + 6.29).abs() < 0.05,
        "Soleil à {elevation}° du plan des anneaux"
    );
    let f = framings::framing("d_saturn_rings", &scene);
    let cam_el = unit(f.eye - sat.position).dot(n).asin().to_degrees();
    assert!(
        cam_el <= -20.0,
        "caméra à {cam_el}° du plan des anneaux (20° au sud au moins)"
    );
    let phase = angle_deg(f.eye - sat.position, scene.sun - sat.position);
    assert!((phase - 60.0).abs() < 2.0, "angle de phase {phase}°");
    // Ombre des anneaux sur le globe, méridien subsolaire : le rayon vers le Soleil ne traverse les anneaux que depuis le nord.
    let sub = e12_4d_common::perp(n, s);
    let (a, c) = sat
        .shape
        .map(|sh| (sh.equatorial_m, sh.equatorial_m * sh.polar_ratio))
        .expect("Saturne aplatie");
    let (mut north, mut south) = (0, 0);
    for i in -900..=900 {
        let lat = f64::from(i) * 0.1_f64;
        let p =
            sat.position + sub * (lat.to_radians().cos() * a) + n * (lat.to_radians().sin() * c);
        let h = (p - sat.position).dot(n);
        let t = -h / s.dot(n);
        if t <= 0.0 {
            continue;
        }
        let r = (p + s * t - sat.position).length();
        if (92_000.0e3..=136_775.0e3).contains(&r) {
            if lat >= 0.0 { north += 1 } else { south += 1 }
        }
    }
    assert!(
        north > 0 && south == 0,
        "ombre de B et A : {north} points au nord, {south} au sud"
    );
}

#[test]
fn e_charon_shadow_axis_is_58_km_from_the_centre_of_pluto() {
    let scene = Scene::load("e_charon_shadow");
    let pluto = scene.body(PLUTO);
    let sun = scene.retarded_sun(PLUTO);
    let ch = scene.retarded(PLUTO, CHARON);
    let u = unit(ch - sun);
    let to_p = pluto.position - ch;
    let miss_km = (to_p - u * to_p.dot(u)).length() / 1.0e3;
    assert!(
        (miss_km - 58.0).abs() < 20.0,
        "axe à {miss_km} km (astrophysicist : 58 km)"
    );
    let f = framings::framing("e_charon_shadow", &scene);
    let az = angle_deg(
        f.eye - scene.position(CHARON).lerp(pluto.position, 0.6),
        scene.sun - pluto.position,
    );
    assert!((10.0..=20.0).contains(&az), "caméra à {az}° du Soleil");
}

/// § 4.1 (e) : Charon de rayon APPARENT ~0,6 rayon de Pluton (le rapport physique est 0,51 ; la proximité de la caméra le grossit),
/// les deux corps entiers dans l'image et Charon hors du disque de Pluton (ombre non masquée).
#[test]
fn e_charon_looks_about_0_6_pluto_radius_and_both_discs_are_clear() {
    let scene = Scene::load("e_charon_shadow");
    let f = framings::framing("e_charon_shadow", &scene);
    let cam = f.camera();
    let half_height_px = f64::from(SIZE[1]) * 0.5;
    let px_per_tan = half_height_px / (f.fov_deg.to_radians() * 0.5).tan();
    let disc = |key: u64| {
        let b = scene.body(key);
        let angle = (b.radius_m / (b.position - f.eye).length()).asin();
        let c = project_to_px(&cam, pos(b.position), SIZE).expect("devant la caméra");
        (
            angle,
            [f64::from(c[0]), f64::from(c[1])],
            angle.tan() * px_per_tan,
        )
    };
    let (pluto, charon) = (disc(PLUTO), disc(CHARON));
    let ratio = charon.0 / pluto.0;
    assert!(
        (0.57..=0.66).contains(&ratio),
        "rapport apparent Charon / Pluton {ratio:.3} (§ 4.1 : ~0,6)"
    );
    for (_, c, r) in [pluto, charon] {
        for (k, size) in SIZE.iter().enumerate() {
            assert!(
                c[k] - r > 0.0 && c[k] + r < f64::from(*size),
                "disque coupé : centre {c:?}, rayon {r:.0} px"
            );
        }
    }
    let gap = (pluto.1[0] - charon.1[0]).hypot(pluto.1[1] - charon.1[1]) - pluto.2 - charon.2;
    assert!(
        gap > 0.0,
        "Charon recouvre le disque de Pluton : {gap:.0} px"
    );
    assert!(
        pluto.2 > 95.0 && pluto.2 < 130.0,
        "taille de Pluton à l'écran : rayon {:.0} px",
        pluto.2
    );
    assert!(
        f.computed.iter().any(|l| l.contains(&format!(
            "rapport APPARENT des rayons Charon / Pluton : {ratio:.3}"
        ))),
        "rapport apparent absent de framing.txt : {:?}",
        f.computed
    );
}
