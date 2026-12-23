//! Lot 2c d'E1.2, CA-112 étendu (`TOL-78` (c)) : aplatissement au rendu des autres planètes, par `BodyDraw::shape` (aucune table dans
//! le rendu). Capture d'un disque de plus de 500 px de rayon par planète (Jupiter d'abord, puis Uranus, Neptune, Mars et la Terre),
//! pôle vertical puis horizontal ; rayons polaire et équatorial mesurés dans le tampon HDR et comparés aux rayons de pck00011
//! (`docs/physics/constantes.md`, « Formes et rayons ») à ±1 px.
//!
//! La valeur attendue est le demi-angle EXACT de la tangente depuis la caméra, en perspective : pour un ellipsoïde de demi-axes `a`
//! (vers la caméra) et `c` (dans le plan image), `tan(theta) = c / sqrt(D² - a²)` (même méthode que `e12_2b_saturn_shape.rs`).
//!
//! Les rayons de référence (`reference_radius_m`) et les demi-axes de ces constantes sont comparés aux données par
//! `the_test_constants_are_the_data_of_the_simulation`.

#![allow(clippy::disallowed_methods)]

mod support;

use glam::{DQuat, DVec3};
use pandora_render::frame::{BodyDraw, MaterialKey, RenderFrame};
use pandora_render::photometry as ph;
use pandora_render::planet::texture::rgba8_with_mips;
use pandora_render::shape::BodyShape;
use support::{Harness, Rendered, camera, pos};

const SIZE: [u32; 2] = [1280, 1280];
const FOV_Y_RAD: f64 = 0.2;

/// Planète de test : clé de matériau (sans atmosphère : le halo ne fausse pas la silhouette), `horizons_id` des données, pck00011
/// `BODY*_RADII` (équatorial, polaire, m) et rayon des données (m, `bodies.json` / JPL SSD).
struct Planet {
    key: &'static str,
    horizons_id: &'static str,
    equatorial_m: f64,
    polar_m: f64,
    data_radius_m: f64,
}

const JUPITER: Planet = Planet {
    key: "jupiter",
    horizons_id: "599",
    equatorial_m: 71_492.0e3,
    polar_m: 66_854.0e3,
    data_radius_m: 69_911.0e3,
};
const URANUS: Planet = Planet {
    key: "uranus",
    horizons_id: "799",
    equatorial_m: 25_559.0e3,
    polar_m: 24_973.0e3,
    data_radius_m: 25_362.0e3,
};
const NEPTUNE: Planet = Planet {
    key: "neptune",
    horizons_id: "899",
    equatorial_m: 24_764.0e3,
    polar_m: 24_341.0e3,
    data_radius_m: 24_622.0e3,
};
const MARS: Planet = Planet {
    key: "mars",
    horizons_id: "499",
    equatorial_m: 3_396_190.0,
    polar_m: 3_376_200.0,
    data_radius_m: 3_389_500.0,
};
const EARTH: Planet = Planet {
    key: "earth_shape_test",
    horizons_id: "399",
    equatorial_m: 6_378_136.6,
    polar_m: 6_356_751.9,
    data_radius_m: 6_371_008.4,
};

impl Planet {
    /// Distance caméra-centre donnant un rayon équatorial d'environ 600 px.
    fn distance_m(&self) -> f64 {
        10.6 * self.equatorial_m
    }

    fn shape_at(&self, radius_m: f64) -> Option<BodyShape> {
        BodyShape::from_pck(
            self.equatorial_m,
            self.polar_m,
            self.data_radius_m,
            radius_m,
        )
    }
}

fn harness(planet: &Planet) -> Harness {
    let mut h = Harness::new(SIZE, None);
    let albedo = rgba8_with_mips(2, 1, &[200, 200, 200, 255, 200, 200, 200, 255], true).unwrap();
    h.graph
        .register_material(&h.gpu, planet.key, Some(&albedo), None);
    h
}

/// La planète au centre, caméra sur +Z, Soleil derrière la caméra (disque entier éclairé), pôle selon `pole_rotation`. `radius_m` : rayon
/// de la simulation ; `with_shape` : la forme de la simulation est passée (sinon sphère de `radius_m`).
fn render(
    h: &mut Harness,
    planet: &Planet,
    radius_m: f64,
    with_shape: bool,
    pole_rotation: DQuat,
) -> Rendered {
    let body = BodyDraw {
        key: 1,
        position: pos(DVec3::ZERO),
        radius_m,
        orientation: pole_rotation,
        material: MaterialKey(planet.key.to_owned()),
        shape: if with_shape {
            planet.shape_at(radius_m)
        } else {
            None
        },
        emission: None,
        tint: None,
    };
    let bodies = [body];
    let cam = camera(
        DVec3::new(0.0, 0.0, planet.distance_m()),
        DVec3::ZERO,
        FOV_Y_RAD,
    );
    let frame = RenderFrame {
        camera: cam,
        lights: &[pandora_render::LightSource::sun(pos(DVec3::new(
            0.0,
            0.0,
            9.5 * ph::AU_M,
        )))],
        bodies: &bodies,
        points: &[],
        markers: &[],
        radius_scale: 1.0,
        t_tdb_s: 0.0,
        light_time: None,
    };
    h.render(&frame)
}

