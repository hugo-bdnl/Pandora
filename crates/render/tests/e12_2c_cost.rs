//! Lot 2c d'E1.2 : coût GPU des ombres de toutes les paires avec des lunes, dans le sous-budget « ombres » de 2,6 ms (D117, CA-127), avec
//! la méthode du lot 2a (`shadows_cost.rs`) : surcoût médian du temps GPU `planets` + `atmosphere` ombres actives moins coupées
//! (`PostSettings::set_shadows_enabled`), même scène, 1080p, blocs alternés de `BLOCK_FRAMES` images, `PASSES` passes, médiane des passes ;
//! `SKIP_FRAMES` images écartées par bloc.
//! `PANDORA_2C_PERF=<dossier absolu> [PANDORA_2C_LABEL=<suffixe>] cargo nextest run -p pandora-render --locked --release --run-ignored only --no-capture e12_2c_cost`
//! (`PANDORA_2C_PERF_S` : secondes par état, passe et scène, défaut 4). `#[ignore]` : c'est une mesure ; l'assertion du sous-budget
//! n'est active qu'en release. Les scènes sont celles de `support/pairs.rs` (récepteur plein écran) et le système de Jupiter avec ses
//! quatre galiléennes (20 couples candidats).

#![allow(clippy::disallowed_methods)]

mod support;

use std::collections::HashMap;
use std::fmt::Write as _;
use std::time::Instant;

use glam::DVec3;
use pandora_coords::CameraView;
use pandora_render::frame::{BodyDraw, RenderFrame};
use pandora_render::frame_graph::PASS_NAMES;
use pandora_render::planet::texture::rgba8_with_mips;
use support::pairs::{
    CALLISTO, EARTH_GROUND, EUROPA, GANYMEDE, IO, JUPITER, MOON, Scenario, au, moon_on_planet,
    planet_on_moon,
};
use support::{Harness, camera, pos};

const SUB_BUDGET_MS: f64 = 2.6;
const PASSES: usize = 3;
const BLOCK_FRAMES: u64 = 40;
const SKIP_FRAMES: u64 = 6;

fn median(v: &[f64]) -> f64 {
    let mut s = v.to_vec();
    s.sort_by(f64::total_cmp);
    s[(s.len() - 1) / 2]
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    sorted[((sorted.len() - 1) as f64 * p).round() as usize]
}

struct CostScene {
    name: &'static str,
    note: &'static str,
    bodies: Vec<BodyDraw>,
    sun: DVec3,
    camera: CameraView,
}

/// Le récepteur du scénario rempli à l'écran : `fraction` du demi-champ qui couvre son rayon (< 1 : le corps déborde de l'image).
fn full_screen(
    name: &'static str,
    note: &'static str,
    s: Scenario,
    receiver_radius_m: f64,
    fraction: f64,
) -> CostScene {
    let target = s.spot;
    let distance = (s.eye - target).length();
    let fov = 2.0 * (fraction * receiver_radius_m / distance).atan();
    CostScene {
        name,
        note,
        camera: camera(s.eye, target, fov),
        sun: s.sun,
        bodies: s.bodies,
    }
}

/// Jupiter et ses quatre galiléennes du côté du Soleil : quatre ombres sur le disque, 5 récepteurs, 20 couples candidats.
fn jupiter_system() -> CostScene {
    let moons = [
        (IO, 421.7e6, DVec3::new(0.0, 20.0e6, 15.0e6)),
        (EUROPA, 671.1e6, DVec3::new(0.0, -25.0e6, -10.0e6)),
        (GANYMEDE, 1070.4e6, DVec3::new(0.0, 40.0e6, -30.0e6)),
        (CALLISTO, 1882.7e6, DVec3::new(0.0, -45.0e6, 25.0e6)),
    ];
    let mut bodies = vec![JUPITER.draw(1, DVec3::ZERO)];
    for (i, (spec, d, lateral)) in moons.iter().enumerate() {
        bodies.push(spec.draw(2 + i as u64, DVec3::X * *d + *lateral));
    }
    CostScene {
        name: "jupiter_4_galileennes_disque_plein",
        note: "Jupiter ellipsoïde, quatre lunes entre le Soleil et le disque : 4 ombres sur Jupiter, 20 couples candidats",
        camera: camera(DVec3::new(3.2e9, 0.0, 0.0), DVec3::ZERO, 0.056),
        sun: DVec3::X * au(5.2),
        bodies,
    }
}

