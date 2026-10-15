//! Graphe de frame à emplacements fixes (spec § 3.1). Chaque emplacement appelle la fonction `create` d'un
//! sous-dossier ; l'emplacement `ui` est rempli par l'application via un rappel.
//!
//! Ordre : `atmosphere_lut`, `planets`, `atmosphere`, `stars`, `galaxy`, `tonemap`, `ui`.

use std::time::Instant;

use crate::device::{DEPTH_FORMAT, GpuContext, HDR_FORMAT, RenderTargets, SWAPCHAIN_FORMAT};
use crate::pass::{FrameInputs, FrameTargets, RenderPass, TargetFormats};
use crate::timestamps::{self, GpuSample, TimestampProfiler};
use crate::{atmosphere, galaxy, planet, stars, tonemap};

/// Ordre d'exécution des passes (spec § 3.1).
pub const PASS_NAMES: [&str; 7] = [
    "atmosphere_lut",
    "planets",
    "atmosphere",
    "stars",
    "galaxy",
    "tonemap",
    "ui",
];
/// Indice de l'emplacement `ui`.
pub const UI_SLOT: usize = PASS_NAMES.len() - 1;

/// Couleur d'effacement de la swapchain avant le tonemapping.
const SWAPCHAIN_CLEAR: wgpu::Color = wgpu::Color {
    r: 0.02,
    g: 0.02,
    b: 0.03,
    a: 1.0,
};

/// Emplacement `ui` : l'application y enregistre son rendu (egui) sur la swapchain.
pub struct UiSlot<'a> {
    pub gpu: &'a GpuContext,
    pub encoder: &'a mut wgpu::CommandEncoder,
    pub target: &'a wgpu::TextureView,
    pub size: [u32; 2],
    /// Tampons de commandes supplémentaires à soumettre avant celui du graphe.
    pub extra_commands: &'a mut Vec<wgpu::CommandBuffer>,
}

/// Résultat du rendu d'une frame.
#[derive(Debug, Clone, Default)]
pub struct FrameReport {
    /// Temps CPU de préparation, d'enregistrement et de soumission (ms).
    pub cpu_submit_ms: f64,
    /// Résultats GPU devenus disponibles (frames précédentes).
    pub gpu_samples: Vec<GpuSample>,
}

pub struct FrameGraph {
    passes: Vec<Box<dyn RenderPass>>,
    targets: RenderTargets,
    profiler: TimestampProfiler,
    formats: TargetFormats,
}

impl FrameGraph {
    pub fn new(gpu: &GpuContext, size: [u32; 2]) -> Self {
        let formats = TargetFormats {
            hdr: HDR_FORMAT,
            depth: DEPTH_FORMAT,
            swapchain: SWAPCHAIN_FORMAT,
        };
        let (atmosphere_lut, atmosphere_pass) = atmosphere::create_passes(gpu, &formats);
        let mut passes: Vec<Box<dyn RenderPass>> = vec![
            atmosphere_lut,
            planet::create(gpu, &formats),
            atmosphere_pass,
            stars::create(gpu, &formats),
            galaxy::create(gpu, &formats),
            tonemap::create(gpu, &formats),
        ];
        let targets = RenderTargets::new(&gpu.device, size);
        for pass in &mut passes {
            pass.resize(gpu, targets.size(), &formats);
        }
        let profiler = TimestampProfiler::new(&gpu.device, &gpu.queue);
        Self {
            passes,
            targets,
            profiler,
            formats,
        }
    }

    /// Noms des passes dans l'ordre réel du graphe (hors `ui`).
    pub fn pass_names(&self) -> Vec<&'static str> {
        self.passes.iter().map(|p| p.name()).collect()
    }

    pub fn resize(&mut self, gpu: &GpuContext, size: [u32; 2]) {
        self.targets = RenderTargets::new(&gpu.device, size);
        for pass in &mut self.passes {
            pass.resize(gpu, self.targets.size(), &self.formats);
        }
    }

    /// Enregistre et soumet une frame vers `swapchain_view`. Ne présente pas.
    pub fn render(
        &mut self,
        gpu: &GpuContext,
        frame: &FrameInputs<'_>,
        swapchain_view: &wgpu::TextureView,
        ui: &mut dyn FnMut(&mut UiSlot<'_>),
    ) -> FrameReport {
        let started = Instant::now();
        let mut report = FrameReport::default();
        let (slot, old) = self.profiler.begin_frame(&gpu.device, frame.frame_index);
        report.gpu_samples.extend(old);

        for pass in &mut self.passes {
            pass.prepare(gpu, frame);
        }
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frame"),
            });
        let query_set = self.profiler.query_set();
        encoder.write_timestamp(query_set, timestamps::frame_begin());
        Self::clear_targets(&mut encoder, &self.targets, swapchain_view);

        let size = self.targets.size();
        let frame_targets = FrameTargets {
            hdr_view: &self.targets.hdr_view,
            depth_view: &self.targets.depth_view,
            swapchain_view,
            size,
            formats: self.formats,
        };
        for (index, pass) in self.passes.iter_mut().enumerate() {
            let (begin, end) = timestamps::pass_queries(index);
            encoder.write_timestamp(query_set, begin);
            pass.record(gpu, frame, &frame_targets, &mut encoder);
            encoder.write_timestamp(query_set, end);
        }
        let mut extra_commands = Vec::new();
        let (begin, end) = timestamps::pass_queries(UI_SLOT);
        encoder.write_timestamp(query_set, begin);
        ui(&mut UiSlot {
            gpu,
            encoder: &mut encoder,
            target: swapchain_view,
            size,
            extra_commands: &mut extra_commands,
        });
        encoder.write_timestamp(query_set, end);
        encoder.write_timestamp(query_set, timestamps::frame_end());
        self.profiler.resolve(&mut encoder, slot);

        extra_commands.push(encoder.finish());
        gpu.queue.submit(extra_commands);
        self.profiler.after_submit(slot, frame.frame_index);
        report
            .gpu_samples
            .extend(self.profiler.collect(&gpu.device, false));
        report.cpu_submit_ms = started.elapsed().as_secs_f64() * 1000.0;
        report
    }

    /// Attend et retourne tous les résultats GPU encore en vol.
    pub fn drain_gpu_samples(&mut self, gpu: &GpuContext) -> Vec<GpuSample> {
        self.profiler.collect(&gpu.device, true)
    }

    fn clear_targets(
        encoder: &mut wgpu::CommandEncoder,
        targets: &RenderTargets,
        swapchain_view: &wgpu::TextureView,
    ) {
        let color = |view| {
            Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(if std::ptr::eq(view, swapchain_view) {
                        SWAPCHAIN_CLEAR
                    } else {
                        wgpu::Color::BLACK
                    }),
                    store: wgpu::StoreOp::Store,
                },
            })
        };
        let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("clear"),
            color_attachments: &[color(&targets.hdr_view), color(swapchain_view)],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &targets.depth_view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(crate::depth::CLEAR_DEPTH),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_is_declared() {}

    #[test]
    fn ui_is_the_last_slot() {
        assert_eq!(PASS_NAMES[UI_SLOT], "ui");
        assert_eq!(PASS_NAMES.len(), 7);
    }
}
