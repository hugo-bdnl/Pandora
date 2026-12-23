//! R3c : coût GPU de la passe `stars` avec 5 x 10^5 étoiles synthétiques (ADR-0026, `plan-r3.md` § 2.4 et § 6).
//!
//! `#[ignore]` : c'est une mesure, pas une vérification. Lancement (profil optimisé, GPU exclusif) :
//! `cargo nextest run -p pandora-render --locked --release --run-ignored only --no-capture r3_stars_pass_cost`
//! (`PANDORA_R3_PERF_S` : durée mesurée en s, défaut 10 ; `PANDORA_R3_PERF_CUT` : coupe à V <= valeur, ex. 9 ;
//! `PANDORA_R3_PERF_DIM` : décalage de magnitude de diagnostic).
//! Deux ciels : répartition uniforme, puis 70 % des étoiles à moins de 12 degrés d'un grand cercle (pire cas de densité
//! du plan galactique) et caméra dans ce plan. Magnitudes : comptage cumulé ~ 10^(0,46 V), comme le catalogue
//! (6,7e3 étoiles à V <= 6, 4,8e5 à G <= 10).

#![allow(clippy::disallowed_methods)] // mesure hors du chemin déterministe

mod support;

use std::time::Instant;

use glam::DVec3;
use pandora_coords::UniversePos;
use pandora_render::frame::{RenderFrame, StarDraw};
use pandora_render::frame_graph::PASS_NAMES;
use pandora_render::stars::propagation::STAR_EPOCH_TDB_S;
use support::Harness;

const STARS: usize = 500_000;
const SIZE: [u32; 2] = [1920, 1080];
const FOV_Y: f64 = std::f64::consts::FRAC_PI_3;
const WARMUP_S: f64 = 2.0;

struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

fn synthetic_sky(plane_fraction: f64) -> Vec<StarDraw> {
    let mut rng = Lcg(0x5EED_2016);
    let slope = 0.46 * std::f64::consts::LN_10;
    let (v_min, v_max) = (-1.4_f64, 10.0_f64);
    let span = (slope * (v_max - v_min)).exp() - 1.0;
    let mut stars: Vec<StarDraw> = (0..STARS)
        .map(|_| {
            let v = v_min + (1.0 + rng.next() * span).ln() / slope;
            let direction = if rng.next() < plane_fraction {
                // Grand cercle (plan z = 0) épaissi de +-12 degrés de latitude.
                let (lon, lat) = (
                    rng.next() * std::f64::consts::TAU,
                    (rng.next() * 2.0 - 1.0) * 12f64.to_radians(),
                );
                DVec3::new(lat.cos() * lon.cos(), lat.cos() * lon.sin(), lat.sin())
            } else {
                let z = rng.next() * 2.0 - 1.0;
                let lon = rng.next() * std::f64::consts::TAU;
                let r = (1.0 - z * z).sqrt();
                DVec3::new(r * lon.cos(), r * lon.sin(), z)
            };
            let t_k = 3_000.0 + rng.next() * 9_000.0;
            StarDraw {
                direction_epoch_icrf: direction.as_vec3().to_array(),
                proper_motion_rad_per_yr: [0.0; 3],
                distance_pc: (50.0 + rng.next() * 950.0) as f32,
                v_mag: v as f32,
                color_temperature_k: t_k as f32,
            }
        })
        .collect();
    stars.sort_by(|a, b| a.v_mag.total_cmp(&b.v_mag));
    stars
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    sorted[((sorted.len() - 1) as f64 * p).round() as usize]
}

fn measure(h: &mut Harness, forward: DVec3, seconds: f64) -> (f64, f64, usize) {
    let stars_index = PASS_NAMES
        .iter()
        .position(|n| *n == "stars")
        .expect("passe stars");
    let mut samples = std::collections::HashMap::new();
    let started = Instant::now();
    let mut index = 0u64;
    loop {
        let t = started.elapsed().as_secs_f64();
        if t >= WARMUP_S + seconds {
            break;
        }
        // Léger balayage de la visée : aucune image identique à la précédente.
        let sway = glam::DQuat::from_axis_angle(DVec3::Z, (0.5 * t).to_radians());
        let cam = pandora_coords::CameraView::looking_along(
            UniversePos::ORIGIN,
            sway * forward,
            DVec3::Z,
            FOV_Y,
        );
        let frame = RenderFrame {
            camera: cam,
            lights: &[pandora_render::LightSource::sun(UniversePos::ORIGIN)],
            bodies: &[],
            points: &[],
            markers: &[],
            radius_scale: 1.0,
            t_tdb_s: STAR_EPOCH_TDB_S + t * 3.15576e7, // 1 an par seconde
            light_time: None,
        };
        let report = h.submit_only(&frame, t);
        for s in report.gpu_samples {
            samples.insert(s.frame, (t, s));
        }
        index += 1;
    }
    for s in h.graph.drain_gpu_samples(&h.gpu) {
        samples.insert(s.frame, (f64::INFINITY, s));
    }
    let mut stars_ms: Vec<f64> = samples
        .values()
        .filter(|(t, _)| *t >= WARMUP_S)
        .map(|(_, s)| s.pass_ms[stars_index])
        .collect();
    stars_ms.sort_by(f64::total_cmp);
    assert!(
        stars_ms.len() > 50,
        "trop peu d'échantillons GPU : {}",
        stars_ms.len()
    );
    let _ = index;
    (
        percentile(&stars_ms, 0.5),
        percentile(&stars_ms, 0.99),
        stars_ms.len(),
    )
}

#[test]
#[ignore = "mesure de performance (GPU exclusif) ; voir l'en-tête du fichier"]
fn r3_stars_pass_cost() {
    let seconds: f64 = std::env::var("PANDORA_R3_PERF_S")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(10.0);
    let cut: Option<f32> = std::env::var("PANDORA_R3_PERF_CUT")
        .ok()
        .and_then(|s| s.parse().ok());
    let mut h = Harness::new(SIZE, None);
    let info = h.gpu.adapter.get_info();
    eprintln!(
        "adaptateur : {} ({:?}), profil {}",
        info.name,
        info.backend,
        if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        }
    );
    for (name, fraction, forward) in [
        ("uniforme", 0.0, DVec3::X),
        ("plan galactique", 0.7, DVec3::Y),
    ] {
        let mut stars = synthetic_sky(fraction);
        if let Some(limit) = cut {
            stars.retain(|s| s.v_mag <= limit);
        }
        // Diagnostic : `PANDORA_R3_PERF_DIM` ajoute une constante aux magnitudes (+10 : toutes les étoiles sont rejetées
        // par le sommet, ce qui isole le coût des sommets et des primitives).
        if let Some(dim) = std::env::var("PANDORA_R3_PERF_DIM")
            .ok()
            .and_then(|s| s.parse::<f32>().ok())
        {
            for star in &mut stars {
                star.v_mag += dim;
            }
        }
        h.graph.set_stars(&h.gpu, UniversePos::ORIGIN, &stars);
        let (median, p99, n) = measure(&mut h, forward, seconds);
        eprintln!(
            "gpu_stars_ms ({name}, {} étoiles, {n} images) : médiane {median:.4} ms, p99 {p99:.4} ms (budget 0,30 ms)",
            stars.len()
        );
    }
}
