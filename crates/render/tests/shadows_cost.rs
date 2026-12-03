//! Lot 2a, CA-127 : sous-budget GPU « ombres », mesuré au harnais à fréquence GPU pleine (D79, D81), comme `stars`.
//!
//! Définition : surcoût médian des passes `planets` + `atmosphere` (les deux qui portent les ombres) quand les ombres sont
//! actives, moins le même temps ombres coupées (`PostSettings::set_shadows_enabled`), sur la MÊME scène, 1080p. Mesures
//! alternées par blocs de `BLOCK_FRAMES` images pour annuler la dérive de fréquence, répétées `PASSES` fois : le surcoût est la
//! médiane des passes, la dispersion est (min, max). Les `SKIP_FRAMES` premières images de chaque bloc sont écartées (changement
//! d'état, relectures en retard). `#[ignore]` : c'est une mesure.
//! `PANDORA_2A_PERF=<dossier absolu> [PANDORA_2A_LABEL=<suffixe>] cargo nextest run -p pandora-render --locked --release --run-ignored only --no-capture shadows_pass_cost`
//! (`PANDORA_2B_ASSETS=<dossier d'assets>` : textures `.ktx2` réelles, sinon `assets/` du dépôt ; `PANDORA_2A_PERF_S` : secondes par état, passe et scène, défaut 4). Verdict (CA-127) : le surcoût de la scène plein écran,
//! médiane des passes, tient dans `SUB_BUDGET_MS` (assertion en release).

#![allow(clippy::disallowed_methods)]

mod support;

use std::collections::HashMap;
use std::fmt::Write as _;
use std::time::Instant;

use glam::DVec3;
use pandora_coords::CameraView;
use pandora_render::frame_graph::PASS_NAMES;
use pandora_render::shadows::{ShadowPlan, ShadowSources, cpu_sun_fraction};
use support::eclipse_scene::{Scene, camera_world_position, pixel_ray, ray_sphere};
use support::{Harness, pos};

/// Sous-budget « ombres » (ms, D117 ; médiane des passes du surcoût de `planets` + `atmosphere`, pour chaque scène dans la
/// pénombre, plein écran et oblique) : voir
/// `measurements/2a/README.md`.
const SUB_BUDGET_MS: f64 = 2.6;
const PASSES: usize = 3;
const BLOCK_FRAMES: u64 = 40;
const SKIP_FRAMES: u64 = 6;

fn percentile(sorted: &[f64], p: f64) -> f64 {
    sorted[((sorted.len() - 1) as f64 * p).round() as usize]
}

/// Dossier d'assets : `PANDORA_2B_ASSETS` (les `.ktx2` sont générés hors git, donc absents d'un worktree), sinon `assets/`.
fn assets() -> std::path::PathBuf {
    std::env::var_os("PANDORA_2B_ASSETS").map_or_else(
        || std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets"),
        std::path::PathBuf::from,
    )
}

struct Case {
    name: &'static str,
    scene: Scene,
    camera: CameraView,
    /// Vrai pour la scène qui fixe le verdict (pire cas) : la couverture « 100 % des pixels, en atmosphère et dans la pénombre »
    /// est CALCULÉE et assertée avant la mesure (`coverage`).
    verdict: bool,
    /// Vrai pour les scènes dans la pénombre dont la médiane est soumise au sous-budget (le maximum des médianes fait foi).
    budget: bool,
}

/// Caméra à `altitude_m` au-dessus du point `dir` (unitaire, depuis le centre de la Terre), regard au nadir, champ 60°.
fn orbit_camera(scene: &Scene, dir: DVec3, altitude_m: f64) -> CameraView {
    let eye = scene.earth + dir * (support::eclipse_scene::EARTH_RADIUS_M + altitude_m);
    let up = if dir.z.abs() < 0.9 {
        DVec3::Z
    } else {
        DVec3::X
    };
    CameraView::looking_along(pos(eye), scene.earth - eye, up, 60f64.to_radians())
}

