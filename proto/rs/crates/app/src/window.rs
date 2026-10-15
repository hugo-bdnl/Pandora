//! Fenêtre winit, boucle d'événements et boucle de frame mesurée (F1, F2, § 4.3).
//!
//! G1 : fenêtre vide mesurée. La durée totale d'un run est `warmup + duration` ; toutes les frames sont écrites
//! dans `frames.csv` (le harnais exclut la chauffe d'après `t_wall_s` et `warmupS` de `run.json`).

use std::collections::{HashMap, VecDeque};
use std::io::Write as _;
use std::sync::Arc;
use std::time::Instant;

use glam::{Mat4, Vec3};
use pandora_coords::UniversePos;
use pandora_render::device::{Acquired, GpuContext, PresentMode as RenderPresentMode, Swapchain};
use pandora_render::frame_graph::{FrameGraph, PASS_NAMES};
use pandora_render::pass::{BodyInput, CameraInput, FrameInputs};
use pandora_render::timestamps::GpuSample;
use pandora_render::{device, validation};
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId};

use crate::cli::{Options, PresentMode, Toggle};
use crate::metrics::{self, FrameRow};
use crate::sim_clock::{SimClock, clock_for_scene};
use crate::ui::{EguiLayer, UiStats};

/// Zone client imposée (F1).
pub const CLIENT_SIZE: [u32; 2] = [1920, 1080];
const FPS_WINDOW: usize = 120;

/// Ouvre la fenêtre, exécute le run et écrit les sorties. Retourne une erreur lisible en cas d'échec.
pub fn run(options: Options) -> Result<(), String> {
    validate_options(&options)?;
    let clock = clock_for_scene(&options.scene, options.warp_years_per_s)?;
    let validation_on = options.validation == Toggle::On;
    validation::install();
    let instance = device::create_instance(validation_on);
    let event_loop = EventLoop::new().map_err(|e| format!("boucle d'événements : {e}"))?;
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = App {
        options,
        clock,
        instance: Some(instance),
        running: None,
        error: None,
    };
    event_loop
        .run_app(&mut app)
        .map_err(|e| format!("boucle d'événements : {e}"))?;
    app.error.map_or(Ok(()), Err)
}

fn validate_options(options: &Options) -> Result<(), String> {
    let finite_positive = |v: f64| v.is_finite() && v > 0.0;
    if !finite_positive(options.duration_s) {
        return Err(format!("--duration-s invalide : {}", options.duration_s));
    }
    if !(options.warmup_s.is_finite() && options.warmup_s >= 0.0) {
        return Err(format!("--warmup-s invalide : {}", options.warmup_s));
    }
    if !options.warp_years_per_s.is_finite() {
        return Err(format!(
            "--warp-years-per-s invalide : {}",
            options.warp_years_per_s
        ));
    }
    Ok(())
}

struct App {
    options: Options,
    clock: SimClock,
    instance: Option<wgpu::Instance>,
    running: Option<Running>,
    error: Option<String>,
}

