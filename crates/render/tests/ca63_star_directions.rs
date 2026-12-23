//! CA-63 / EF-43 (lot R3e) : les 20 étoiles les plus brillantes du catalogue réel sont à 1 px près de leur direction
//! attendue, vues depuis la Terre (centre de la Terre, éphéméride de `data`, T0 = 2026-01-01), 1080p, champ 60°.
//!
//! Mesure sur le GPU réel (adaptateur Vulkan, couches de validation) dans le tampon HDR f32 : centroïde de luminance dans
//! une fenêtre de 9 x 9 pixels autour de la projection f64 de `direction_icrf_at(T0)`. Chaque étoile est visée deux fois :
//! placée entre 300 et 500 px du centre (hors du centre : les 20 dépassent le minimum de 5 exigé par CA-63), puis au centre.
//! `PANDORA_R3_OUT=<dossier>` écrit `stars.csv` (`hip_id,aim,x_px,y_px,expected_x_px,expected_y_px,err_px`).
//!
//! Repère : les tests de rendu placent le monde en ICRF autour de `UniversePos::ORIGIN` ; l'origine des étoiles et la
//! caméra y sont donc exprimées sans l'offset galactique (l'écart de 10^20 m ferait perdre en f64 la position de la
//! Terre ; seul le vecteur Terre -> étoile compte, il est identique).

#![allow(clippy::disallowed_methods)] // D3 concerne la physique ; ces tests construisent des poses et des mesures

mod support;

use std::fmt::Write as _;
use std::path::Path;

use glam::DVec3;
use pandora_coords::{CameraView, UniversePos};
use pandora_data::stars::{StarCatalog, StarRecord};
use pandora_data::{locate_root, sources, stars};
use pandora_render::frame::{RenderFrame, StarDraw};
use pandora_render::photometry::PARSEC_M;
use support::scene::{FOV, SIZE};
use support::t0::{EARTH_M, T0_TDB_S};
use support::{Harness, pos};

const BRIGHTEST: usize = 20;
/// Demi-côté de la fenêtre du centroïde (9 x 9).
const WINDOW_RADIUS: i64 = 4;
const MAX_ERR_PX: f64 = 1.0;
const OFF_CENTRE_PX: (f64, f64) = (300.0, 500.0);

fn load_catalog() -> StarCatalog {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let data_root = locate_root(Some(&root), &root).expect("racine des données");
    let (table, _) = sources::load_sources(&data_root).expect("table des sources");
    stars::load(&data_root, &table).expect("catalogue d'étoiles (data/stars)")
}

/// Même conversion que `app/src/sky.rs::star_draw` (le produit).
fn star_draw(r: &StarRecord) -> StarDraw {
    let f = |v: [f64; 3]| [v[0] as f32, v[1] as f32, v[2] as f32];
    StarDraw {
        direction_epoch_icrf: f(r.direction_icrf_at(stars::STAR_EPOCH_TDB_S)),
        proper_motion_rad_per_yr: f(r.proper_motion_vector_rad_per_yr()),
        distance_pc: (r.distance.metres() / PARSEC_M) as f32,
        v_mag: r.v_mag,
        color_temperature_k: r.color_temperature_k().unwrap_or(f32::NAN),
    }
}

/// Projection f64 d'une direction monde en pixels (origine en haut à gauche, centre de pixel à +0,5).
fn project(cam: &CameraView, direction: DVec3) -> Option<(f64, f64)> {
    let v = cam.orientation.conjugate() * direction.normalize();
    if v.z >= 0.0 {
        return None;
    }
    let (w, h) = (f64::from(SIZE[0]), f64::from(SIZE[1]));
    let tan_y = (cam.fov_y_rad * 0.5).tan();
    let tan_x = tan_y * w / h;
    let (tx, ty) = (v.x / -v.z, v.y / -v.z);
    Some(((tx / tan_x * 0.5 + 0.5) * w, (0.5 - ty / tan_y * 0.5) * h))
}

fn luminance(p: [f32; 4]) -> f64 {
    f64::from(0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2])
}

/// Centroïde de luminance dans la fenêtre autour de `around`.
fn centroid(image: &support::Rendered, around: (f64, f64)) -> Option<(f64, f64)> {
    let (cx, cy) = (around.0.floor() as i64, around.1.floor() as i64);
    let (mut sum, mut sx, mut sy) = (0.0, 0.0, 0.0);
    for y in (cy - WINDOW_RADIUS).max(0)..=(cy + WINDOW_RADIUS).min(i64::from(SIZE[1]) - 1) {
        for x in (cx - WINDOW_RADIUS).max(0)..=(cx + WINDOW_RADIUS).min(i64::from(SIZE[0]) - 1) {
            let l = luminance(image.hdr_at(x as u32, y as u32));
            sum += l;
            sx += l * (x as f64 + 0.5);
            sy += l * (y as f64 + 0.5);
        }
    }
    (sum > 0.0).then(|| (sx / sum, sy / sum))
}

