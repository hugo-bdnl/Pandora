//! Fenêtre winit, boucle d'événements et boucle de frame mesurée (F1, F2, § 4.3, § 4.4).
//!
//! La durée totale d'un run est `warmup + duration` ; toutes les frames sont écrites dans `frames.csv` (le harnais
//! retire la chauffe d'après `t_wall_s` et `warmupS` de `run.json`). Un run qui n'aboutit pas dans
//! `warmup + duration + STARTUP_GRACE_S` secondes murales échoue (code 1).

use std::collections::{HashMap, VecDeque};
use std::io::Write as _;
use std::sync::Arc;
use std::time::{Duration, Instant};

use pandora_render::device::{Acquired, GpuContext, PresentMode as RenderPresentMode, Swapchain};
use pandora_render::frame_graph::{FrameGraph, PASS_NAMES, ScreenCapture};
use pandora_render::pass::{BodyInput, FrameInputs};
use pandora_render::timestamps::GpuSample;
use pandora_render::{device, hal_trap, validation};
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId};

use crate::body_source::{BodySource, NoBodies, RunnerSource, load_scene_named};
use crate::cli::{Options, PresentMode, Toggle};
use crate::metrics::{self, FrameRow};
use crate::scenario::{self, Scenario, ScenarioContext};
use crate::sim_clock::SimClock;
use crate::ui::{EguiLayer, UiStats};

/// Zone client imposée (F1).
pub const CLIENT_SIZE: [u32; 2] = [1920, 1080];
const FPS_WINDOW: usize = 120;
/// Marge murale (s) ajoutée à `warmup + duration` avant d'abandonner un run bloqué.
pub const STARTUP_GRACE_S: f64 = 30.0;

/// Ouvre la fenêtre, exécute le run et écrit les sorties. Retourne une erreur lisible en cas d'échec.
pub fn run(options: Options) -> Result<(), String> {
    validate_options(&options)?;
    let scene = load_scene_named(&options.scene)?;
    let clock = SimClock {
        epoch_tdb_s: scene.epoch_tdb_s,
        warp_years_per_s: scenario::warp_years_per_s(&options),
    };
    // Source de corps (physique réelle, `sim::runner`) : démarrée juste avant la première frame.
    let source: Box<dyn BodySource> = if scenario::needs_physics(options.scenario) {
        Box::new(RunnerSource::new(
            scene,
            scenario::warp_years_per_s(&options),
        ))
    } else {
        Box::new(NoBodies)
    };
    let validation_on = options.validation == Toggle::On;
    validation::install();
    let instance = device::create_instance(validation_on);
    let layer_active = validation_on && hal_trap::validation_layer_loaded(&instance);
    if validation_on && !layer_active {
        return Err(
            "validation demandée mais la couche VK_LAYER_KHRONOS_validation n'est pas chargée \
             (installer le SDK Vulkan ou relancer avec --validation off)"
                .to_string(),
        );
    }
    let deadline = Instant::now()
        + Duration::from_secs_f64(options.warmup_s + options.duration_s + STARTUP_GRACE_S);
    spawn_watchdog(deadline);
    let event_loop = EventLoop::new().map_err(|e| format!("boucle d'événements : {e}"))?;
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = App {
        options,
        clock,
        source: Some(source),
        layer_active,
        deadline,
        instance: Some(instance),
        running: None,
        error: None,
    };
    event_loop
        .run_app(&mut app)
        .map_err(|e| format!("boucle d'événements : {e}"))?;
    app.error.map_or(Ok(()), Err)
}

/// Chien de garde : si le run n'est pas terminé à l'échéance murale (blocage GPU ou pilote dans `redraw`, que la
/// boucle d'événements ne peut pas voir), le processus sort en code 1. Le fil est détaché : à la fin normale du
/// processus il meurt avec lui.
fn spawn_watchdog(deadline: Instant) {
    let spawned = std::thread::Builder::new()
        .name("watchdog".into())
        .spawn(move || {
            loop {
                let now = Instant::now();
                if now >= deadline {
                    eprintln!(
                        "erreur : échéance murale dépassée (blocage détecté par le chien de garde)"
                    );
                    std::process::exit(1);
                }
                std::thread::sleep((deadline - now).min(Duration::from_millis(500)));
            }
        });
    if let Err(e) = spawned {
        eprintln!("avertissement : chien de garde non démarré : {e}");
    }
}