struct Running {
    window: Arc<Window>,
    gpu: GpuContext,
    swapchain: Swapchain,
    graph: FrameGraph,
    ui: EguiLayer,
    rows: Vec<FrameRow>,
    gpu_samples: HashMap<u64, GpuSample>,
    last_gpu: Option<GpuSample>,
    frame_times: VecDeque<f64>,
    t_start: Option<Instant>,
    skipped: u64,
    last_cpu_frame_ms: f64,
    last_cpu_submit_ms: f64,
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
        match event {
            WindowEvent::CloseRequested => {
                self.fail(event_loop, "fenêtre fermée avant la fin du run".into())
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

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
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
        let inner = window.inner_size();
        let present = match self.options.present {
            PresentMode::Immediate => RenderPresentMode::Immediate,
            PresentMode::Fifo => RenderPresentMode::Fifo,
        };
        let swapchain = Swapchain::new(&gpu, surface, [inner.width, inner.height], present)
            .map_err(|e| e.to_string())?;
        let graph = FrameGraph::new(&gpu, swapchain.size());
        let ui = EguiLayer::new(&window, &gpu.device, device::SWAPCHAIN_FORMAT);
        Ok(Running {
            window,
            gpu,
            swapchain,
            graph,
            ui,
            rows: Vec::new(),
            gpu_samples: HashMap::new(),
            last_gpu: None,
            frame_times: VecDeque::new(),
            t_start: None,
            skipped: 0,
            last_cpu_frame_ms: 0.0,
            last_cpu_submit_ms: 0.0,
        })
    }

    /// Une frame. `Ok(true)` quand le run est terminé et les sorties écrites.
    fn redraw(&mut self) -> Result<bool, String> {
        let frame_start = Instant::now();
        let total_s = self.options.warmup_s + self.options.duration_s;
        let clock = self.clock;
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
        let t_start = *running.t_start.get_or_insert(frame_start);
        let wall_s = frame_start.duration_since(t_start).as_secs_f64();
        let frame_index = running.rows.len() as u64;
        let t_tdb_s = clock.t_tdb_s(wall_s);

        let stats = running.ui_stats(t_tdb_s);
        running
            .ui
            .prepare(&running.window, running.swapchain.size(), &stats);
        let inputs = FrameInputs {
            frame_index,
            wall_time_s: wall_s,
            t_tdb_s,
            camera: identity_camera(),
            bodies: &[] as &[BodyInput<'_>],
        };
        let view = surface_texture
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let ui = &mut running.ui;
        let report = running
            .graph
            .render(&running.gpu, &inputs, &view, &mut |slot| ui.record(slot));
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
            sim_clamped: false,
            cam_altitude_m: 0.0,
        });
        if frame_index == 0 {
            println!("PANDORA_FIRST_FRAME");
            let _ = std::io::stdout().flush();
        }
        Ok(false)
    }

    fn finish(&mut self) -> Result<(), String> {
        let running = self.running.as_mut().ok_or("fin de run sans fenêtre")?;
        for sample in running.graph.drain_gpu_samples(&running.gpu) {
            running.gpu_samples.insert(sample.frame, sample);
        }
        for row in &mut running.rows {
            row.gpu = running.gpu_samples.remove(&row.frame);
        }
        let snapshot = validation::snapshot();
        let info = &running.gpu.info;
        let run_json = serde_json::json!({
            "variant": "rs",
            "gitCommit": metrics::git_commit(),
            "build": if cfg!(debug_assertions) { "debug" } else { "release" },
            "scenario": format!("{:?}", self.options.scenario).to_lowercase(),
            "scene": self.options.scene,
            "durationS": self.options.duration_s,
            "warmupS": self.options.warmup_s,
            "warpYearsPerS": self.options.warp_years_per_s,
            "epochTdbS": self.clock.epoch_tdb_s,
            "presentMode": match self.options.present { PresentMode::Immediate => "immediate", PresentMode::Fifo => "fifo" },
            "resolution": running.swapchain.size(),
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
                "errors": snapshot.errors,
                "warnings": snapshot.warnings,
                "firstMessages": snapshot.first_messages,
            },
            "passes": PASS_NAMES,
            "frames": running.rows.len(),
            "skippedFrames": running.skipped,
            "framesWithGpuTimes": running.rows.iter().filter(|r| r.gpu.is_some()).count(),
        });
        metrics::write_outputs(&self.options.out_dir, &running.rows, &run_json)?;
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
            cam_distance_m: 0.0,
            clamp_count: 0,
            validation_errors: snapshot.errors,
            validation_warnings: snapshot.warnings,
        }
    }
}

/// Caméra neutre de G1 (remplacée par la caméra relative de G2).
fn identity_camera() -> CameraInput {
    CameraInput::new(
        UniversePos {
            cell: [0; 3],
            offset_m: [0.0; 3],
        },
        Mat4::IDENTITY,
        Mat4::IDENTITY,
        Vec3::NEG_Z,
        std::f32::consts::FRAC_PI_3,
        0.05,
    )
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
    }

    #[test]
    fn identity_camera_looks_down_minus_z() {
        assert_eq!(identity_camera().forward, Vec3::NEG_Z);
    }
}
