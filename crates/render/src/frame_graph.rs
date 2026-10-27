//! Graphe de frame à emplacements fixes (porté du prototype, lot R0 ; revu par T-E1 : une passe par emplacement,
//! découpage par corps, zones d'attribution du CPU). Chaque emplacement est rempli par la fonction `create` d'un sous-dossier, ou par une passe
//! vide tant que son lot n'est pas fait ; l'emplacement `ui` est rempli par le `Renderer` via un rappel.
//!
//! Ordre : `atmosphere_lut`, `planets`, `atmosphere`, `stars`, `tonemap`, `ui` (la galaxie factice du prototype est
//! abandonnée, D35).

use std::time::Instant;

use crate::blit::BlitPass;
use crate::device::{DEPTH_FORMAT, GpuContext, HDR_FORMAT, RenderTargets, SWAPCHAIN_FORMAT};
use crate::pass::{
    FrameInputs, FrameTargets, NoopPass, PassError, PassResult, RenderPass, TargetFormats,
};
use crate::planet::PlanetsPass;
use crate::profiling::{Zone, zone};
use crate::submit::stage::{self, Stage};
use crate::timestamps::{self, GpuSample, TimestampProfiler};

/// Ordre d'exécution des passes.
pub const PASS_NAMES: [&str; 6] = [
    "atmosphere_lut",
    "planets",
    "atmosphere",
    "stars",
    "tonemap",
    "ui",
];
/// Indice de l'emplacement `ui`.
pub const UI_SLOT: usize = PASS_NAMES.len() - 1;
const TONEMAP_SLOT: usize = 4;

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

/// Emplacement réservé par `FrameGraph::begin_frame`.
pub struct BegunFrame {
    slot: usize,
    gpu_samples: Option<GpuSample>,
    /// Durée de l'attente des timestamps (ms).
    wait_ms: f64,
}

/// Frame enregistrée, prête à soumettre (`FrameGraph::record` puis `FrameGraph::submit`).
pub struct RecordedFrame {
    commands: Vec<wgpu::CommandBuffer>,
    slot: usize,
    frame_index: u64,
    started: Instant,
    /// Durée de la préparation et de l'enregistrement (ms).
    cpu_record_ms: f64,
    /// Attente CPU des résultats GPU de la frame qui occupait l'emplacement (ms), hors `cpu_record_ms`.
    wait_ms: f64,
    /// Résultats GPU devenus disponibles au début de la frame (frames précédentes).
    gpu_samples: Vec<GpuSample>,
}

