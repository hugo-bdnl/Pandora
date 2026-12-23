//! R3e : coût GPU de la passe `stars` avec le VRAI catalogue (`data/stars/`, D79 : catalogue complet), 1080p, champ 60°
//! (`plan-r3.md` § 6 point 1). `#[ignore]` : c'est une mesure, pas une vérification. Lancement (GPU exclusif) :
//! `cargo nextest run -p pandora-render --locked --release --run-ignored only --no-capture r3_real_sky_pass_cost`
//! (`PANDORA_R3_PERF_S` : durée mesurée en s par ciel, défaut 10 ; `PANDORA_R3_PERF_PACE_MS` : pause entre images, pour mesurer
//! avec un GPU à moitié occupé comme dans le produit, où l'horloge du GPU descend). Trois ciels : le pôle galactique nord (peu dense), la
//! visée vers le centre galactique (plan de la Galaxie, pire cas de densité) et l'anticentre.
//! Images soumises en continu, sans présentation (pas de synchronisation verticale : coût GPU pur de la passe).

#![allow(clippy::disallowed_methods)] // mesure hors du chemin déterministe

mod support;

use std::time::Instant;

use glam::{DQuat, DVec3};
use pandora_coords::{CameraView, UniversePos};
use pandora_render::frame::RenderFrame;
use pandora_render::frame_graph::PASS_NAMES;
use support::scene::{FOV, SIZE, catalogue_stars, sgr_a_direction};
use support::{Harness, t0};

const WARMUP_S: f64 = 2.0;
/// Critère D79 / D81 : médiane de `gpu_stars_ms` (ms), mesurée au harnais à fréquence GPU pleine.
const D81_STARS_MEDIAN_MAX_MS: f64 = 0.6;
/// Pôle galactique nord en ICRS : α = 192,85948°, δ = +27,12825° (Hipparcos, ESA 1997, vol. 1, § 1.5.3).
const GALACTIC_NORTH_ALPHA_DEG: f64 = 192.859_48;
const GALACTIC_NORTH_DELTA_DEG: f64 = 27.128_25;

fn percentile(sorted: &[f64], p: f64) -> f64 {
    sorted[((sorted.len() - 1) as f64 * p).round() as usize]
}

#[test]
#[ignore = "mesure de performance (GPU exclusif) ; voir l'en-tête du fichier"]
fn r3_real_sky_pass_cost() {
    let seconds: f64 = std::env::var("PANDORA_R3_PERF_S")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(10.0);
    let pace_ms: u64 = std::env::var("PANDORA_R3_PERF_PACE_MS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let stars = catalogue_stars();
    let mut h = Harness::new(SIZE, None);
    let info = h.gpu.adapter.get_info();
    eprintln!(
        "adaptateur : {} ({:?}), profil {}, {} étoiles",
        info.name,
        info.backend,
        if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        },
        stars.len()
    );
    h.graph.set_stars(&h.gpu, UniversePos::ORIGIN, &stars);
    let stars_index = PASS_NAMES.iter().position(|n| *n == "stars").unwrap();
    let (a, d) = (
        GALACTIC_NORTH_ALPHA_DEG.to_radians(),
        GALACTIC_NORTH_DELTA_DEG.to_radians(),
    );
    let north = DVec3::new(d.cos() * a.cos(), d.cos() * a.sin(), d.sin());
    let centre = sgr_a_direction();
    for (name, forward) in [
        ("pôle galactique nord", north),
        ("centre galactique (plan)", centre),
        ("anticentre (plan)", -centre),
    ] {
        let up = if forward.z.abs() < 0.9 {
            DVec3::Z
        } else {
            DVec3::X
        };
        let mut samples = std::collections::HashMap::new();
        let started = Instant::now();
        loop {
            let t = started.elapsed().as_secs_f64();
            if t >= WARMUP_S + seconds {
                break;
            }
            let sway = DQuat::from_axis_angle(up, (0.5 * t).to_radians());
            let cam = CameraView::looking_along(UniversePos::ORIGIN, sway * forward, up, FOV);
            let frame = RenderFrame {
                camera: cam,
                lights: &[pandora_render::LightSource::sun(UniversePos::ORIGIN)],
                bodies: &[],
                points: &[],
                markers: &[],
                radius_scale: 1.0,
                t_tdb_s: t0::T0_TDB_S + t * 3.15576e7, // 1 an par seconde
                light_time: None,
            };
            if pace_ms > 0 {
                std::thread::sleep(std::time::Duration::from_millis(pace_ms));
            }
            for s in h.submit_only(&frame, t).gpu_samples {
                samples.insert(s.frame, (t, s));
            }
        }
        for s in h.graph.drain_gpu_samples(&h.gpu) {
            samples.insert(s.frame, (f64::INFINITY, s));
        }
        let mut ms: Vec<f64> = samples
            .values()
            .filter(|(t, _)| *t >= WARMUP_S)
            .map(|(_, s)| s.pass_ms[stars_index])
            .collect();
        ms.sort_by(f64::total_cmp);
        assert!(ms.len() > 50, "trop peu d'échantillons GPU : {}", ms.len());
        eprintln!(
            "gpu_stars_ms ({name}, pause {pace_ms} ms, {} étoiles, {} images) : médiane {:.4} ms, p99 {:.4} ms (critère D79 : médiane <= 0,6 ms)",
            stars.len(),
            ms.len(),
            percentile(&ms, 0.5),
            percentile(&ms, 0.99)
        );
        // D81 : vérification au harnais, GPU à fréquence pleine (images soumises en continu, sans pause), profil release.
        if pace_ms == 0 && !cfg!(debug_assertions) {
            let median = percentile(&ms, 0.5);
            assert!(
                median <= D81_STARS_MEDIAN_MAX_MS,
                "D81 : gpu_stars_ms médiane {median:.4} ms ({name}) > {D81_STARS_MEDIAN_MAX_MS} ms"
            );
        }
    }
}
