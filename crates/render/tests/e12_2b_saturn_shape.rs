//! Lot 2b d'E1.2, CA-112 (`TOL-78` (c)) : Saturne aplatie au rendu. Capture d'un disque de plus de 500 px de rayon, rayons polaire
//! et équatorial mesurés dans le tampon HDR et comparés aux rayons de `docs/physics/constantes.md` (« Formes et rayons »,
//! pck00011 : 60 268 / 54 364 km), à ±1 px.
//!
//! La valeur attendue est le demi-angle EXACT de la tangente depuis la caméra, en perspective : pour un ellipsoïde de demi-axes
//! `a` (vers la caméra) et `c` (dans le plan image), `tan(theta) = c / sqrt(D² - a²)`. Le texel est mesuré sur le pixel dont le
//! centre est dans la silhouette, le long de la ligne ou de la colonne qui passe par le centre.

#![allow(clippy::disallowed_methods)]

mod support;

use glam::{DQuat, DVec3};
use pandora_render::frame::{BodyDraw, MaterialKey, RenderFrame};
use pandora_render::photometry as ph;
use pandora_render::planet::texture::rgba8_with_mips;
use support::{Harness, Rendered, camera, pos, saturn_shape};

const SIZE: [u32; 2] = [1280, 1280];
/// pck00011, `BODY699_RADII` (constantes.md, « Formes et rayons »).
const EQUATORIAL_M: f64 = 60_268_000.0;
const POLAR_M: f64 = 54_364_000.0;
const FOV_Y_RAD: f64 = 0.2;
const DISTANCE_M: f64 = 6.4e8;

fn harness() -> Harness {
    let mut h = Harness::new(SIZE, None);
    let albedo = rgba8_with_mips(2, 1, &[200, 200, 200, 255, 200, 200, 200, 255], true).unwrap();
    h.graph
        .register_material(&h.gpu, "saturn", Some(&albedo), None);
    h
}