/// Relit l'image capturée (attente GPU bornée) et l'écrit en PNG dans `out_dir`.
fn save_capture(
    gpu: &GpuContext,
    screen: &ScreenCapture,
    out_dir: &std::path::Path,
    name: &str,
) -> Result<(), String> {
    let pixels = screen.read_rgba(gpu).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(out_dir)
        .map_err(|e| format!("création de {} : {e}", out_dir.display()))?;
    let path = out_dir.join(name);
    let [w, h] = screen.size();
    image::save_buffer(&path, &pixels, w, h, image::ExtendedColorType::Rgba8)
        .map_err(|e| format!("écriture de {} : {e}", path.display()))?;
    println!("PANDORA_CAPTURE {}", path.display());
    Ok(())
}

fn validate_options(options: &Options) -> Result<(), String> {
    let finite_positive = |v: f64| v.is_finite() && v > 0.0;
    if !finite_positive(options.duration_s) {
        return Err(format!("--duration-s invalide : {}", options.duration_s));
    }
    if !(options.warmup_s.is_finite() && options.warmup_s >= 0.0) {
        return Err(format!("--warmup-s invalide : {}", options.warmup_s));
    }
    if let Some(warp) = options.warp_years_per_s
        && !(warp.is_finite() && warp >= 0.0)
    {
        return Err(format!("--warp-years-per-s invalide : {warp}"));
    }
    Ok(())
}

struct App {
    options: Options,
    clock: SimClock,
    /// Source de corps, remise à `Running` à l'ouverture de la fenêtre.
    source: Option<Box<dyn BodySource>>,
    layer_active: bool,
    deadline: Instant,
    instance: Option<wgpu::Instance>,
    running: Option<Running>,
    error: Option<String>,
}

struct Running {
    capture: Option<ScreenCapture>,
    window: Arc<Window>,
    gpu: GpuContext,
    swapchain: Swapchain,
    graph: FrameGraph,
    ui: EguiLayer,
    scenario: Box<dyn Scenario>,
    source: Box<dyn BodySource>,
    /// Positions des corps à l'instant présenté (réutilisées d'une frame à l'autre).
    positions: Vec<[f64; 3]>,
    rows: Vec<FrameRow>,
    gpu_samples: HashMap<u64, GpuSample>,
    last_gpu: Option<GpuSample>,
    frame_times: VecDeque<f64>,
    t_start: Option<Instant>,
    skipped: u64,
    last_cpu_frame_ms: f64,
    last_cpu_submit_ms: f64,
    last_distance_m: f64,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.running.is_some() {
            return;
        }
        match self.init(event_loop) {
            Ok(running) => {
                running.window.request_redraw();
                self.running = Some(running);
            }
            Err(message) => self.fail(event_loop, message),
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(running) = self.running.as_mut() else {
            return;
        };
        running.ui.on_window_event(&running.window, &event);
        running.scenario.on_window_event(&event);
        match event {
            WindowEvent::CloseRequested => {
                self.fail(event_loop, "fenêtre fermée avant la fin du run".into());
            }
            WindowEvent::Resized(size) => running.resize([size.width, size.height]),
            WindowEvent::RedrawRequested => match self.redraw() {
                Ok(true) => event_loop.exit(),
                Ok(false) => {}
                Err(message) => self.fail(event_loop, message),
            },
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if Instant::now() > self.deadline {
            self.fail(
                event_loop,
                "échéance murale dépassée : aucune frame menée à terme à temps".into(),
            );
            return;
        }
        if let Some(running) = &self.running {
            running.window.request_redraw();
        }
    }
}

impl App {
    fn fail(&mut self, event_loop: &ActiveEventLoop, message: String) {
        eprintln!("erreur : {message}");
        self.error = Some(message);
        event_loop.exit();
    }