fn scenes() -> Vec<CostScene> {
    let moon_screen = |s: Scenario| {
        let r = s.bodies[s.receiver].radius_m;
        (s, r)
    };
    let (earth_on_moon, moon_r) =
        moon_screen(planet_on_moon(EARTH_GROUND, MOON, au(1.0), 384_400.0e3));
    let (jupiter_on_io, io_r) = moon_screen(planet_on_moon(JUPITER, IO, au(5.2), 421_700.0e3));
    let io_on_jupiter = moon_on_planet(JUPITER, IO, au(5.2), 421_700.0e3, 0.35);
    let moon_on_earth = moon_on_planet(EARTH_GROUND, MOON, au(1.0), 384_400.0e3, 0.35);
    vec![
        jupiter_system(),
        full_screen(
            "lune_plein_ecran_penombre_de_la_terre_ellipsoide",
            "pire cas de l'occultant ellipsoïdal : intégrale par cordes (R_o = 3,6) sur chaque pixel de la Lune",
            earth_on_moon,
            moon_r,
            0.55,
        ),
        full_screen(
            "io_plein_ecran_bord_de_l_ombre_de_jupiter",
            "occultant ellipsoïdal de grande taille apparente (cercle osculateur), Io pleine image",
            jupiter_on_io,
            io_r,
            0.55,
        ),
        {
            let s = io_on_jupiter;
            let half = s.half_width_m;
            let distance = (s.eye - s.spot).length();
            let fov = 2.0 * (0.8 * half / distance).atan();
            CostScene {
                name: "jupiter_plein_ecran_ombre_d_io",
                note: "récepteur ellipsoïde plein écran, ombre et pénombre d'une lune",
                camera: camera(s.eye, s.spot, fov),
                sun: s.sun,
                bodies: s.bodies,
            }
        },
        {
            let s = moon_on_earth;
            let half = s.half_width_m;
            let distance = (s.eye - s.spot).length();
            let fov = 2.0 * (0.8 * half / distance).atan();
            CostScene {
                name: "terre_plein_ecran_ombre_de_la_lune",
                note: "Terre ellipsoïde plein écran, ombre de la Lune",
                camera: camera(s.eye, s.spot, fov),
                sun: s.sun,
                bodies: s.bodies,
            }
        },
    ]
}