/// Saturne au centre, caméra sur +Z, Soleil derrière la caméra (disque entier éclairé), pôle selon `pole_rotation`.
fn render(h: &mut Harness, pole_rotation: DQuat) -> Rendered {
    let body = BodyDraw {
        key: 1,
        position: pos(DVec3::ZERO),
        radius_m: 58_232_000.0, // rayon de même volume de `bodies.json` : le rendu en tire les rayons de pck00011
        orientation: pole_rotation,
        material: MaterialKey("saturn".to_owned()),
        shape: saturn_shape(58_232_000.0),
        emission: None,
        tint: None,
    };
    let bodies = [body];
    let cam = camera(DVec3::new(0.0, 0.0, DISTANCE_M), DVec3::ZERO, FOV_Y_RAD);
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

/// Nombre de pixels éclairés de la ligne `y` (horizontal) ou de la colonne `x` (vertical) : diamètre mesuré, en pixels.
fn extent_px(image: &Rendered, horizontal: bool) -> f64 {
    let [w, h] = image.size;
    let count = if horizontal {
        (0..w).filter(|&x| lit(image, x, h / 2)).count()
    } else {
        (0..h).filter(|&y| lit(image, w / 2, y)).count()
    };
    count as f64
}

/// Rayon attendu en pixels du demi-axe `semi_m` vu perpendiculairement à l'axe de visée, l'autre demi-axe (dans la direction de
/// visée) valant `along_m`.
fn expected_radius_px(semi_m: f64, along_m: f64) -> f64 {
    let tan_theta = semi_m / (DISTANCE_M * DISTANCE_M - along_m * along_m).sqrt();
    tan_theta / (FOV_Y_RAD * 0.5).tan() * f64::from(SIZE[1]) * 0.5
}

#[test]
fn ca112_tol_78_c_saturn_polar_and_equatorial_radii_match_the_reference_within_one_pixel() {
    let mut h = harness();
    let expected_eq = expected_radius_px(EQUATORIAL_M, EQUATORIAL_M);
    let expected_polar = expected_radius_px(POLAR_M, EQUATORIAL_M);
    assert!(
        expected_polar > 500.0,
        "disque d'au moins 500 px : {expected_polar}"
    );
    // Pôle vertical (+Y) : le rayon polaire est lu sur la colonne, l'équatorial sur la ligne.
    let image = render(&mut h, DQuat::IDENTITY);
    let (eq, polar) = (
        extent_px(&image, true) / 2.0,
        extent_px(&image, false) / 2.0,
    );
    println!(
        "pôle vertical : équatorial {eq} px (attendu {expected_eq:.2}), polaire {polar} px (attendu {expected_polar:.2})"
    );
    assert!(
        (eq - expected_eq).abs() <= 1.0,
        "équatorial {eq} contre {expected_eq}"
    );
    assert!(
        (polar - expected_polar).abs() <= 1.0,
        "polaire {polar} contre {expected_polar}"
    );
    // Pôle horizontal (+X) : les rôles s'échangent (l'aplatissement suit l'orientation du corps, pas l'écran).
    let image = render(&mut h, DQuat::from_rotation_z(-std::f64::consts::FRAC_PI_2));
    let (polar, eq) = (
        extent_px(&image, true) / 2.0,
        extent_px(&image, false) / 2.0,
    );
    println!("pôle horizontal : polaire {polar} px, équatorial {eq} px");
    assert!(
        (eq - expected_eq).abs() <= 1.0,
        "équatorial {eq} contre {expected_eq}"
    );
    assert!(
        (polar - expected_polar).abs() <= 1.0,
        "polaire {polar} contre {expected_polar}"
    );
}

#[test]
fn the_texture_latitude_is_planetocentric_on_the_flattened_body() {
    // Un repère de latitude planétocentrique 44,91 degrés (rangée 256 de 1 024, v de 0,25 à 0,251) est tracé sur une texture sombre.
    // L'ellipsoïde est vu de côté (pôle vertical) : le repère doit tomber sur la rangée de pixels de ce point de la surface. La
    // latitude réduite (asin(y / c)) le placerait ~2,9 degrés plus bas, soit ~19 px (rangée 230 mesurée contre 211).
    let (w, h_tex) = (4u32, 1024u32);
    let mut pixels = Vec::new();
    for row in 0..h_tex {
        for _ in 0..w {
            let v = if row == 256 { 255 } else { 20 };
            pixels.extend_from_slice(&[v, v, v, 255]);
        }
    }
    let albedo = rgba8_with_mips(w, h_tex, &pixels, true).unwrap();
    let mut h = Harness::new(SIZE, None);
    h.graph
        .register_material(&h.gpu, "saturn", Some(&albedo), None);
    let image = render(&mut h, DQuat::IDENTITY);
    let lat = (0.5 - (256.5 / 1024.0)) * 180.0_f64; // centre de la rangée, degrés
    let phi = lat.to_radians();
    let r = 1.0 / ((phi.cos() / EQUATORIAL_M).powi(2) + (phi.sin() / POLAR_M).powi(2)).sqrt();
    let (toward, up) = (r * phi.cos(), r * phi.sin());
    // Point du méridien tourné vers la caméra, projeté en perspective.
    let y_up_px = up / (DISTANCE_M - toward) / (FOV_Y_RAD * 0.5).tan() * f64::from(SIZE[1]) * 0.5;
    let expected_row = f64::from(SIZE[1]) * 0.5 - y_up_px;
    let column = SIZE[0] / 2;
    let (mut best, mut best_l) = (0u32, 0.0_f32);
    for y in 0..SIZE[1] / 2 {
        let p = image.hdr_at(column, y);
        let l = p[0] + p[1] + p[2];
        if l > best_l {
            (best, best_l) = (y, l);
        }
    }
    println!("repère de latitude {lat:.2} deg : rangée {best}, attendue {expected_row:.1}");
    assert!(
        (f64::from(best) - expected_row).abs() <= 2.0,
        "rangée {best} contre {expected_row:.1}"
    );
}

#[test]
fn the_saturn_shape_constants_are_the_data_of_the_simulation() {
    // Les constantes de `support::saturn_shape` doivent rester celles des données : rayon de Saturne (`horizons_id` 699 du jeu
    // fusionné, `bodies.json`) pour k = 1, `a` et `c` de `subsystems.json` (pck00011).
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let data_root = pandora_data::locate_root(Some(&root), &root).expect("racine des données");
    let data = pandora_data::load(&data_root).expect("données");
    let saturn = data
        .bodies
        .iter()
        .find(|b| b.horizons_id == "699")
        .expect("Saturne dans les données");
    assert_eq!(
        saturn.radius_m.value_si.to_bits(),
        58_232_000.0_f64.to_bits()
    );
    let shape = data
        .subsystems
        .as_ref()
        .and_then(|s| s.bodies.iter().find(|b| b.horizons_id == "699"))
        .and_then(|b| b.equatorial_polar_m.as_ref())
        .expect("forme de Saturne");
    assert_eq!(shape.0.value_si.to_bits(), EQUATORIAL_M.to_bits());
    assert_eq!(shape.1.value_si.to_bits(), POLAR_M.to_bits());
}
