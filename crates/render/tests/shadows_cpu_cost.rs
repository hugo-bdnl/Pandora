//! Lot 2a, M2 : coût CPU par frame du fil de rendu avec les ombres, à 128, 300 et 1 000 corps TOUS visibles (pire cas : chaque
//! corps est un récepteur, chacun parcourt les 1 000 candidats), comparé à CA-84 (temps CPU actif du fil de rendu, médiane
//! <= 2,0 ms, spec 002). Mesure : `FrameReport::cpu_record_ms` (préparation des passes, dont les ombres, et enregistrement),
//! ombres actives contre coupées, blocs alternés. `#[ignore]` : c'est une mesure.
//! `PANDORA_2A_PERF=<dossier absolu> cargo nextest run -p pandora-render --locked --release --run-ignored only --no-capture shadows_cpu_cost`

#![allow(clippy::disallowed_methods)]

mod support;

use std::fmt::Write as _;

use glam::{DQuat, DVec3};
use pandora_coords::{CameraView, UniversePos};
use pandora_render::frame::{BodyDraw, MaterialKey, RenderFrame};
use support::{Harness, pos};

const FRAMES_PER_STATE: usize = 300;

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

/// `n` corps de 2 à 6 millions de mètres de rayon, à 1e8 à 3e8 m devant la caméra, dans un cône de 25 degrés : tous couvrent
/// plus de 10 pixels (donc sont dessinés, donc sont récepteurs), le Soleil étant à 1 au sur +X.
fn bodies(n: usize) -> Vec<BodyDraw> {
    let mut seed = 0x1234_5678_9ABC_DEF0_u64;
    let mut next = move || {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (seed >> 11) as f64 / (1u64 << 53) as f64
    };
    (0..n)
        .map(|i| {
            let az = std::f64::consts::TAU * next();
            let off = 25f64.to_radians() * next().sqrt();
            let dir = DVec3::new(off.sin() * az.cos(), off.sin() * az.sin(), -off.cos());
            BodyDraw {
                key: i as u64,
                position: pos(dir * (1.0e8 + 2.0e8 * next())),
                radius_m: 2.0e6 + 4.0e6 * next(),
                orientation: DQuat::IDENTITY,
                material: MaterialKey(if i == 0 { "earth" } else { "mars" }.to_owned()),
                shape: None,
                emission: None,
                tint: None,
            }
        })
        .collect()
}

#[test]
#[ignore = "mesure de performance ; voir l'en-tête du fichier"]
fn shadows_cpu_cost() {
    let size = [1920, 1080];
    let mut h = Harness::new(size, None);
    let camera =
        CameraView::looking_along(UniversePos::ORIGIN, -DVec3::Z, DVec3::Y, 60f64.to_radians());
    let sun = pos(DVec3::new(1.495_978_707e11, 0.0, 0.0));
    let mut csv = String::from("bodies,shadows,frames,cpu_record_median_ms,cpu_record_p99_ms\n");
    let mut summary = String::new();
    for n in [128usize, 300, 1000] {
        let list = bodies(n);
        let frame = RenderFrame {
            camera,
            lights: &[pandora_render::LightSource::sun(sun)],
            bodies: &list,
            points: &[],
            markers: &[],
            radius_scale: 1.0,
            t_tdb_s: 0.0,
            light_time: None,
        };
        let mut samples: [Vec<f64>; 2] = [Vec::new(), Vec::new()];
        for round in 0..(2 * FRAMES_PER_STATE / 50 + 2) {
            let on = round % 2 == 0;
            h.graph.settings().set_shadows_enabled(on);
            for k in 0..50 {
                let report = h.submit_only(&frame, 0.0);
                if round >= 2 && k >= 5 {
                    samples[usize::from(!on)].push(report.cpu_record_ms);
                }
            }
        }
        let (mut medians, mut line) = ([0.0; 2], String::new());
        for (k, label) in [(0, "actives"), (1, "coupees")] {
            let mut sorted = samples[k].clone();
            sorted.sort_by(f64::total_cmp);
            medians[k] = median(samples[k].clone());
            writeln!(
                line,
                "{n},{label},{},{:.4},{:.4}",
                sorted.len(),
                medians[k],
                sorted[((sorted.len() - 1) as f64 * 0.99) as usize]
            )
            .unwrap();
        }
        csv += &line;
        writeln!(
            summary,
            "{n} corps visibles : cpu_record médian {:.3} ms (ombres actives) contre {:.3} ms (coupées) : surcoût des ombres {:+.3} ms",
            medians[0],
            medians[1],
            medians[0] - medians[1]
        )
        .unwrap();
    }
    eprintln!("{summary}");
    if let Some(dir) = std::env::var_os("PANDORA_2A_PERF").map(std::path::PathBuf::from) {
        std::fs::create_dir_all(&dir).expect("dossier");
        std::fs::write(dir.join("shadows_cpu_cost.csv"), csv).expect("csv");
        std::fs::write(dir.join("shadows_cpu_cost.txt"), &summary).expect("txt");
    }
}