#[test]
#[ignore = "mesure de performance (GPU exclusif) ; voir l'en-tête du fichier"]
fn e12_2c_cost() {
    let seconds: f64 = std::env::var("PANDORA_2C_PERF_S")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(4.0);
    let dir = std::env::var_os("PANDORA_2C_PERF").map(std::path::PathBuf::from);
    let label = std::env::var("PANDORA_2C_LABEL").unwrap_or_default();
    let size = [1920, 1080];
    let mut h = Harness::new(size, None);
    let albedo = rgba8_with_mips(2, 1, &[150, 140, 110, 255, 150, 140, 110, 255], true).unwrap();
    let all = scenes();
    let mut keys: Vec<String> = all
        .iter()
        .flat_map(|s| s.bodies.iter().map(|b| b.material.0.clone()))
        .collect();
    keys.sort();
    keys.dedup();
    for key in &keys {
        h.graph.register_material(&h.gpu, key, Some(&albedo), None);
    }
    let info = h.gpu.adapter.get_info();
    let profile = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    eprintln!(
        "adaptateur : {} ({:?}), profil {profile}",
        info.name, info.backend
    );
    let slots: Vec<usize> = ["planets", "atmosphere"]
        .iter()
        .map(|n| PASS_NAMES.iter().position(|p| p == n).unwrap())
        .collect();
    let mut csv = String::from(
        "scene,pass,shadows,frames,planets_atmosphere_median_ms,p99_ms,total_median_ms\n",
    );
    let mut summary = String::new();
    let mut medians_over_budget: Vec<(&'static str, f64)> = Vec::new();
    let mut frame_base = 0u64;
    for case in all {
        let frame = RenderFrame {
            camera: case.camera,
            lights: &[pandora_render::LightSource::sun(pos(case.sun))],
            bodies: &case.bodies,
            points: &[],
            markers: &[],
            radius_scale: 1.0,
            t_tdb_s: 0.0,
            light_time: None,
        };
        let mut deltas = Vec::new();
        for pass in 0..PASSES {
            let mut results: [Vec<(f64, f64)>; 2] = [Vec::new(), Vec::new()];
            let mut state: HashMap<u64, (bool, bool)> = HashMap::new();
            let mut pending = Vec::new();
            let started = Instant::now();
            let (mut submitted, mut block) = (0u64, 0u64);
            while started.elapsed().as_secs_f64() < 1.0 + 2.0 * seconds {
                let on = block.is_multiple_of(2);
                h.graph.settings().set_shadows_enabled(on);
                let warm = started.elapsed().as_secs_f64() < 1.0;
                for k in 0..BLOCK_FRAMES {
                    state.insert(frame_base + submitted, (on, !warm && k >= SKIP_FRAMES));
                    submitted += 1;
                    pending.extend(
                        h.submit_only(&frame, started.elapsed().as_secs_f64())
                            .gpu_samples,
                    );
                }
                block += 1;
            }
            pending.extend(h.graph.drain_gpu_samples(&h.gpu));
            frame_base += submitted;
            for s in pending {
                if let Some(&(on, counted)) = state.get(&s.frame)
                    && counted
                {
                    results[usize::from(!on)]
                        .push((slots.iter().map(|&i| s.pass_ms[i]).sum::<f64>(), s.total_ms));
                }
            }
            let mut medians = [0.0; 2];
            for (k, label_state) in [(0, "actives"), (1, "coupees")] {
                let mut v: Vec<f64> = results[k].iter().map(|x| x.0).collect();
                let t: Vec<f64> = results[k].iter().map(|x| x.1).collect();
                assert!(v.len() > 100, "trop peu d'échantillons : {}", v.len());
                medians[k] = median(&v);
                v.sort_by(f64::total_cmp);
                writeln!(
                    csv,
                    "{},{pass},{label_state},{},{:.4},{:.4},{:.4}",
                    case.name,
                    v.len(),
                    medians[k],
                    percentile(&v, 0.99),
                    median(&t)
                )
                .unwrap();
            }
            deltas.push(medians[0] - medians[1]);
        }
        h.graph.settings().set_shadows_enabled(true);
        let (lo, hi) = (
            deltas.iter().copied().fold(f64::INFINITY, f64::min),
            deltas.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        );
        writeln!(
            summary,
            "{} ({}) : surcoût médian des {PASSES} passes {:+.4} ms (min {lo:+.4}, max {hi:+.4})",
            case.name,
            case.note,
            median(&deltas)
        )
        .unwrap();
        medians_over_budget.push((case.name, median(&deltas)));
    }
    eprintln!("{summary}");
    if let Some(dir) = dir {
        std::fs::create_dir_all(&dir).expect("dossier");
        std::fs::write(dir.join(format!("e12_2c_cost{label}.csv")), csv).expect("csv");
        std::fs::write(
            dir.join(format!("e12_2c_cost{label}.txt")),
            format!(
                "adaptateur : {} ({:?}), profil {profile}\n{summary}",
                info.name, info.backend
            ),
        )
        .expect("txt");
    }
    if !cfg!(debug_assertions) && std::env::var_os("PANDORA_2C_NO_ASSERT").is_none() {
        for (name, m) in &medians_over_budget {
            assert!(
                *m <= SUB_BUDGET_MS,
                "{name} : surcoût des ombres {m:.4} ms > sous-budget {SUB_BUDGET_MS} ms"
            );
        }
    }
}
