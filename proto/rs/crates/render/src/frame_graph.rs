//! Graphe de frame à emplacements fixes (spec § 3.1). Chaque emplacement appelle la fonction `create` d'un
//! sous-dossier ; l'emplacement `ui` est rempli par l'application via un rappel.
//!
//! Ordre : `atmosphere_lut`, `planets`, `atmosphere`, `stars`, `galaxy`, `tonemap`, `ui`.

use std::time::Instant;

use crate::blit::BlitPass;
use crate::device::{DEPTH_FORMAT, GpuContext, HDR_FORMAT, RenderTargets, SWAPCHAIN_FORMAT};
use crate::geometry::GeometryRenderer;
use crate::pass::{FrameInputs, FrameTargets, PassError, PassResult, RenderPass, TargetFormats};
use crate::timestamps::{self, GpuSample, TimestampProfiler};
use crate::{galaxy, planet, stars};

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
/// Indice de l'emplacement `planets` : la géométrie de test des scénarios est dessinée juste avant (même intervalle
/// de timestamps, `gpu_planets_ms` l'inclut).
const PLANETS_SLOT: usize = 1;
const TONEMAP_SLOT: usize = 5;

/// États (HDR, profondeur) dans lesquels la première commande de chaque emplacement utilise les cibles partagées.
/// `None` : l'emplacement n'a pas de besoin propre (LUT en calcul, passes vides, UI sur la swapchain).
type EntryState = Option<(wgpu::TextureUses, Option<wgpu::TextureUses>)>;
const ENTRY_STATES: [EntryState; PASS_NAMES.len()] = [
    None,
    Some((
        wgpu::TextureUses::COLOR_TARGET,
        Some(wgpu::TextureUses::DEPTH_STENCIL_WRITE),
    )),
    // `atmosphere` commence par copier la cible HDR, puis lit la profondeur comme texture.
    Some((
        wgpu::TextureUses::COPY_SRC,
        Some(wgpu::TextureUses::RESOURCE),
    )),
    None,
    None,
    Some((wgpu::TextureUses::RESOURCE, None)),
    None,
];

/// État d'entrée de la prochaine passe non vide après `slot` : la barrière correspondante est émise AVANT l'horodatage
/// de fin de `slot` (wgpu ne l'émet sinon qu'à la première commande de la passe suivante, donc après cet horodatage, et
/// son coût serait imputé à la passe suivante).
fn next_entry_state(passes: &[Box<dyn RenderPass>], slot: usize) -> EntryState {
    (slot + 1..PASS_NAMES.len())
        .find(|&next| passes.get(next).is_none_or(|p| !p.is_placeholder()))
        .and_then(|next| ENTRY_STATES[next])
}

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
    /// De la préparation des passes et des instances (début de `render_with_capture`, après `begin_frame`) au retour
    /// de `queue.submit` (ms) ; enregistrement GPU de l'UI inclus (sa construction et sa tessellation, faites avant,
    /// sont exclues), attentes de relecture et décodage des timestamps exclus.
    pub cpu_submit_ms: f64,
    /// Résultats GPU devenus disponibles (frames précédentes).
    pub gpu_samples: Vec<GpuSample>,
}

/// Relecture CPU d'une image de la swapchain (captures PNG des scénarios). Hors du chemin mesuré : créée et lue
/// seulement pour les frames capturées.
pub struct ScreenCapture {
    buffer: wgpu::Buffer,
    size: [u32; 2],
    padded_row_bytes: u32,
}

impl ScreenCapture {
    pub fn new(device: &wgpu::Device, size: [u32; 2]) -> Self {
        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let padded_row_bytes = (size[0] * 4).div_ceil(align) * align;
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("screen_capture"),
            size: u64::from(padded_row_bytes) * u64::from(size[1]),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        Self {
            buffer,
            size,
            padded_row_bytes,
        }
    }

    pub fn size(&self) -> [u32; 2] {
        self.size
    }

    fn record(&self, encoder: &mut wgpu::CommandEncoder, texture: &wgpu::Texture) {
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &self.buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(self.padded_row_bytes),
                    rows_per_image: Some(self.size[1]),
                },
            },
            wgpu::Extent3d {
                width: self.size[0],
                height: self.size[1],
                depth_or_array_layers: 1,
            },
        );
    }

    /// Attend la fin du GPU (au plus `GPU_WAIT_TIMEOUT`) et retourne l'image en RGBA8 (la swapchain est BGRA8).
    pub fn read_rgba(&self, gpu: &GpuContext) -> PassResult<Vec<u8>> {
        let (sender, receiver) = std::sync::mpsc::channel();
        self.buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                let _ = sender.send(result);
            });
        gpu.device
            .poll(wgpu::PollType::Wait {
                submission_index: None,
                timeout: Some(crate::device::GPU_WAIT_TIMEOUT),
            })
            .map_err(|e| PassError(format!("attente GPU (capture) : {e}")))?;
        receiver
            .recv()
            .map_err(|e| PassError(format!("relecture : {e}")))?
            .map_err(|e| PassError(format!("mappage : {e}")))?;
        let row = self.size[0] as usize * 4;
        let mut pixels = Vec::with_capacity(row * self.size[1] as usize);
        {
            let mapped = self
                .buffer
                .slice(..)
                .get_mapped_range()
                .map_err(|e| PassError(format!("plage mappée : {e}")))?;
            for y in 0..self.size[1] as usize {
                let start = y * self.padded_row_bytes as usize;
                for px in mapped[start..start + row].as_chunks::<4>().0 {
                    pixels.extend_from_slice(&[px[2], px[1], px[0], 255]);
                }
            }
        }
        self.buffer.unmap();
        Ok(pixels)
    }
}