fn cases() -> Vec<Case> {
    let solar = Scene::solar_eclipse_max();
    // Point de la Terre sur l'axe de l'ombre de la Lune (premier point touché par le rayon Soleil -> Lune prolongé).
    let axis = (solar.moon - solar.sun).normalize();
    let hit = ray_sphere(
        solar.moon,
        axis,
        solar.earth,
        support::eclipse_scene::EARTH_RADIUS_M,
    )
    .expect("l'axe de l'ombre touche la Terre au maximum");
    let shadow_dir = (hit - solar.earth).normalize();
    // Point à 80° de l'axe, côté jour (hors de la pénombre, de rayon ~31° d'arc).
    let side = shadow_dir.cross(DVec3::Z).normalize();
    let far_dir =
        (shadow_dir * 80f64.to_radians().cos() + side * 80f64.to_radians().sin()).normalize();
    // Caméra au sol au centre de l'ombre, regard à l'horizon : rayons rasants (les plus longs dans la coquille).
    let east = shadow_dir.cross(DVec3::Z).normalize();
    let ground_eye = solar.earth + shadow_dir * (support::eclipse_scene::EARTH_RADIUS_M + 2.0);
    let ground = CameraView::looking_along(pos(ground_eye), east, shadow_dir, 60f64.to_radians());
    let lunar = Scene::lunar_eclipse_max();
    let solar_far = solar.solar_camera(0.55);
    let lunar_cam = lunar.lunar_camera(1.2);
    let (orbit, orbit_far) = (
        orbit_camera(&solar, shadow_dir, 400.0e3),
        orbit_camera(&solar, far_dir, 400.0e3),
    );
    vec![
        Case {
            name: "plein_ecran_orbite_400km_dans_la_penombre_de_la_lune",
            scene: Scene::solar_eclipse_max(),
            camera: orbit,
            verdict: true,
            budget: true,
        },
        Case {
            name: "oblique_sol_au_centre_de_l_ombre_regard_a_l_horizon",
            scene: Scene::solar_eclipse_max(),
            camera: ground,
            verdict: false,
            budget: true,
        },
        Case {
            name: "plein_ecran_orbite_400km_hors_penombre",
            scene: Scene::solar_eclipse_max(),
            camera: orbit_far,
            verdict: false,
            budget: false,
        },
        Case {
            name: "eclipse_soleil_terre_a_1500000km_36pct_des_pixels",
            scene: solar,
            camera: solar_far,
            verdict: false,
            budget: false,
        },
        Case {
            name: "eclipse_lune_lune_pleine_image",
            scene: lunar,
            camera: lunar_cam,
            verdict: false,
            budget: false,
        },
    ]
}

/// Couverture de la scène (1 pixel sur 4 en x et en y) : (part des pixels dont le rayon traverse la coquille d'atmosphère de la
/// Terre, part de ceux-ci dont le milieu du segment dans la coquille est dans la pénombre, c'est-à-dire F < 1).
fn coverage(scene: &Scene, camera: &CameraView, size: [u32; 2]) -> (f64, f64) {
    let bodies = scene.bodies();
    let frame = scene.frame(*camera, &bodies);
    let sources = ShadowSources { frame: &frame };
    let mut plan = ShadowPlan::default();
    plan.build(&sources);
    let shell = support::eclipse_scene::EARTH_RADIUS_M + 100.0e3;
    let (set, _) = plan.set_for(&sources, 1, glam::DQuat::IDENTITY, Some(shell));
    let eye = camera_world_position(camera);
    let (mut total, mut in_shell, mut in_penumbra) = (0usize, 0usize, 0usize);
    for y in (0..size[1]).step_by(4) {
        for x in (0..size[0]).step_by(4) {
            total += 1;
            let dir = pixel_ray(camera, size, x, y);
            let oc = scene.earth - eye;
            let along = oc.dot(dir);
            let h2 = shell * shell - (oc - dir * along).length_squared();
            if h2 <= 0.0 || along <= 0.0 {
                continue;
            }
            in_shell += 1;
            let t_in = along - h2.sqrt();
            let t_out = ray_sphere(
                eye,
                dir,
                scene.earth,
                support::eclipse_scene::EARTH_RADIUS_M,
            )
            .map_or(along + h2.sqrt(), |p| (p - eye).length());
            let mid = eye + dir * (0.5 * (t_in + t_out)) - scene.earth;
            in_penumbra += usize::from(cpu_sun_fraction(&set, mid) < 1.0);
        }
    }
    (
        in_shell as f64 / total as f64,
        in_penumbra as f64 / in_shell.max(1) as f64,
    )
}

