//! Lot 4d d'E1.2 (CA-162, volet CA-60) : les six captures E1.1 de CA-60 (mêmes cadrages que `ca60_shots.rs`, `support/scene.rs`) rendues
//! avec les CORPS DU PRODUIT à T0 (scène `measurements/4d/scenes/ca60_t0.scene` : orientations des axes corrigés du lot 3g, formes
//! aplaties pck00011, matériaux des lunes), comparées aux références versionnées `measurements/r2/*.png`.
//! `#[ignore]` : produit des artefacts dans `PANDORA_4D_OUT` (`<nom>_head.png`, `<nom>_diff_x8.png`, `<nom>_old_new_diff.png`,
//! `stats.txt`) ; ne remplace AUCUNE référence (le re-référencement est une décision de l'owner, CA-162). Lancement :
//! `PANDORA_4D_OUT=measurements/4d/ca60-head cargo nextest run -p pandora-render --locked --run-ignored only --test e12_4d_ca60_head`.

#![allow(clippy::disallowed_methods)]

mod e12_4d_common;
mod support;

use std::fmt::Write as _;

use e12_4d_common::{EARTH, MOON, SATURN, SUN, Scene};
use glam::DVec3;
use pandora_coords::{CameraView, UniversePos};
use pandora_render::frame::RenderFrame;
use support::imgdiff::{PIXEL_STEP, diff};
use support::png_ref::decode_rgba8;
use support::scene::{FOV, SIZE, catalogue_stars, reference, shot_has_stars};
use support::{Harness, pos, t0};

fn write_png(path: &std::path::Path, size: [u32; 2], rgba: &[u8]) {
    let file = std::fs::File::create(path).unwrap_or_else(|e| panic!("{} : {e}", path.display()));
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), size[0], size[1]);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_compression(png::Compression::High);
    enc.write_header()
        .expect("en-tête")
        .write_image_data(rgba)
        .expect("pixels");
}

/// Réduction par 2 (moyenne de 2x2).
fn half(rgba: &[u8]) -> Vec<u8> {
    let (w, h) = (SIZE[0] as usize, SIZE[1] as usize);
    let mut out = vec![255u8; (w / 2) * (h / 2) * 4];
    for y in 0..h / 2 {
        for x in 0..w / 2 {
            for c in 0..3 {
                let at =
                    |dx: usize, dy: usize| u32::from(rgba[((2 * y + dy) * w + 2 * x + dx) * 4 + c]);
                out[(y * (w / 2) + x) * 4 + c] =
                    ((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1)) / 4) as u8;
            }
        }
    }
    out
}

#[test]
#[ignore = "produit les comparaisons CA-60 dans PANDORA_4D_OUT ; ne vérifie rien et ne remplace aucune référence"]
fn e12_4d_ca60_head() {
    let out = std::path::PathBuf::from(
        std::env::var_os("PANDORA_4D_OUT").expect("PANDORA_4D_OUT requis"),
    );
    std::fs::create_dir_all(&out).expect("dossier");
    let refs_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../measurements/r2");
    let scene = Scene::load("ca60_t0");
    let r = reference();
    let bodies = scene.draws();
    let light = scene.light();
    let mut log = String::new();
    // Écart entre les positions du monde du produit à T0 et celles de `support/t0.rs` (Horizons) dont les cadrages CA-60 sont tirés.
    for (name, key, horizons) in [
        ("Soleil", SUN, t0::SUN_M),
        ("Terre", EARTH, t0::EARTH_M),
        ("Lune", MOON, t0::MOON_M),
        ("Saturne", SATURN, t0::SATURN_M),
    ] {
        let d = (scene.position(key) - DVec3::from(horizons)).length();
        writeln!(
            log,
            "écart de position {name} (monde du produit à T0 - support/t0.rs) : {d:.3} m"
        )
        .unwrap();
    }
    let mut h = Harness::new(SIZE, Some(&e12_4d_common::assets()));
    let stars = catalogue_stars();
    let mut stars_on = false;
    for shot in &r.shots {
        let want = shot_has_stars(shot.name);
        if want != stars_on {
            h.graph
                .set_stars(&h.gpu, UniversePos::ORIGIN, if want { &stars } else { &[] });
            stars_on = want;
        }
        let cam =
            CameraView::looking_along(pos(shot.camera), shot.target - shot.camera, shot.up, FOV);
        let img = h
            .render(&RenderFrame {
                camera: cam,
                sun: pos(scene.sun),
                bodies: &bodies,
                points: &[],
                markers: &[],
                radius_scale: 1.0,
                t_tdb_s: scene.t_tdb_s,
                light_time: Some(&light),
            })
            .rgba;
        let bytes = std::fs::read(refs_dir.join(format!("{}.png", shot.name))).expect("référence");
        let old = decode_rgba8(&bytes).expect("PNG").rgba;
        let s = diff(&old, &img);
        let diff8: Vec<u8> = old
            .as_chunks::<4>()
            .0
            .iter()
            .zip(img.as_chunks::<4>().0)
            .flat_map(|(a, b)| {
                [0, 1, 2]
                    .map(|c| a[c].abs_diff(b[c]).saturating_mul(8))
                    .into_iter()
                    .chain([255])
            })
            .collect();
        write_png(&out.join(format!("{}_head.png", shot.name)), SIZE, &img);
        write_png(
            &out.join(format!("{}_diff_x8.png", shot.name)),
            SIZE,
            &diff8,
        );
        // Ancienne | nouvelle | différence x8, chacune à 960x540.
        let (a, b, c) = (half(&old), half(&img), half(&diff8));
        let (w, hh) = (960usize, 540usize);
        let mut sbs = vec![255u8; 3 * w * hh * 4];
        for y in 0..hh {
            for (k, part) in [&a, &b, &c].into_iter().enumerate() {
                sbs[(y * 3 * w + k * w) * 4..(y * 3 * w + (k + 1) * w) * 4]
                    .copy_from_slice(&part[y * w * 4..(y + 1) * w * 4]);
            }
        }
        write_png(
            &out.join(format!("{}_old_new_diff.png", shot.name)),
            [3 * w as u32, hh as u32],
            &sbs,
        );
        writeln!(
            log,
            "{} : MAE {:.4}, p99 {}, frac(> {PIXEL_STEP}) {:.3e}, max {}",
            shot.name, s.mae, s.p99, s.frac_over, s.max
        )
        .unwrap();
        eprintln!("{}", log.lines().last().unwrap());
    }
    std::fs::write(out.join("stats.txt"), log).expect("stats");
}
