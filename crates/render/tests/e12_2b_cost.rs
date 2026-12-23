//! Lot 2b d'E1.2 : coût GPU des ombres de Saturne et de ses anneaux, dans le sous-budget « ombres » de 2,6 ms (D117, CA-127),
//! avec la méthode du lot 2a (`shadows_cost.rs`) : surcoût médian des passes `planets` + `atmosphere` (les anneaux sont dessinés dans
//! `planets`) ombres actives moins coupées (`PostSettings::set_shadows_enabled`), même scène, 1080p, blocs alternés de
//! `BLOCK_FRAMES` images, `PASSES` passes, médiane des passes ; `SKIP_FRAMES` images écartées par bloc.
//! `PANDORA_2B_PERF=<dossier absolu> [PANDORA_2B_LABEL=<suffixe>] cargo nextest run -p pandora-render --locked --release --run-ignored only --no-capture e12_2b_cost`
//! (`PANDORA_2B_PERF_S` : secondes par état, passe et scène, défaut 4). `#[ignore]` : c'est une mesure ; l'assertion du sous-budget
//! n'est active qu'en release.

#![allow(clippy::disallowed_methods)]

mod support;

use std::collections::HashMap;
use std::fmt::Write as _;
use std::time::Instant;

use glam::{DQuat, DVec3};
use pandora_coords::CameraView;
use pandora_render::frame::{BodyDraw, MaterialKey, RenderFrame};
use pandora_render::frame_graph::PASS_NAMES;
use pandora_render::photometry as ph;
use pandora_render::planet::texture::{TextureImage, rgba8_with_mips};
use pandora_render::rings::SATURN_RINGS;
use support::{Harness, pos, saturn_shape};

const SUB_BUDGET_MS: f64 = 2.6;
const PASSES: usize = 3;
const BLOCK_FRAMES: u64 = 40;
const SKIP_FRAMES: u64 = 6;
const VOLUMETRIC_RADIUS_M: f64 = 58_232_000.0;
const SUN_DISTANCE_M: f64 = 9.4628 * ph::AU_M;

fn median(v: &[f64]) -> f64 {
    let mut s = v.to_vec();
    s.sort_by(f64::total_cmp);
    s[(s.len() - 1) / 2]
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    sorted[((sorted.len() - 1) as f64 * p).round() as usize]
}

/// Bande de test à détail radial (alpha et luminance variables par zone, 4 096 px comme la bande livrée).
fn strip() -> TextureImage {
    let mut pixels = Vec::new();
    for _row in 0..2 {
        for x in 0..4096u32 {
            let u = f64::from(x) / 4096.0;
            let alpha = (255.0 * (0.5 + 0.5 * (u * 300.0).sin())).round() as u8;
            pixels.extend_from_slice(&[90, 90, 90, alpha.max(40)]);
        }
    }
    rgba8_with_mips(4096, 2, &pixels, true).expect("bande")
}

struct Case {
    name: &'static str,
    camera: CameraView,
    sun_b_deg: f64,
    /// Pôle selon +Z (le plan des anneaux est XY), comme les tests de précision.
    note: &'static str,
}

fn look(from: DVec3, to: DVec3, fov_deg: f64) -> CameraView {
    let up = if (to - from).normalize().z.abs() < 0.9 {
        DVec3::Z
    } else {
        DVec3::Y
    };
    CameraView::looking_along(pos(from), to - from, up, fov_deg.to_radians())
}

fn cases() -> Vec<Case> {
    let b = (-6.29_f64).to_radians();
    let s_hat = DVec3::new(b.cos(), 0.0, b.sin());
    // Point de l'ombre au bord de la pénombre dans le plan des anneaux (r = 1e8 m, azimut 3,3 mrad de l'anti-Soleil : ordre de grandeur).
    let edge = DVec3::new(-1.0e8, 0.0, 0.0);
    vec![
        Case {
            name: "saturne_et_anneaux_plein_ecran_phase_30deg",
            camera: look(
                (s_hat * 6.5e8) + DVec3::new(0.0, 4.0e8, 2.0e8),
                DVec3::ZERO,
                40.0,
            ),
            sun_b_deg: -6.29,
            note: "disque et anneaux entiers, ombres dans les deux sens",
        },
        Case {
            name: "globe_plein_ecran_ombre_des_anneaux",
            camera: look(
                s_hat * 1.6e8 + DVec3::new(0.0, 0.0, 4.0e7),
                DVec3::ZERO,
                40.0,
            ),
            sun_b_deg: -6.29,
            note: "pire cas globe : chaque fragment lance 48 rayons vers les anneaux",
        },
        Case {
            name: "penombre_des_anneaux_plein_ecran_a_100km",
            camera: look(edge + DVec3::new(0.0, 0.0, 1.0e5), edge, 40.0),
            sun_b_deg: -6.29,
            note: "pire cas anneaux : tout l'écran dans la pénombre de Saturne (cercle osculateur)",
        },
        Case {
            name: "ombre_pleine_des_anneaux_plein_ecran_a_100km",
            camera: look(
                DVec3::new(-1.0e8, 0.0, 1.0e5),
                DVec3::new(-1.0e8, 0.0, 0.0),
                40.0,
            ),
            sun_b_deg: -6.29,
            note: "anneaux entièrement dans l'ombre (sortie rapide)",
        },
    ]
}

#[test]
#[ignore = "mesure de performance (GPU exclusif) ; voir l'en-tête du fichier"]
fn e12_2b_cost() {
    let seconds: f64 = std::env::var("PANDORA_2B_PERF_S")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(4.0);
    let dir = std::env::var_os("PANDORA_2B_PERF").map(std::path::PathBuf::from);
    let label = std::env::var("PANDORA_2B_LABEL").unwrap_or_default();
    let size = [1920, 1080];
    let mut h = Harness::new(size, None);
    let albedo = rgba8_with_mips(2, 1, &[150, 140, 110, 255, 150, 140, 110, 255], true).unwrap();
    h.graph.register_material(
        &h.gpu,
        "saturn",
        Some(&albedo),
        Some((SATURN_RINGS, &strip())),
    );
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
    for case in cases() {
        let b = case.sun_b_deg.to_radians();
        let sun = pos(DVec3::new(b.cos(), 0.0, b.sin()) * SUN_DISTANCE_M);
        let bodies = [BodyDraw {
            key: 1,
            position: pos(DVec3::ZERO),
            radius_m: VOLUMETRIC_RADIUS_M,
            orientation: DQuat::from_rotation_x(std::f64::consts::FRAC_PI_2),
            material: MaterialKey("saturn".to_owned()),
            shape: saturn_shape(VOLUMETRIC_RADIUS_M),
            emission: None,
            tint: None,
        }];
        let frame = RenderFrame {
            camera: case.camera,
            lights: &[pandora_render::LightSource::sun(sun)],
            bodies: &bodies,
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
        std::fs::write(dir.join(format!("e12_2b_cost{label}.csv")), csv).expect("csv");
        std::fs::write(
            dir.join(format!("e12_2b_cost{label}.txt")),
            format!(
                "adaptateur : {} ({:?}), profil {profile}\n{summary}",
                info.name, info.backend
            ),
        )
        .expect("txt");
    }
    if !cfg!(debug_assertions) && std::env::var_os("PANDORA_2B_NO_ASSERT").is_none() {
        for (name, m) in &medians_over_budget {
            assert!(
                *m <= SUB_BUDGET_MS,
                "{name} : surcoût des ombres {m:.4} ms > sous-budget {SUB_BUDGET_MS} ms"
            );
        }
    }
}
