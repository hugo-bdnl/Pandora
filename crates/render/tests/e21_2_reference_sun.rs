//! Lot 2 d'E2.1, CA-183 : le Soleil de référence donne la MÊME image qu'avant le lot dans les deux cas qu'aucune capture
//! d'E1.2 ne couvre : disque vu à travers l'atmosphère (tonemapping, bloom) et point lumineux vu à travers les anneaux
//! (exposition). Les valeurs figées ont été relevées une fois sur le code d'avant le lot (commit `35f4537`), avec ce même
//! fichier adapté à l'ancienne API (`sun` au lieu de `lights`).

#![allow(clippy::disallowed_methods)]

mod support;

use glam::{DQuat, DVec3};
use pandora_render::frame::{BodyDraw, MaterialKey, RenderFrame};
use pandora_render::photometry as ph;
use pandora_render::{Emission, LightSource};
use support::{Harness, Rendered, camera, pos};

const SIZE: [u32; 2] = [480, 270];
/// Tolérance : une marche de 8 bits (arrondi d'un autre pilote).
const TOLERANCE: u8 = 1;

fn body(key: u64, center: DVec3, radius_m: f64, q: DQuat, material: &str) -> BodyDraw {
    BodyDraw {
        key,
        position: pos(center),
        radius_m,
        orientation: q,
        material: MaterialKey(material.to_owned()),
        shape: None,
        emission: (material == "sun").then(Emission::sun),
        tint: None,
    }
}

fn render(
    h: &mut Harness,
    eye: DVec3,
    target: DVec3,
    fov_deg: f64,
    bodies: &[BodyDraw],
    sun: DVec3,
) -> Rendered {
    h.render(&RenderFrame {
        camera: camera(eye, target, fov_deg.to_radians()),
        lights: &[LightSource::sun(pos(sun))],
        bodies,
        points: &[],
        markers: &[],
        radius_scale: 1.0,
        t_tdb_s: 0.0,
        light_time: None,
    })
}

/// Soleil derrière le limbe de la Terre, centre du disque à `altitude_m` d'altitude tangente.
fn sun_behind_limb(h: &mut Harness, altitude_m: f64) -> Rendered {
    let b = 6.371e6 + altitude_m;
    let sun = DVec3::new(0.0, b, -ph::AU_M);
    let bodies = [
        body(1, DVec3::ZERO, 6.371e6, DQuat::IDENTITY, "earth"),
        body(2, sun, ph::SUN_RADIUS_M, DQuat::IDENTITY, "sun"),
    ];
    let eye = DVec3::new(0.0, b, 3.0e7);
    render(h, eye, DVec3::new(0.0, b, 0.0), 2.0, &bodies, sun)
}

/// Soleil réduit à un point, vu à travers l'anneau B de Saturne.
fn sun_point_through_rings(h: &mut Harness) -> Rendered {
    let saturn = DVec3::X * 9.5 * ph::AU_M;
    let through = saturn + DVec3::Z * 1.05e8;
    let u = through.normalize();
    let bodies = [
        body(1, saturn, 6.0268e7, DQuat::from_rotation_z(0.5), "saturn"),
        body(2, DVec3::ZERO, ph::SUN_RADIUS_M, DQuat::IDENTITY, "sun"),
    ];
    render(h, through + u * 3.0e8, through, 60.0, &bodies, DVec3::ZERO)
}

fn mean_rgb(image: &Rendered) -> f64 {
    let sum: u64 = image
        .rgba
        .chunks(4)
        .map(|p| u64::from(p[0]) + u64::from(p[1]) + u64::from(p[2]))
        .sum();
    sum as f64 / (3.0 * f64::from(SIZE[0] * SIZE[1]))
}

const PIXELS: [[u32; 2]; 10] = [
    [240, 135],
    [240, 100],
    [240, 170],
    [190, 135],
    [290, 135],
    [240, 60],
    [240, 210],
    [120, 135],
    [380, 60],
    [20, 250],
];

fn check(name: &str, image: &Rendered, mean: f64, expected: &[[u8; 3]; 10]) {
    let got: [[u8; 3]; 10] = PIXELS.map(|[x, y]| {
        let c = image.rgba_at(x, y);
        [c[0], c[1], c[2]]
    });
    println!("{name} : moyenne {:.4}, pixels {got:?}", mean_rgb(image));
    let worst = got
        .iter()
        .zip(expected)
        .flat_map(|(a, b)| (0..3).map(move |c| a[c].abs_diff(b[c])))
        .max()
        .unwrap_or(0);
    println!(
        "{name} : pire écart {worst} niveaux (tolérance {TOLERANCE}), moyenne {:.4} contre {mean:.4} (tolérance 0,05)",
        mean_rgb(image)
    );
    assert!(worst <= TOLERANCE, "{name}");
    assert!((mean_rgb(image) - mean).abs() < 0.05, "{name}");
}

fn harness() -> Option<Harness> {
    let assets = std::env::var_os("PANDORA_E21_ASSETS").map_or_else(
        || std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets"),
        std::path::PathBuf::from,
    );
    if !assets.join("textures/saturn_rings.ktx2").exists() {
        assert!(
            std::env::var_os("PANDORA_REQUIRE_TEXTURES").is_none(),
            "textures absentes"
        );
        eprintln!("assets/textures/*.ktx2 absent (D48) : test ignoré");
        return None;
    }
    Some(Harness::new(SIZE, Some(&assets)))
}

#[test]
fn ca183_the_reference_sun_behind_the_limb_is_the_image_of_before_the_lot() {
    let Some(mut h) = harness() else { return };
    let image = sun_behind_limb(&mut h, 15_000.0);
    check("limbe 15 km", &image, MEAN_15, &PIXELS_15);
    let image = sun_behind_limb(&mut h, 40_000.0);
    check("limbe 40 km", &image, MEAN_40, &PIXELS_40);
}

#[test]
fn ca183_the_reference_sun_point_through_the_rings_keeps_the_exposure_of_before_the_lot() {
    let Some(mut h) = harness() else { return };
    let image = sun_point_through_rings(&mut h);
    check(
        "point à travers les anneaux",
        &image,
        MEAN_RINGS,
        &PIXELS_RINGS,
    );
}

// Valeurs relevées sur le code d'avant le lot.
const MEAN_15: f64 = 37.5253;
const PIXELS_15: [[u8; 3]; 10] = [
    [255, 255, 255],
    [255, 255, 255],
    [80, 80, 78],
    [223, 182, 231],
    [222, 181, 232],
    [65, 65, 64],
    [41, 41, 40],
    [149, 164, 255],
    [15, 15, 15],
    [2, 1, 2],
];
const MEAN_40: f64 = 40.5447;
const PIXELS_40: [[u8; 3]; 10] = [
    [255, 255, 255],
    [254, 254, 254],
    [93, 93, 91],
    [125, 153, 203],
    [124, 152, 202],
    [68, 68, 68],
    [48, 47, 47],
    [54, 72, 105],
    [17, 16, 17],
    [2, 1, 2],
];
const MEAN_RINGS: f64 = 12.7173;
const PIXELS_RINGS: [[u8; 3]; 10] = [
    [255, 255, 255],
    [155, 149, 142],
    [11, 11, 11],
    [5, 5, 5],
    [6, 5, 5],
    [3, 3, 3],
    [2, 2, 2],
    [0, 0, 0],
    [153, 147, 142],
    [0, 0, 0],
];