/// Résultat du rendu d'une frame.
#[derive(Debug, Clone, Default)]
pub struct FrameReport {
    /// Préparation des passes et des instances, enregistrement des commandes (UI incluse ; sa construction et sa
    /// tessellation, faites avant, sont exclues) : de l'entrée de `record`, après `begin_frame`, à l'entrée de
    /// `submit` (ms).
    pub cpu_record_ms: f64,
    /// Durée de `queue.submit` (ms).
    pub cpu_queue_ms: f64,
    /// `cpu_record_ms + cpu_queue_ms` : définition de `cpu_submit_ms` de la spec 002 (préparation des instances
    /// jusqu'au retour de la soumission ; attentes de relecture et décodage des timestamps exclus).
    pub cpu_submit_ms: f64,
    /// Attente de synchronisation avec le GPU dans `record` (timestamps), exclue des durées CPU actives (ms).
    pub wait_ms: f64,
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

/// Écrit un horodatage dans une zone « wgpu » (appel de l'API wgpu, imbriqué dans la zone « notre code »).
fn write_timestamp(encoder: &mut wgpu::CommandEncoder, query_set: &wgpu::QuerySet, index: u32) {
    let _wgpu = zone(Zone::Wgpu);
    encoder.write_timestamp(query_set, index);
}

pub struct FrameGraph {
    passes: Vec<Box<dyn RenderPass>>,
    targets: RenderTargets,
    profiler: TimestampProfiler,
    formats: TargetFormats,
    blit: BlitPass,
}

impl FrameGraph {
    pub fn new(gpu: &GpuContext, size: [u32; 2]) -> PassResult<Self> {
        let formats = TargetFormats {
            hdr: HDR_FORMAT,
            depth: DEPTH_FORMAT,
            swapchain: SWAPCHAIN_FORMAT,
        };
        // Emplacements encore vides : `atmosphere_lut` et `atmosphere` (R2), `stars` (R3), `tonemap` (R2, remplacé
        // par la copie de secours `blit`). `planets` : passe découpée par corps de T-E1 (`planet/`), R1 y ajoute les
        // textures.
        let mut passes: Vec<Box<dyn RenderPass>> = vec![
            Box::new(NoopPass::new(PASS_NAMES[0])),
            Box::new(PlanetsPass::new(gpu, &formats)?),
            Box::new(NoopPass::new(PASS_NAMES[2])),
            Box::new(NoopPass::new(PASS_NAMES[3])),
            Box::new(NoopPass::new(PASS_NAMES[4])),
        ];
        let targets = RenderTargets::new(&gpu.device, size);
        for pass in &mut passes {
            pass.resize(gpu, targets.size(), &formats);
        }
        let profiler = TimestampProfiler::new(&gpu.device, &gpu.queue);
        let blit = BlitPass::new(gpu, &formats)?;
        Ok(Self {
            passes,
            targets,
            profiler,
            formats,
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

    /// Réserve l'emplacement de la frame et attend les résultats GPU de l'ancienne frame qui l'occupait (timestamps).
    /// C'est une ATTENTE de synchronisation (exclue de l'actif, § 5.2) : l'appelant l'exécute HORS de la zone « notre
    /// code » (`submit.rs`), puis passe le résultat à `record`.
    pub fn begin_frame(&mut self, frame_index: u64) -> BegunFrame {
        let wait_started = Instant::now();
        stage::enter(Stage::TimestampWait);
        let (slot, gpu_samples) = self.profiler.begin_frame(frame_index);
        stage::enter(Stage::Record);
        BegunFrame {
            slot,
            gpu_samples,
            wait_ms: wait_started.elapsed().as_secs_f64() * 1000.0,
        }
    }

    /// `begin_frame` puis `record_begun` : pour les appelants sans zones de profilage (tests).
    pub fn record(
        &mut self,
        gpu: &GpuContext,
        frame: &FrameInputs<'_>,
        swapchain_view: &wgpu::TextureView,
        capture: Option<(&wgpu::Texture, &ScreenCapture)>,
        ui: &mut dyn FnMut(&mut UiSlot<'_>),
    ) -> RecordedFrame {
        let begun = self.begin_frame(frame.frame_index);
        self.record_begun(gpu, frame, swapchain_view, capture, begun, ui)
    }

    /// Prépare et enregistre une frame vers `swapchain_view`, avec copie facultative de l'image tonemappée (avant
    /// l'UI) vers un tampon de relecture : `capture` = (texture de la swapchain, tampon), qui doit avoir l'usage
    /// `COPY_SRC`. Ne soumet pas : `submit` le fait (zones de profilage distinctes, `submit.rs`).
    pub fn record_begun(
        &mut self,
        gpu: &GpuContext,
        frame: &FrameInputs<'_>,
        swapchain_view: &wgpu::TextureView,
        capture: Option<(&wgpu::Texture, &ScreenCapture)>,
        begun: BegunFrame,
        ui: &mut dyn FnMut(&mut UiSlot<'_>),
    ) -> RecordedFrame {
        let BegunFrame {
            slot,
            gpu_samples,
            wait_ms,
        } = begun;

        // Début du chronomètre d'enregistrement : première commande de la frame.
        // Zones (CA-11) : le code de ce fichier compte pour « notre code » (zone ouverte par `submit.rs`) ; chaque
        // appel à l'API wgpu ouvre une zone « wgpu » imbriquée, dont le temps s'ajoute à « wgpu » et se retranche de
        // « notre code » (temps propre des zones).
        let started = Instant::now();
        for pass in &mut self.passes {
            pass.prepare(gpu, frame);
        }
        let mut encoder = {
            let _wgpu = zone(Zone::Wgpu);
            gpu.device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("frame"),
                })
        };
        {
            let _wgpu = zone(Zone::Wgpu);
            self.profiler.encode_deferred_resolve(&mut encoder);
        }
        let query_set = self.profiler.query_set(slot);
        {
            let _wgpu = zone(Zone::Wgpu);
            encoder.write_timestamp(query_set, timestamps::frame_begin());
            Self::clear_targets(&mut encoder, &self.targets, swapchain_view);
        }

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
            write_timestamp(&mut encoder, query_set, begin);
            pass.record(gpu, frame, &frame_targets, &mut encoder);
            if index == TONEMAP_SLOT && pass.is_placeholder() {
                let _wgpu = zone(Zone::Wgpu);
                self.blit
                    .record(gpu, &self.targets.hdr_view, swapchain_view, &mut encoder);
            }
            if let Some((hdr, depth)) = next_states[index] {
                let _wgpu = zone(Zone::Wgpu);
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
            write_timestamp(&mut encoder, query_set, end);
        }
        if let Some((texture, screen)) = capture {
            let _wgpu = zone(Zone::Wgpu);
            screen.record(&mut encoder, texture);
        }
        let mut extra_commands = Vec::new();
        let (begin, end) = timestamps::pass_queries(UI_SLOT);
        write_timestamp(&mut encoder, query_set, begin);
        // egui : le rappel (`record_ui`, `submit.rs`) ouvre lui-même ses zones « wgpu » autour de ses appels wgpu.
        ui(&mut UiSlot {
            gpu,
            encoder: &mut encoder,
            target: swapchain_view,
            size,
            extra_commands: &mut extra_commands,
        });
        write_timestamp(&mut encoder, query_set, end);
        write_timestamp(&mut encoder, query_set, timestamps::frame_end());

        {
            let _wgpu = zone(Zone::Wgpu);
            extra_commands.push(encoder.finish());
        }
        RecordedFrame {
            commands: extra_commands,
            slot,
            frame_index: frame.frame_index,
            started,
            cpu_record_ms: started.elapsed().as_secs_f64() * 1000.0,
            wait_ms,
            gpu_samples: gpu_samples.into_iter().collect(),
        }
    }

    /// Soumet une frame enregistrée par `record`. Ne présente pas.
    pub fn submit(&mut self, gpu: &GpuContext, recorded: RecordedFrame) -> FrameReport {
        let RecordedFrame {
            commands,
            slot,
            frame_index,
            started,
            cpu_record_ms,
            wait_ms,
            mut gpu_samples,
        } = recorded;
        let queue_started = Instant::now();
        let submission = gpu.queue.submit(commands);
        let cpu_queue_ms = queue_started.elapsed().as_secs_f64() * 1000.0;
        let cpu_submit_ms = started.elapsed().as_secs_f64() * 1000.0;
        stage::enter(Stage::Collect);
        {
            // Relecture non bloquante des timestamps (`map_async`, sondage du device) : appels wgpu.
            let _wgpu = zone(Zone::Wgpu);
            self.profiler.after_submit(slot, frame_index, submission);
            gpu_samples.extend(self.profiler.collect());
        }
        FrameReport {
            cpu_record_ms,
            cpu_queue_ms,
            cpu_submit_ms,
            wait_ms,
            gpu_samples,
        }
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
    fn ui_is_the_last_slot() {
        assert_eq!(PASS_NAMES[UI_SLOT], "ui");
        assert_eq!(PASS_NAMES.len(), 6);
        assert_eq!(PASS_NAMES[TONEMAP_SLOT], "tonemap");
    }

    #[test]
    fn no_galaxy_slot() {
        assert!(!PASS_NAMES.contains(&"galaxy"));
    }
}