fn lit(image: &Rendered, x: u32, y: u32) -> bool {
    let p = image.hdr_at(x, y);
    p[0] + p[1] + p[2] > 0.0
}

/// Nombre de pixels éclairés de la ligne centrale (horizontal) ou de la colonne centrale (vertical) : diamètre mesuré, en pixels.
fn extent_px(image: &Rendered, horizontal: bool) -> f64 {
    let [w, h] = image.size;
    let count = if horizontal {
        (0..w).filter(|&x| lit(image, x, h / 2)).count()
    } else {
        (0..h).filter(|&y| lit(image, w / 2, y)).count()
    };
    count as f64
}

/// Rayon attendu en pixels du demi-axe `semi_m` vu perpendiculairement à l'axe de visée, l'autre demi-axe (dans la direction de visée)
/// valant `along_m`, à la distance `distance_m`.
fn expected_radius_px(semi_m: f64, along_m: f64, distance_m: f64) -> f64 {
    let tan_theta = semi_m / (distance_m * distance_m - along_m * along_m).sqrt();
    tan_theta / (FOV_Y_RAD * 0.5).tan() * f64::from(SIZE[1]) * 0.5
}

/// Mesure équatorial et polaire pôle vertical puis horizontal, contre pck00011 à l'échelle `k = radius_m / data_radius_m`.
fn check(planet: &Planet, radius_factor: f64) -> (f64, f64, f64, f64) {
    check_displayed(planet, radius_factor, 1.0)
}

/// Comme `check`, au facteur d'agrandissement `display_scale` (EF-12) : les demi-axes affichés sont `a k s` et `c k s`.
fn check_displayed(
    planet: &Planet,
    radius_factor: f64,
    display_scale: f64,
) -> (f64, f64, f64, f64) {
    let radius_m = planet.data_radius_m * radius_factor;
    let k = radius_factor;
    let (a, c) = (
        planet.equatorial_m * k * display_scale,
        planet.polar_m * k * display_scale,
    );
    // La distance suit l'échelle pour garder un disque de ~600 px.
    let mut h = harness(planet);
    let distance = planet.distance_m() * k * display_scale;
    let expected_eq = expected_radius_px(a, a, distance);
    let expected_polar = expected_radius_px(c, a, distance);
    assert!(
        expected_polar > 500.0,
        "{} : disque d'au moins 500 px : {expected_polar}",
        planet.key
    );
    let measure = |h: &mut Harness, rotation: DQuat, horizontal_is_equatorial: bool| {
        let body = BodyDraw {
            key: 1,
            position: pos(DVec3::ZERO),
            radius_m,
            orientation: rotation,
            material: MaterialKey(planet.key.to_owned()),
            shape: planet.shape_at(radius_m),
            emission: None,
            tint: None,
        };
        let bodies = [body];
        let cam = camera(DVec3::new(0.0, 0.0, distance), DVec3::ZERO, FOV_Y_RAD);
        let frame = RenderFrame {
            camera: cam,
            lights: &[pandora_render::LightSource::sun(pos(DVec3::new(
                0.0,
                0.0,
                9.5 * ph::AU_M,
            )))],
            bodies: &bodies,
            points: &[],
            markers: &[],
            radius_scale: display_scale,
            t_tdb_s: 0.0,
            light_time: None,
        };
        let image = h.render(&frame);
        let (horizontal, vertical) = (
            extent_px(&image, true) / 2.0,
            extent_px(&image, false) / 2.0,
        );
        if horizontal_is_equatorial {
            (horizontal, vertical)
        } else {
            (vertical, horizontal)
        }
    };
    // Pôle vertical (+Y) : équatorial sur la ligne, polaire sur la colonne ; pôle horizontal : l'inverse.
    let (eq_v, polar_v) = measure(&mut h, DQuat::IDENTITY, true);
    let (eq_h, polar_h) = measure(
        &mut h,
        DQuat::from_rotation_z(-std::f64::consts::FRAC_PI_2),
        false,
    );
    println!(
        "{} (x{radius_factor}) : pôle vertical équatorial {eq_v} px (attendu {expected_eq:.2}), polaire {polar_v} px (attendu {expected_polar:.2}) ; pôle horizontal équatorial {eq_h} px, polaire {polar_h} px ; sphère de même volume : {:.2} px",
        planet.key,
        expected_radius_px(planet.data_radius_m * k, planet.data_radius_m * k, distance)
    );
    for (name, measured, expected) in [
        ("équatorial (pôle vertical)", eq_v, expected_eq),
        ("polaire (pôle vertical)", polar_v, expected_polar),
        ("équatorial (pôle horizontal)", eq_h, expected_eq),
        ("polaire (pôle horizontal)", polar_h, expected_polar),
    ] {
        assert!(
            (measured - expected).abs() <= 1.0,
            "{} {name} : {measured} contre {expected:.2}",
            planet.key
        );
    }
    (eq_v, expected_eq, polar_v, expected_polar)
}

