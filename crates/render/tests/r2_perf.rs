//! Mesure de performance du lot R2 : la frame complète (planètes, atmosphère, étoiles, exposition, bloom, tonemap) à
//! 1920x1080, sans relecture, sur une des six poses de référence (défaut : la capture 1, limbe à 400 km, le cas le plus
//! coûteux de l'atmosphère). Écrit `frames.csv` et `run.json` au format du harnais (`tools/README.md`, « Formats lus par
//! le harnais ») dans le dossier `PANDORA_R2_PERF`.
//!
//! `#[ignore]` : c'est une mesure, pas une vérification. Lancement :
//! `PANDORA_R2_PERF=measurements/r2/perf/limb400 cargo nextest run -p pandora-render --locked --run-ignored only r2_limb_perf`
//! (variables facultatives : `PANDORA_R2_PERF_SHOT` = 1..6, `PANDORA_R2_PERF_S` = durée mesurée en s, défaut 20 ;
//! la chauffe de 3 s n'est pas retirée du fichier, `warmupS` du `run.json` la désigne au harnais).
//! Aucun autre processus GPU ne doit tourner pendant la mesure.

#![allow(clippy::disallowed_methods)] // mesure hors du chemin déterministe

mod support;

use std::fmt::Write as _;
use std::time::Instant;

use pandora_coords::CameraView;
use pandora_render::frame::RenderFrame;
use pandora_render::frame_graph::PASS_NAMES;
use support::scene::{FOV, SIZE, reference};
use support::{Harness, pos};

const WARMUP_S: f64 = 3.0;

fn assets() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets")
}

#[test]
#[ignore = "mesure de performance (GPU exclusif) ; voir l'en-tête du fichier"]
fn r2_limb_perf() {
    let dir = std::path::PathBuf::from(
        std::env::var_os("PANDORA_R2_PERF").expect("PANDORA_R2_PERF : dossier de sortie requis"),
    );
    let shot_index: usize = std::env::var("PANDORA_R2_PERF_SHOT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(1);
    let measured_s: f64 = std::env::var("PANDORA_R2_PERF_S")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(20.0);
    std::fs::create_dir_all(&dir).expect("dossier");
    // `PANDORA_R2_PERF_SITE_AZ` : azimut du site de la capture 1 (0 = ancien site, plein océan ; défaut = site de la capture).
    let r = match std::env::var("PANDORA_R2_PERF_SITE_AZ")
        .ok()
        .and_then(|s| s.parse().ok())
    {
        Some(az) => support::scene::reference_with_site_azimuth(az),
        None => reference(),
    };
    let shot = &r.shots[shot_index - 1];
    let mut h = Harness::new(SIZE, Some(&assets()));
    let total_s = WARMUP_S + measured_s;

    let mut csv = String::from(
        "frame,t_wall_s,cpu_frame_ms,cpu_active_ms,cpu_wait_ms,cpu_submit_ms,gpu_total_ms",
    );
    for name in PASS_NAMES {
        write!(csv, ",gpu_{name}_ms").unwrap();
    }
    csv.push_str(",sim_t_tdb_s,sim_clamped,cam_altitude_m\n");

    // Résultats GPU : en retard de quelques frames sur le CPU ; on garde les lignes en attente de leur échantillon.
    let mut rows: Vec<(u64, f64, f64, f64, f64)> = Vec::new(); // frame, t_wall, cpu_frame, cpu_submit, cpu_wait
    let mut gpu: std::collections::HashMap<u64, pandora_render::timestamps::GpuSample> =
        std::collections::HashMap::new();
    let started = Instant::now();
    let mut frame_index = 0u64;
    loop {
        let t = started.elapsed().as_secs_f64();
        if t >= total_s {
            break;
        }
        // Léger balayage de la visée (0,2°/s) : aucune frame identique à la précédente.
        let eye = shot.camera;
        let forward = (shot.target - eye).normalize();
        let sway = glam::DQuat::from_axis_angle(shot.up.normalize(), (0.2 * t).to_radians());
        let cam = CameraView::looking_along(pos(eye), sway * forward, shot.up, FOV);
        let frame = RenderFrame {
            camera: cam,
            lights: &[pandora_render::LightSource::sun(pos(r.sun))],
            bodies: &r.bodies,
            points: &[],
            markers: &[],
            radius_scale: 1.0,
            t_tdb_s: 0.0,
            light_time: None,
        };
        let begin = Instant::now();
        let report = h.submit_only(&frame, t);
        let cpu_frame = begin.elapsed().as_secs_f64() * 1000.0;
        for sample in report.gpu_samples {
            gpu.insert(sample.frame, sample);
        }
        rows.push((
            frame_index,
            t,
            cpu_frame,
            report.cpu_submit_ms,
            report.wait_ms,
        ));
        frame_index += 1;
    }
    for sample in h.graph.drain_gpu_samples(&h.gpu) {
        gpu.insert(sample.frame, sample);
    }
    let altitude = (shot.camera - r.earth).length() - support::scene::EARTH_RADIUS_M;
    let mut with_gpu = 0usize;
    for (frame, t, cpu_frame, cpu_submit, cpu_wait) in &rows {
        let Some(sample) = gpu.get(frame) else {
            continue;
        };
        with_gpu += 1;
        let active = (cpu_frame - cpu_wait).max(0.0);
        write!(
            csv,
            "{frame},{t:.6},{cpu_frame:.4},{active:.4},{cpu_wait:.4},{cpu_submit:.4},{:.4}",
            sample.total_ms
        )
        .unwrap();
        for ms in sample.pass_ms {
            write!(csv, ",{ms:.5}").unwrap();
        }
        writeln!(csv, ",{},0,{altitude}", support::t0::T0_TDB_S).unwrap();
    }
    std::fs::write(dir.join("frames.csv"), csv).expect("frames.csv");
    let info = h.gpu.adapter_info();
    let passes = PASS_NAMES.map(|n| format!("\"{n}\"")).join(", ");
    let run = format!(
        r#"{{
  "schema": "pandora-run/2",
  "build": "{build}",
  "profiling": false,
  "gitCommit": "working-tree (R2 non commité)",
  "adapter": {{"name": "{name}", "backend": "{backend}", "vendor": {vendor}, "device": {device}, "deviceType": "{dtype}"}},
  "driver": {{"name": "{driver}", "info": "{dinfo}"}},
  "presentModeRequested": "offscreen",
  "presentModeObtained": "offscreen",
  "resolution": [{w}, {h}],
  "validation": {{"requested": true, "layerActive": true, "errors": {errors}, "warnings": 0, "firstMessages": []}},
  "warmupS": {warmup},
  "durationS": {measured},
  "scenario": "r2-{scenario}",
  "frames": {frames},
  "framesWithGpuTimes": {with_gpu},
  "passes": [{passes}],
  "note": "cible hors ecran (pas de swapchain) : debit de la frame sans presentation ; test nextest, profil optimise"
}}
"#,
        build = if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        },
        name = info.name.trim(),
        backend = info.backend,
        vendor = info.vendor_id,
        device = info.device_id,
        dtype = info.device_type,
        driver = info.driver,
        dinfo = info.driver_info,
        w = SIZE[0],
        h = SIZE[1],
        errors = pandora_render::validation::snapshot().errors,
        warmup = WARMUP_S,
        measured = measured_s,
        scenario = shot.name,
        frames = rows.len(),
    );
    std::fs::write(dir.join("run.json"), run).expect("run.json");
    eprintln!("{} frames, {} avec temps GPU", rows.len(), with_gpu);
}