    fn init(&mut self, event_loop: &ActiveEventLoop) -> Result<Running, String> {
        let attributes = Window::default_attributes()
            .with_title("Pandora proto (rs)")
            .with_inner_size(PhysicalSize::new(CLIENT_SIZE[0], CLIENT_SIZE[1]))
            .with_resizable(false);
        let window = Arc::new(
            event_loop
                .create_window(attributes)
                .map_err(|e| format!("création de la fenêtre : {e}"))?,
        );
        let instance = self.instance.take().ok_or("instance GPU déjà consommée")?;
        let surface = instance
            .create_surface(Arc::clone(&window))
            .map_err(|e| format!("création de la surface : {e}"))?;
        let gpu = GpuContext::new(instance, Some(&surface)).map_err(|e| e.to_string())?;
        if self.options.validation == Toggle::On {
            // `layerActive` = couche listée ET erreur de sonde réellement reçue par le compteur (CA-25).
            let received = validation::probe_received(|| {
                hal_trap::provoke_vulkan_validation_error(&gpu.device)
            });
            if !received {
                return Err(
                    "la sonde de validation n'a pas été reçue : la couche ne signale pas ses erreurs                      (relancer avec --validation off)"
                        .to_string(),
                );
            }
            self.layer_active = true;
        }
        let inner = window.inner_size();
        let present = match self.options.present {
            PresentMode::Immediate => RenderPresentMode::Immediate,
            PresentMode::Fifo => RenderPresentMode::Fifo,
        };
        let swapchain = Swapchain::new(&gpu, surface, [inner.width, inner.height], present)
            .map_err(|e| e.to_string())?;
        let graph = FrameGraph::new(&gpu, swapchain.size()).map_err(|e| e.to_string())?;
        let ui = EguiLayer::new(&window, &gpu.device, device::SWAPCHAIN_FORMAT);
        let scenario = scenario::create(&self.options, &gpu, swapchain.size())?;
        let source = self.source.take().ok_or("source de corps déjà consommée")?;
        Ok(Running {
            capture: None,
            window,
            gpu,
            swapchain,
            graph,
            ui,
            scenario,
            positions: vec![[0.0; 3]; source.body_count()],
            source,
            rows: Vec::new(),
            gpu_samples: HashMap::new(),
            last_gpu: None,
            frame_times: VecDeque::new(),
            t_start: None,
            skipped: 0,
            last_cpu_frame_ms: 0.0,
            last_cpu_submit_ms: 0.0,
            last_distance_m: 0.0,
        })
    }