#[test]
fn ca112_tol_78_c_jupiter_polar_and_equatorial_radii_match_the_reference_within_one_pixel() {
    let (eq, expected_eq, polar, expected_polar) = check(&JUPITER, 1.0);
    // Jupiter est aplatie de 6,5 % : l'écart au disque sphérique est de dizaines de pixels, pas d'un pixel.
    assert!(
        expected_eq - expected_polar > 30.0,
        "{expected_eq} {expected_polar}"
    );
    assert!(
        eq - polar > 30.0,
        "aplatissement mesuré : {} px",
        eq - polar
    );
}

#[test]
fn ca112_tol_78_c_jupiter_after_a_radius_edit_follows_the_collision_scaling() {
    // Rayon doublé : a k et c k, comme la forme de contact (k = rayon / rayon des données).
    check(&JUPITER, 2.0);
}

#[test]
fn ca112_tol_78_c_jupiter_in_the_enlarged_display_mode_keeps_its_flattening() {
    // EF-12 : mode agrandi x20, la forme est celle de pck00011 agrandie du même facteur (c / a inchangé).
    check_displayed(&JUPITER, 1.0, 20.0);
}

#[test]
fn ca112_tol_78_c_the_other_flattened_planets_match_the_reference_within_one_pixel() {
    for planet in [&URANUS, &NEPTUNE, &MARS, &EARTH] {
        let (eq, _, polar, _) = check(planet, 1.0);
        assert!(eq > polar, "{} : aplati", planet.key);
    }
}

#[test]
fn a_body_without_shape_is_drawn_as_a_sphere_of_its_radius() {
    // Même corps sans `shape` : sphère de rayon `radius_m` (rayon de la simulation), disque rond.
    let mut h = harness(&JUPITER);
    let image = render(
        &mut h,
        &JUPITER,
        JUPITER.data_radius_m,
        false,
        DQuat::IDENTITY,
    );
    let (horizontal, vertical) = (extent_px(&image, true), extent_px(&image, false));
    assert!(
        (horizontal - vertical).abs() <= 1.0,
        "sphère : {horizontal} contre {vertical}"
    );
    let expected = 2.0
        * expected_radius_px(
            JUPITER.data_radius_m,
            JUPITER.data_radius_m,
            JUPITER.distance_m(),
        );
    assert!(
        (horizontal - expected).abs() <= 2.0,
        "{horizontal} contre {expected:.2}"
    );
}

#[test]
fn the_test_constants_are_the_data_of_the_simulation() {
    // Les constantes ci-dessus doivent rester celles des données (`subsystems.json` pour a et c, rayon de la planète pour k = 1).
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let data_root = pandora_data::locate_root(Some(&root), &root).expect("racine des données");
    let data = pandora_data::load(&data_root).expect("données");
    let subs = data.subsystems.as_ref().expect("subsystems.json");
    for planet in [&JUPITER, &URANUS, &NEPTUNE, &MARS, &EARTH] {
        let record = data
            .bodies
            .iter()
            .find(|b| b.horizons_id == planet.horizons_id)
            .unwrap_or_else(|| panic!("{} dans les données", planet.horizons_id));
        assert!(
            (record.radius_m.value_si / planet.data_radius_m - 1.0).abs() < 1e-15,
            "{} : rayon des données {} contre {}",
            planet.key,
            record.radius_m.value_si,
            planet.data_radius_m
        );
        let from_bodies = subs
            .bodies
            .iter()
            .find(|b| b.horizons_id == planet.horizons_id)
            .and_then(|b| b.equatorial_polar_m.as_ref());
        let from_extras = subs
            .extras
            .iter()
            .find(|e| e.horizons_id == planet.horizons_id)
            .and_then(|e| e.equatorial_polar_m.as_ref());
        let (eq, po) = from_bodies.or(from_extras).expect("forme de la planète");
        assert_eq!(
            eq.value_si.to_bits(),
            planet.equatorial_m.to_bits(),
            "{} : a",
            planet.key
        );
        assert_eq!(
            po.value_si.to_bits(),
            planet.polar_m.to_bits(),
            "{} : c",
            planet.key
        );
    }
}