/// Visée qui place `star` à `radius_px` du centre, à l'angle `phi` autour du centre de l'image (`phi` = 0 : à droite,
/// angle croissant vers le haut). `radius_px` = 0 : visée centrée.
fn aim_camera(eye: DVec3, star: DVec3, radius_px: f64, phi: f64) -> CameraView {
    let focal_px = (f64::from(SIZE[1]) / 2.0) / (FOV / 2.0).tan();
    let theta = (radius_px / focal_px).atan();
    // `a` perpendiculaire à l'étoile ; la visée F0 est tournée de `theta` dans le plan (étoile, a), R0 est le côté où
    // tombe l'étoile : `star = cos(theta) F0 + sin(theta) R0`.
    let reference = if star.z.abs() < 0.9 {
        DVec3::Z
    } else {
        DVec3::X
    };
    let a = star.cross(reference).normalize();
    let forward = star * theta.cos() - a * theta.sin();
    let right0 = star * theta.sin() + a * theta.cos();
    let up0 = right0.cross(forward);
    // Roulis : le haut de l'image tourne de `phi`, l'étoile apparaît à l'angle `phi` du centre.
    let up = (right0 * phi.sin() + up0 * phi.cos()).normalize();
    CameraView::looking_along(pos(eye), forward, up, FOV)
}

struct Row {
    hip: u32,
    aim: &'static str,
    got: (f64, f64),
    expected: (f64, f64),
}

impl Row {
    fn err(&self) -> f64 {
        ((self.got.0 - self.expected.0).powi(2) + (self.got.1 - self.expected.1).powi(2)).sqrt()
    }
}

#[test]
fn ca63_twenty_brightest_within_one_pixel_from_earth() {
    let catalog = load_catalog();
    let mut brightest: Vec<&StarRecord> = catalog.iter().collect();
    brightest.sort_by(|a, b| a.v_mag.total_cmp(&b.v_mag));
    brightest.truncate(BRIGHTEST);
    assert_eq!(brightest.len(), BRIGHTEST);

    let all: Vec<StarDraw> = catalog.iter().map(star_draw).collect();
    let mut h = Harness::new(SIZE, None);
    h.graph.set_stars(&h.gpu, UniversePos::ORIGIN, &all);
    let eye = DVec3::from(EARTH_M);
    let errors = pandora_render::validation::snapshot().errors;

    let mut rows = Vec::new();
    let mut off_centre = 0;
    for (i, record) in brightest.iter().enumerate() {
        let u = DVec3::from(record.direction_icrf_at(T0_TDB_S));
        let hip = record.hip_id.unwrap_or(0);
        // Rayon croissant de 300 à 500 px, angle de position réparti sur le cercle sauf près des bords de l'image.
        let radius = OFF_CENTRE_PX.0
            + (OFF_CENTRE_PX.1 - OFF_CENTRE_PX.0) * i as f64 / (BRIGHTEST - 1) as f64;
        let phi = (i as f64 * 47.0).to_radians();
        let aims: [(&'static str, f64, f64); 2] =
            [("off_centre", radius, phi), ("centre", 0.0, 0.0)];
        for (label, r_px, angle) in aims {
            let cam = aim_camera(eye, u, r_px, angle);
            let expected = project(&cam, u).expect("devant la caméra");
            let centre = (f64::from(SIZE[0]) / 2.0, f64::from(SIZE[1]) / 2.0);
            let dist = ((expected.0 - centre.0).powi(2) + (expected.1 - centre.1).powi(2)).sqrt();
            if label == "off_centre" {
                assert!(
                    (OFF_CENTRE_PX.0 - 1.0..=OFF_CENTRE_PX.1 + 1.0).contains(&dist),
                    "HIP {hip} : visée à {dist:.1} px du centre, hors de 300 à 500 px"
                );
                assert!(
                    expected.0 > 8.0
                        && expected.0 < f64::from(SIZE[0]) - 8.0
                        && expected.1 > 8.0
                        && expected.1 < f64::from(SIZE[1]) - 8.0,
                    "HIP {hip} : étoile hors de l'image, {expected:?}"
                );
                off_centre += 1;
            } else {
                assert!(dist < 1.0, "visée centrée à {dist} px");
            }
            let frame = RenderFrame {
                camera: cam,
                lights: &[pandora_render::LightSource::sun(UniversePos::ORIGIN)],
                bodies: &[],
                points: &[],
                markers: &[],
                radius_scale: 1.0,
                t_tdb_s: T0_TDB_S,
                light_time: None,
            };
            let image = h.render(&frame);
            let got = centroid(&image, expected)
                .unwrap_or_else(|| panic!("HIP {hip} ({label}) : aucune lumière dans la fenêtre"));
            rows.push(Row {
                hip,
                aim: label,
                got,
                expected,
            });
        }
    }
    assert_eq!(pandora_render::validation::snapshot().errors, errors);

    let mut csv = String::from("hip_id,aim,x_px,y_px,expected_x_px,expected_y_px,err_px\n");
    let mut worst: f64 = 0.0;
    for row in &rows {
        worst = worst.max(row.err());
        writeln!(
            csv,
            "{},{},{:.4},{:.4},{:.4},{:.4},{:.4}",
            row.hip,
            row.aim,
            row.got.0,
            row.got.1,
            row.expected.0,
            row.expected.1,
            row.err()
        )
        .unwrap();
    }
    if let Some(dir) = std::env::var_os("PANDORA_R3_OUT") {
        std::fs::create_dir_all(&dir).expect("dossier de sortie");
        std::fs::write(Path::new(&dir).join("stars.csv"), &csv).expect("stars.csv");
    }
    eprintln!("{csv}pire écart : {worst:.4} px sur {} mesures", rows.len());
    assert!(
        off_centre >= 5,
        "CA-63 : {off_centre} étoiles hors du centre"
    );
    for row in &rows {
        assert!(
            row.err() <= MAX_ERR_PX,
            "HIP {} ({}) : écart {:.3} px",
            row.hip,
            row.aim,
            row.err()
        );
    }
}