pub struct FrameGraph {
    passes: Vec<Box<dyn RenderPass>>,
    targets: RenderTargets,
    profiler: TimestampProfiler,
    formats: TargetFormats,
    geometry: GeometryRenderer,
    blit: BlitPass,
}

impl FrameGraph {
    pub fn new(gpu: &GpuContext, size: [u32; 2]) -> PassResult<Self> {
        let formats = TargetFormats {
            hdr: HDR_FORMAT,
            depth: DEPTH_FORMAT,
            swapchain: SWAPCHAIN_FORMAT,
        };
        let g3 = planet::create_g3_passes(gpu, &formats)?;
        let mut passes: Vec<Box<dyn RenderPass>> = vec![
            g3.atmosphere_lut,
            g3.planets,
            g3.atmosphere,
            stars::create(gpu, &formats)?,
            galaxy::create(gpu, &formats)?,
            g3.tonemap,
        ];
        let targets = RenderTargets::new(&gpu.device, size);
        for pass in &mut passes {
            pass.resize(gpu, targets.size(), &formats);
        }
        let profiler = TimestampProfiler::new(&gpu.device, &gpu.queue);
        let geometry = GeometryRenderer::new(gpu, HDR_FORMAT)?;
        let blit = BlitPass::new(gpu, &formats)?;
        Ok(Self {
            passes,
            targets,
            profiler,
            formats,
            geometry,
            blit,
        })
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
        self.render_with_capture(gpu, frame, swapchain_view, None, ui)
    }

    /// Comme `render`, avec copie facultative de l'image tonemappée (avant l'UI) vers un tampon de relecture :
    /// `capture` = (texture de la swapchain, tampon). La texture doit avoir l'usage `COPY_SRC`.
    pub fn render_with_capture(
        &mut self,
        gpu: &GpuContext,
        frame: &FrameInputs<'_>,
        swapchain_view: &wgpu::TextureView,
        capture: Option<(&wgpu::Texture, &ScreenCapture)>,
        ui: &mut dyn FnMut(&mut UiSlot<'_>),
    ) -> FrameReport {
        let mut report = FrameReport::default();
        let (slot, old) = self.profiler.begin_frame(frame.frame_index);
        report.gpu_samples.extend(old);

        // Début du chronomètre de soumission : première commande de la frame.
        let started = Instant::now();
        for pass in &mut self.passes {
            pass.prepare(gpu, frame);
        }
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frame"),
            });
        self.profiler.encode_deferred_resolve(&mut encoder);
        let query_set = self.profiler.query_set(slot);
        encoder.write_timestamp(query_set, timestamps::frame_begin());
        Self::clear_targets(&mut encoder, &self.targets, swapchain_view);

        let size = self.targets.size();
        let frame_targets = FrameTargets {
            hdr_texture: &self.targets.hdr,
            hdr_view: &self.targets.hdr_view,
            depth_view: &self.targets.depth_view,
            swapchain_view,
            size,
            formats: self.formats,
        };
        let next_states: Vec<EntryState> = (0..self.passes.len())
            .map(|index| next_entry_state(&self.passes, index))
            .collect();
        for (index, pass) in self.passes.iter_mut().enumerate() {
            let (begin, end) = timestamps::pass_queries(index);
            encoder.write_timestamp(query_set, begin);
            if index == PLANETS_SLOT && !frame.objects.is_empty() {
                self.geometry.prepare(gpu, &frame.camera, frame.objects);
                Self::draw_geometry(&self.geometry, &mut encoder, &frame_targets);
            }
            pass.record(gpu, frame, &frame_targets, &mut encoder);
            if index == TONEMAP_SLOT && pass.is_placeholder() {
                self.blit
                    .record(gpu, &self.targets.hdr_view, swapchain_view, &mut encoder);
            }
            if let Some((hdr, depth)) = next_states[index] {
                let transition = |texture, state| wgpu::TextureTransition {
                    texture,
                    selector: None,
                    state,
                };
                let depth_transition = depth.map(|state| transition(&self.targets.depth, state));
                encoder.transition_resources(
                    std::iter::empty(),
                    std::iter::once(transition(&self.targets.hdr, hdr)).chain(depth_transition),
                );
            }
            encoder.write_timestamp(query_set, end);
        }
        if let Some((texture, screen)) = capture {
            screen.record(&mut encoder, texture);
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

        extra_commands.push(encoder.finish());
        let submission = gpu.queue.submit(extra_commands);
        report.cpu_submit_ms = started.elapsed().as_secs_f64() * 1000.0;
        self.profiler
            .after_submit(slot, frame.frame_index, submission);
        report.gpu_samples.extend(self.profiler.collect());
        report
    }

    fn draw_geometry(
        geometry: &GeometryRenderer,
        encoder: &mut wgpu::CommandEncoder,
        targets: &FrameTargets<'_>,
    ) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("geometry"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: targets.hdr_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: targets.depth_view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        geometry.draw(&mut pass);
    }

    /// Attend et retourne tous les résultats GPU encore en vol.
    pub fn drain_gpu_samples(&mut self, _gpu: &GpuContext) -> Vec<GpuSample> {
        self.profiler.drain()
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
                        wgpu::Color::TRANSPARENT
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