    /// Une frame. `Ok(true)` quand le run est terminé et les sorties écrites.
    fn redraw(&mut self) -> Result<bool, String> {
        let frame_start = Instant::now();
        let total_s = self.options.warmup_s + self.options.duration_s;
        let clock = self.clock;
        let (warmup_s, duration_s) = (self.options.warmup_s, self.options.duration_s);
        let running = self.running.as_mut().ok_or("rendu sans fenêtre")?;
        if running
            .t_start
            .is_some_and(|t| t.elapsed().as_secs_f64() >= total_s)
        {
            self.finish()?;
            return Ok(true);
        }
        let Acquired::Frame(surface_texture) = running
            .swapchain
            .acquire(&running.gpu)
            .map_err(|e| e.to_string())?
        else {
            running.skipped += 1;
            return Ok(false);
        };
        if running.t_start.is_none() {
            // Physique démarrée (un premier pas produit) avant la première frame ; l'horloge murale de présentation
            // part de cet instant, donc le fil physique (en avance de `LEAD_S`) ne peut pas être rattrapé.
            running.source.start()?;
        }
        let t_start = *running.t_start.get_or_insert(Instant::now());
        let wall_s = frame_start.duration_since(t_start).as_secs_f64();
        let frame_index = running.rows.len() as u64;
        let t_tdb_s = running
            .scenario
            .fixed_time_tdb_s()
            .unwrap_or_else(|| clock.t_tdb_s(wall_s));
        let clamped = running
            .source
            .positions_at(t_tdb_s, &mut running.positions)?;

        let scenario_frame = running.scenario.update(&ScenarioContext {
            gpu: &running.gpu,
            size: running.swapchain.size(),
            frame_index,
            wall_s,
            t_tdb_s,
            positions_m: &running.positions,
            clamped,
            warmup_s,
            duration_s,
        })?;
        running.last_distance_m = scenario_frame.cam_distance_m;
        let stats = running.ui_stats(t_tdb_s);
        running
            .ui
            .prepare(&running.window, running.swapchain.size(), &stats);
        let body_inputs: Vec<BodyInput<'_>> = scenario_frame
            .bodies
            .iter()
            .map(|b| BodyInput {
                id: &b.id,
                position: b.position,
                radius_m: b.radius_m,
                orientation: b.orientation,
            })
            .collect();
        let inputs = FrameInputs {
            frame_index,
            wall_time_s: wall_s,
            t_tdb_s,
            camera: scenario_frame.camera,
            bodies: &body_inputs,
            objects: &scenario_frame.objects,
        };
        let view = surface_texture
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let ui = &mut running.ui;
        let capture_name = scenario_frame.capture.as_deref();
        if capture_name.is_some() && !running.swapchain.supports_capture() {
            return Err("capture demandée mais la surface n'accepte pas COPY_SRC".to_string());
        }
        let size = running.swapchain.size();
        if capture_name.is_some() && running.capture.as_ref().is_none_or(|c| c.size() != size) {
            running.capture = Some(ScreenCapture::new(&running.gpu.device, size));
        }
        let capture = capture_name
            .and(running.capture.as_ref())
            .map(|c| (&surface_texture.texture, c));
        let report =
            running
                .graph
                .render_with_capture(&running.gpu, &inputs, &view, capture, &mut |slot| {
                    ui.record(slot)
                });
        if let (Some(name), Some(screen)) = (capture_name, running.capture.as_ref()) {
            save_capture(&running.gpu, screen, &self.options.out_dir, name)?;
        }
        running.window.pre_present_notify();
        running.gpu.queue.present(surface_texture);
        let cpu_frame_ms = frame_start.elapsed().as_secs_f64() * 1000.0;

        for sample in report.gpu_samples {
            running.last_gpu = Some(sample.clone());
            running.gpu_samples.insert(sample.frame, sample);
        }
        running.frame_times.push_back(cpu_frame_ms);
        if running.frame_times.len() > FPS_WINDOW {
            running.frame_times.pop_front();
        }
        running.last_cpu_frame_ms = cpu_frame_ms;
        running.last_cpu_submit_ms = report.cpu_submit_ms;
        running.rows.push(FrameRow {
            frame: frame_index,
            t_wall_s: wall_s,
            cpu_frame_ms,
            cpu_submit_ms: report.cpu_submit_ms,
            gpu: None,
            sim_t_tdb_s: t_tdb_s,
            sim_clamped: clamped,
            cam_altitude_m: scenario_frame.cam_altitude_m,
        });
        if frame_index == 0 {
            println!("PANDORA_FIRST_FRAME");
            let _ = std::io::stdout().flush();
        }
        if scenario_frame.done {
            self.finish()?;
            return Ok(true);
        }
        Ok(false)
    }