/// Médiane d'un tableau (copie triée).
fn median(v: &[f64]) -> f64 {
    let mut s = v.to_vec();
    s.sort_by(f64::total_cmp);
    percentile(&s, 0.5)
}

#[test]
#[ignore = "mesure de performance (GPU exclusif) ; voir l'en-tête du fichier"]
fn shadows_pass_cost() {
    let seconds: f64 = std::env::var("PANDORA_2A_PERF_S")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(4.0);
    let dir = std::env::var_os("PANDORA_2A_PERF").map(std::path::PathBuf::from);
    let label = std::env::var("PANDORA_2A_LABEL").unwrap_or_default();
    let size = [1920, 1080];
    let mut h = Harness::new(size, Some(&assets()));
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
    let mut budget_medians: Vec<(&'static str, f64)> = Vec::new();
    let mut frame_base = 0u64;
    for case in cases() {
        if case.verdict {
            let (shell_part, penumbra_part) = coverage(&case.scene, &case.camera, size);
            writeln!(
                summary,
                "{} : {:.1} % des pixels traversent l'atmosphère, {:.1} % d'entre eux sont dans la pénombre",
                case.name,
                100.0 * shell_part,
                100.0 * penumbra_part
            )
            .unwrap();
            assert!(
                shell_part == 1.0 && penumbra_part == 1.0,
                "la scène verdict doit couvrir 100 % des pixels, en atmosphère et dans la pénombre : {shell_part} / {penumbra_part}"
            );
        }
        let bodies = case.scene.bodies();
        let frame = case.scene.frame(case.camera, &bodies);
        let mut deltas = Vec::new();
        for pass in 0..PASSES {
            let mut results: [Vec<(f64, f64)>; 2] = [Vec::new(), Vec::new()];
            // Pour chaque image soumise : (ombres actives, comptée). Les résultats GPU arrivent en différé : ils sont
            // rattachés à leur propre indice d'image (`GpuSample::frame`).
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
                    let ms = slots.iter().map(|&i| s.pass_ms[i]).sum::<f64>();
                    results[usize::from(!on)].push((ms, s.total_ms));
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
            "{} : surcoût médian des {PASSES} passes {:+.4} ms (min {lo:+.4}, max {hi:+.4})",
            case.name,
            median(&deltas)
        )
        .unwrap();
        if case.budget {
            budget_medians.push((case.name, median(&deltas)));
        }
    }
    eprintln!("{summary}");
    if let Some(dir) = dir {
        std::fs::create_dir_all(&dir).expect("dossier");
        std::fs::write(dir.join(format!("shadows_cost{label}.csv")), csv).expect("csv");
        std::fs::write(
            dir.join(format!("shadows_cost{label}.txt")),
            format!(
                "adaptateur : {} ({:?}), profil {profile}\n{summary}",
                info.name, info.backend
            ),
        )
        .expect("txt");
    }
    // CA-127 (D117) : chaque scène dans la pénombre (plein écran et oblique) tient dans le sous-budget, donc leur
    // maximum aussi (release seulement : le profil debug n'a pas de sens).
    if !cfg!(debug_assertions) && std::env::var_os("PANDORA_2A_NO_ASSERT").is_none() {
        assert!(
            !budget_medians.is_empty(),
            "aucune scène soumise au sous-budget"
        );
        for (name, m) in &budget_medians {
            assert!(
                *m <= SUB_BUDGET_MS,
                "{name} : surcoût des ombres {m:.4} ms > sous-budget {SUB_BUDGET_MS} ms"
            );
        }
    }
}
