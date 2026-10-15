//! Panneau d'UI de mesure egui (F2) : fps, temps CPU de frame, temps GPU par passe, temps TDB simulé,
//! distance caméra (m, notation scientifique), compteur de bornages d'horloge.

use pandora_render::frame_graph::{PASS_NAMES, UiSlot};
use winit::event::WindowEvent;
use winit::window::Window;

/// Valeurs affichées (issues des frames précédentes).
#[derive(Debug, Clone, Default)]
pub struct UiStats {
    pub fps: f64,
    pub cpu_frame_ms: f64,
    pub cpu_submit_ms: f64,
    pub gpu_total_ms: Option<f64>,
    pub gpu_pass_ms: Option<[f64; PASS_NAMES.len()]>,
    pub sim_t_tdb_s: f64,
    pub cam_distance_m: f64,
    pub clamp_count: u64,
    pub validation_errors: u64,
    pub validation_warnings: u64,
}

/// Texte de la distance caméra en notation scientifique.
pub fn format_distance_m(distance_m: f64) -> String {
    format!("{distance_m:.3e} m")
}

struct Prepared {
    jobs: Vec<egui::ClippedPrimitive>,
    textures: egui::TexturesDelta,
    screen: egui_wgpu::ScreenDescriptor,
}

pub struct EguiLayer {
    ctx: egui::Context,
    state: egui_winit::State,
    renderer: egui_wgpu::Renderer,
    prepared: Option<Prepared>,
}

impl EguiLayer {
    pub fn new(window: &Window, device: &wgpu::Device, target_format: wgpu::TextureFormat) -> Self {
        let ctx = egui::Context::default();
        let state = egui_winit::State::new(
            ctx.clone(),
            egui::ViewportId::ROOT,
            window,
            Some(window.scale_factor() as f32),
            window.theme(),
            None,
        );
        let renderer =
            egui_wgpu::Renderer::new(device, target_format, egui_wgpu::RendererOptions::default());
        Self {
            ctx,
            state,
            renderer,
            prepared: None,
        }
    }

    pub fn on_window_event(&mut self, window: &Window, event: &WindowEvent) {
        let _ = self.state.on_window_event(window, event);
    }

    /// Construit l'interface de la frame (CPU) ; `record` l'enregistre ensuite dans l'emplacement `ui`.
    pub fn prepare(&mut self, window: &Window, size: [u32; 2], stats: &UiStats) {
        let raw = self.state.take_egui_input(window);
        let output = self.ctx.run_ui(raw, |ui| draw_panel(ui.ctx(), stats));
        self.state
            .handle_platform_output(window, output.platform_output);
        let pixels_per_point = output.pixels_per_point;
        self.prepared = Some(Prepared {
            jobs: self.ctx.tessellate(output.shapes, pixels_per_point),
            textures: output.textures_delta,
            screen: egui_wgpu::ScreenDescriptor {
                size_in_pixels: size,
                pixels_per_point,
            },
        });
    }

    /// Enregistre le rendu egui sur la swapchain (emplacement `ui` du graphe).
    pub fn record(&mut self, slot: &mut UiSlot<'_>) {
        let Some(mut prepared) = self.prepared.take() else {
            return;
        };
        let (device, queue) = (&slot.gpu.device, &slot.gpu.queue);
        for (id, deltas) in std::mem::take(&mut prepared.textures.set) {
            for delta in &deltas {
                self.renderer.update_texture(device, queue, id, delta);
            }
        }
        let extra = self.renderer.update_buffers(
            device,
            queue,
            slot.encoder,
            &prepared.jobs,
            &prepared.screen,
        );
        slot.extra_commands.extend(extra);
        {
            let mut pass = slot
                .encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("egui"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: slot.target,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                })
                .forget_lifetime();
            self.renderer
                .render(&mut pass, &prepared.jobs, &prepared.screen);
        }
        for id in &prepared.textures.free {
            self.renderer.free_texture(id);
        }
    }
}

fn draw_panel(ctx: &egui::Context, stats: &UiStats) {
    egui::Window::new("Mesures")
        .default_pos([12.0, 12.0])
        .resizable(false)
        .show(ctx, |ui| {
            ui.monospace(format!("fps            {:8.1}", stats.fps));
            ui.monospace(format!("CPU frame      {:8.3} ms", stats.cpu_frame_ms));
            ui.monospace(format!("CPU soumission {:8.3} ms", stats.cpu_submit_ms));
            match (stats.gpu_total_ms, stats.gpu_pass_ms) {
                (Some(total), Some(passes)) => {
                    ui.monospace(format!("GPU total      {total:8.3} ms"));
                    for (name, ms) in PASS_NAMES.iter().zip(passes) {
                        ui.monospace(format!("  {name:<15}{ms:8.3} ms"));
                    }
                }
                _ => {
                    ui.monospace("GPU            (en attente)");
                }
            }
            ui.monospace(format!("TDB simulé     {:.3} s", stats.sim_t_tdb_s));
            ui.monospace(format!(
                "distance cam.  {}",
                format_distance_m(stats.cam_distance_m)
            ));
            ui.monospace(format!("bornages       {}", stats.clamp_count));
            ui.monospace(format!(
                "validation     {} err / {} avert.",
                stats.validation_errors, stats.validation_warnings
            ));
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_is_declared() {}

    #[test]
    fn distance_uses_scientific_notation() {
        assert_eq!(format_distance_m(1.496e11), "1.496e11 m");
        assert_eq!(format_distance_m(2.0), "2.000e0 m");
    }
}