    /// Fin de run : résultats GPU, fichiers du scénario, destruction ordonnée des ressources GPU, PUIS instantané
    /// de validation (les messages émis à la destruction comptent), `run.json` et `PANDORA_DONE`.
    fn finish(&mut self) -> Result<(), String> {
        let Running {
            window,
            gpu,
            swapchain,
            mut graph,
            ui,
            mut scenario,
            mut source,
            mut rows,
            mut gpu_samples,
            skipped,
            ..
        } = self.running.take().ok_or("fin de run sans fenêtre")?;
        for sample in graph.drain_gpu_samples(&gpu) {
            gpu_samples.insert(sample.frame, sample);
        }
        for row in &mut rows {
            row.gpu = gpu_samples.remove(&row.frame);
        }
        let runner = source.stop();
        let scenario_result = std::fs::create_dir_all(&self.options.out_dir)
            .map_err(|e| format!("création de {} : {e}", self.options.out_dir.display()))
            .and_then(|()| scenario.finish(&self.options.out_dir));
        let resolution = swapchain.size();
        let info = gpu.info.clone();

        // Destruction explicite, des ressources dérivées vers le device.
        drop(scenario);
        drop(ui);
        drop(graph);
        drop(swapchain);
        let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
        drop(gpu);
        drop(window);

        let snapshot = validation::snapshot();
        scenario_result?;
        // Sans physique (zfight, drawcalls) : champs présents, à zéro.
        let runner = runner?.map_or_else(
            || serde_json::json!({ "clampCount": 0, "steps": 0, "busyRatio": 0.0 }),
            |summary| summary.to_json(),
        );
        let scenario_name = format!("{:?}", self.options.scenario).to_lowercase();
        let run_json = serde_json::json!({
            "schema": "pandora-run/1",
            "variant": "rs",
            "gitCommit": metrics::git_commit(),
            "build": if cfg!(debug_assertions) { "debug" } else { "release" },
            "scenario": scenario_name,
            "scene": self.options.scene,
            "durationS": self.options.duration_s,
            "warmupS": self.options.warmup_s,
            "warpYearsPerS": scenario::warp_years_per_s(&self.options),
            "epochTdbS": self.clock.epoch_tdb_s,
            "presentMode": match self.options.present { PresentMode::Immediate => "immediate", PresentMode::Fifo => "fifo" },
            "resolution": resolution,
            "adapter": {
                "name": info.name,
                "vendor": info.vendor,
                "device": info.device,
                "deviceType": format!("{:?}", info.device_type),
                "backend": format!("{:?}", info.backend),
            },
            "driver": { "name": info.driver, "info": info.driver_info },
            "validation": {
                "requested": self.options.validation == Toggle::On,
                "layerActive": self.layer_active,
                "errors": snapshot.errors,
                "warnings": snapshot.warnings,
                "firstMessages": snapshot.first_messages,
            },
            "physics": runner,
            "passes": PASS_NAMES,
            "frames": rows.len(),
            "skippedFrames": skipped,
            "framesWithGpuTimes": rows.iter().filter(|r| r.gpu.is_some()).count(),
        });
        metrics::write_outputs(&self.options.out_dir, &rows, &run_json)?;
        println!("PANDORA_DONE");
        let _ = std::io::stdout().flush();
        Ok(())
    }
}

impl Running {
    fn resize(&mut self, size: [u32; 2]) {
        if size[0] == 0 || size[1] == 0 {
            return;
        }
        self.swapchain.resize(&self.gpu, size);
        self.graph.resize(&self.gpu, self.swapchain.size());
    }

    fn ui_stats(&self, t_tdb_s: f64) -> UiStats {
        let mean_ms = if self.frame_times.is_empty() {
            0.0
        } else {
            self.frame_times.iter().sum::<f64>() / self.frame_times.len() as f64
        };
        let snapshot = validation::snapshot();
        UiStats {
            fps: if mean_ms > 0.0 { 1000.0 / mean_ms } else { 0.0 },
            cpu_frame_ms: self.last_cpu_frame_ms,
            cpu_submit_ms: self.last_cpu_submit_ms,
            gpu_total_ms: self.last_gpu.as_ref().map(|s| s.total_ms),
            gpu_pass_ms: self.last_gpu.as_ref().map(|s| s.pass_ms),
            sim_t_tdb_s: t_tdb_s,
            cam_distance_m: self.last_distance_m,
            clamp_count: self.source.stats().map_or(0, |s| s.clamp_count),
            validation_errors: snapshot.errors,
            validation_warnings: snapshot.warnings,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    #[test]
    fn module_is_declared() {}

    #[test]
    fn options_are_validated_before_opening_a_window() {
        let ok = Options::parse_from(["pandora-proto", "--scenario", "path"]);
        assert!(validate_options(&ok).is_ok());
        let bad = Options::parse_from(["pandora-proto", "--scenario", "path", "--duration-s", "0"]);
        assert!(validate_options(&bad).is_err());
        let reversed = Options::parse_from([
            "pandora-proto",
            "--scenario",
            "path",
            "--warp-years-per-s=-1",
        ]);
        assert!(validate_options(&reversed).is_err());
    }
}
