//! Graphe de frame à emplacements fixes (porté du prototype, lot R0 ; revu par T-E1 : une passe par emplacement,
//! découpage par corps, zones d'attribution du CPU). Chaque emplacement est rempli par la fonction `create` d'un sous-dossier, ou par une passe
//! vide tant que son lot n'est pas fait ; l'emplacement `ui` est rempli par le `Renderer` via un rappel.
//!
//! Acquisition tardive (D46) : les emplacements avant `tonemap` n'écrivent que la cible HDR et la profondeur ; ils sont
//! enregistrés (premier encodeur) AVANT l'acquisition de la swapchain, `tonemap` et `ui` après (second encodeur), et les
//! deux tampons partent dans UNE soumission. Soumettre la scène avant l'acquisition a été mesuré (T-E4b) et est plus
//! lent (-8 % de fps : l'acquisition attend alors ~1 ms de plus) ; seul l'enregistrement recouvre l'attente.
//!
//! Ordre : `atmosphere_lut`, `planets`, `atmosphere`, `stars`, `overlay`, `tonemap`, `ui` (la galaxie factice du prototype est
//! abandonnée, D35).

use std::sync::Arc;
use std::time::Instant;

use crate::atmosphere::{AtmosphereLutPass, AtmospherePass, AtmosphereResources};
use crate::blit::BlitPass;
use crate::device::{DEPTH_FORMAT, GpuContext, HDR_FORMAT, RenderTargets, SWAPCHAIN_FORMAT};
use crate::finisher::{Finisher, Finishing};
use crate::markers::overlay::OverlayPass;
use crate::pass::{FrameInputs, FrameTargets, PassError, PassResult, RenderPass, TargetFormats};
use crate::planet::PlanetsPass;
use crate::profiling::{Zone, zone};
use crate::stars::StarsPass;
use crate::submit::stage::{self, Stage};
use crate::timestamps::{self, GpuSample, TimestampProfiler};
use crate::tonemap::{ExposureBuffer, PostSettings, TonemapPass};

/// Ordre d'exécution des passes.
pub const PASS_NAMES: [&str; 7] = [
    "atmosphere_lut",
    "planets",
    "atmosphere",
    "stars",
    "overlay",
    "tonemap",
    "ui",
];
/// Indice de l'emplacement `ui`.
pub const UI_SLOT: usize = PASS_NAMES.len() - 1;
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
    // `stars` : sources ponctuelles ajoutées à la cible HDR, profondeur testée sans écriture.
    Some((
        wgpu::TextureUses::COLOR_TARGET,
        Some(wgpu::TextureUses::DEPTH_STENCIL_READ),
    )),
    // `overlay` : points et marqueurs, HDR en cible ; la profondeur n'est que lue (test des points contre les planètes).
    Some((
        wgpu::TextureUses::COLOR_TARGET,
        Some(wgpu::TextureUses::DEPTH_STENCIL_READ),
    )),
    Some((wgpu::TextureUses::RESOURCE, None)),
    None,
];

/// État d'entrée de la prochaine passe non vide après `slot` : la barrière correspondante est émise AVANT l'horodatage
/// de fin de `slot` (wgpu ne l'émet sinon qu'à la première commande de la passe suivante, donc après cet horodatage, et
/// son coût serait imputé à la passe suivante).
fn next_entry_state(passes: &[Box<dyn RenderPass>], slot: usize) -> EntryState {
    (slot + 1..PASS_NAMES.len())
        .find(|&next| passes.get(next).is_none_or(|p| p.will_record()))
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

/// Première moitié de la frame enregistrée (D46) : passes qui n'écrivent que la cible HDR et la profondeur
/// (emplacements avant `tonemap`). Ne dépend pas de l'image de la swapchain, donc enregistrée AVANT son acquisition.
/// Pas soumise : voir `FrameGraph::record_scene`.
pub struct SceneFrame {
    /// Fermés sur le fil `scene-finish` pendant l'acquisition de la swapchain.
    commands: Finishing,
    slot: usize,
    frame_index: u64,
    /// Durée de la préparation et de l'enregistrement (ms).
    cpu_record_ms: f64,
    wait_ms: f64,
    gpu_samples: Vec<GpuSample>,
}

impl SceneFrame {
    /// Attente des timestamps de la frame (ms), exclue du CPU actif.
    pub fn wait_ms(&self) -> f64 {
        self.wait_ms
    }
}

/// Frame enregistrée, prête à soumettre (`FrameGraph::record_final` puis `FrameGraph::submit`).
pub struct RecordedFrame {
    commands: Vec<wgpu::CommandBuffer>,
    slot: usize,
    frame_index: u64,
    /// Durée de l'enregistrement des deux moitiés (ms).
    cpu_record_ms: f64,
    wait_ms: f64,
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

/// Format de la couche de glyphes d'interface (valeurs d'affichage prémultipliées).
const GLYPH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

fn make_glyph_layer(device: &wgpu::Device, size: [u32; 2]) -> (wgpu::Texture, wgpu::TextureView) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("glyph-layer"),
        size: wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: GLYPH_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (texture, view)
}

pub struct FrameGraph {
    passes: Vec<Box<dyn RenderPass>>,
    surfaces: crate::planet::surface::SurfaceHub,
    targets: RenderTargets,
    settings: Arc<PostSettings>,
    exposure: ExposureBuffer,
    glyph_layer: (wgpu::Texture, wgpu::TextureView),
    profiler: TimestampProfiler,
    formats: TargetFormats,
    blit: BlitPass,
    finisher: Finisher,
}

impl FrameGraph {
    pub fn new(gpu: &GpuContext, size: [u32; 2]) -> PassResult<Self> {
        Self::with_assets(gpu, size, None)
    }

    /// Comme `new`, et charge les textures `<assets>/textures/*.ktx2` dans la passe `planets` (lot R1). Un dossier
    /// absent ou un fichier refusé n'est pas une erreur : les corps concernés gardent leur aspect uni.
    pub fn with_assets(
        gpu: &GpuContext,
        size: [u32; 2],
        assets: Option<&std::path::Path>,
    ) -> PassResult<Self> {
        Self::with_atmosphere(gpu, size, assets, crate::atmosphere::EARTH)
    }

    /// Comme `with_assets`, avec une atmosphère de paramètres donnés (banc B6 : contrôle à albédo du sol nul).
    pub fn with_atmosphere(
        gpu: &GpuContext,
        size: [u32; 2],
        assets: Option<&std::path::Path>,
        atmosphere_def: crate::atmosphere::AtmosphereDef,
    ) -> PassResult<Self> {
        let formats = TargetFormats {
            hdr: HDR_FORMAT,
            depth: DEPTH_FORMAT,
            swapchain: SWAPCHAIN_FORMAT,
        };
        // Emplacements encore vides : `atmosphere_lut` et `atmosphere` (R2). `planets` : passe découpée par corps de
        // T-E1 (`planet/`), R1 y ajoute les textures. `stars` : sources ponctuelles (Soleil réduit, R2 ; catalogue, R3).
        // `tonemap` : exposition, bloom, tonemapping (R2) ; `overlay` dessine dans la couche de glyphes qu'il compose.
        let settings = Arc::new(PostSettings::default());
        let exposure = ExposureBuffer::new(&gpu.device);
        let glyph_formats = TargetFormats {
            hdr: GLYPH_FORMAT,
            ..formats
        };
        let atmosphere = Arc::new(AtmosphereResources::new(gpu, atmosphere_def));
        let mut planets = PlanetsPass::new(gpu, &formats)?;
        if let Some(assets) = assets {
            planets.load_textures(gpu, &assets.join("textures"));
        }
        planets.set_ground_illumination(gpu, atmosphere.ground_illumination_view());
        planets.set_settings(Arc::clone(&settings));
        let surfaces = planets.surface_hub();
        let mut atmosphere_pass = AtmospherePass::new(gpu, &formats, Arc::clone(&atmosphere))?;
        atmosphere_pass.set_settings(Arc::clone(&settings));
        let mut passes: Vec<Box<dyn RenderPass>> = vec![
            Box::new(AtmosphereLutPass::new(gpu, Arc::clone(&atmosphere))?),
            Box::new(planets),
            Box::new(atmosphere_pass),
            Box::new(StarsPass::new(gpu, &formats, Arc::clone(&settings))?),
            Box::new(OverlayPass::new(gpu, &glyph_formats)?),
            Box::new(TonemapPass::new(
                gpu,
                &formats,
                exposure.clone(),
                Arc::clone(&settings),
            )?),
        ];
        let targets = RenderTargets::new(&gpu.device, size);
        let glyph_layer = make_glyph_layer(&gpu.device, targets.size());
        for pass in &mut passes {
            pass.resize(gpu, targets.size(), &formats);
            pass.set_glyph_layer(&glyph_layer.1);
        }
        let profiler = TimestampProfiler::new(&gpu.device, &gpu.queue);
        let blit = BlitPass::new(gpu, &formats)?;
        Ok(Self {
            passes,
            surfaces,
            targets,
            settings,
            exposure,
            glyph_layer,
            profiler,
            formats,
            blit,
            finisher: Finisher::new(),
        })
    }

    /// Noms des passes dans l'ordre réel du graphe (hors `ui`).
    pub fn pass_names(&self) -> Vec<&'static str> {
        self.passes.iter().map(|p| p.name()).collect()
    }

    pub fn resize(&mut self, gpu: &GpuContext, size: [u32; 2]) {
        self.targets = RenderTargets::new(&gpu.device, size);
        self.glyph_layer = make_glyph_layer(&gpu.device, self.targets.size());
        for pass in &mut self.passes {
            pass.resize(gpu, self.targets.size(), &self.formats);
            pass.set_glyph_layer(&self.glyph_layer.1);
        }
    }

    /// Point d'entrée des surfaces générées (passe `planets`).
    pub fn surface_hub(&self) -> crate::planet::surface::SurfaceHub {
        self.surfaces.clone()
    }

    /// Réglages de l'appareil (compensation d'exposition, bloom), modifiables depuis un autre fil.
    pub fn settings(&self) -> &Arc<PostSettings> {
        &self.settings
    }

    /// Tampon d'état de l'exposition de la frame (relecture de diagnostic : `ExposureBuffer::read`).
    pub fn exposure(&self) -> &ExposureBuffer {
        &self.exposure
    }

    /// Cible HDR (luminance x pré-exposition, `Rgba32Float`, ADR-0026) : relecture des tests et des mesures.
    pub fn hdr_texture(&self) -> &wgpu::Texture {
        &self.targets.hdr
    }

    /// Enregistre un matériau de substitution (albédo uniforme, bande d'anneaux) pour `key` : bancs de mesure (B6, anneaux).
    pub fn register_material(
        &mut self,
        gpu: &GpuContext,
        key: &str,
        albedo: Option<&crate::planet::texture::TextureImage>,
        rings: Option<(
            crate::rings::RingSpec,
            &crate::planet::texture::TextureImage,
        )>,
    ) {
        for pass in &mut self.passes {
            pass.register_material(gpu, key, albedo, rings);
        }
    }

    /// Remplace les étoiles de la passe `stars`.
    pub fn set_stars(
        &mut self,
        gpu: &GpuContext,
        origin: pandora_coords::UniversePos,
        stars: &[crate::frame::StarDraw],
    ) {
        for pass in &mut self.passes {
            pass.set_stars(gpu, origin, stars);
        }
    }

    /// Aperçu d'orbite du créateur (EF-49), valable jusqu'au prochain appel ; `None` : aucun.
    pub fn set_preview(&mut self, preview: Option<&crate::preview::PreviewDraw>) {
        for pass in &mut self.passes {
            pass.set_preview(preview);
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

    /// `begin_frame`, première moitié, puis seconde moitié : pour les appelants sans acquisition
    /// tardive ni zones de profilage (tests). `swapchain_view` est déjà acquise.
    pub fn record(
        &mut self,
        gpu: &GpuContext,
        frame: &FrameInputs<'_>,
        swapchain_view: &wgpu::TextureView,
        capture: Option<(&wgpu::Texture, &ScreenCapture)>,
        ui: &mut dyn FnMut(&mut UiSlot<'_>),
    ) -> RecordedFrame {
        let begun = self.begin_frame(frame.frame_index);
        let scene = self.record_scene(gpu, frame, begun);
        self.record_final(gpu, frame, swapchain_view, capture, scene, ui)
    }

    /// Première moitié de la frame (D46) : préparation de toutes les passes, effacement de la cible HDR et de la
    /// profondeur, passes avant `tonemap`. N'utilise pas la swapchain. Ne soumet pas : `submit` soumet les deux moitiés ensemble.
    ///
    /// Zones (CA-11) : le code de ce fichier compte pour « notre code » (zone ouverte par `submit.rs`) ; chaque appel à
    /// l'API wgpu ouvre une zone « wgpu » imbriquée, dont le temps s'ajoute à « wgpu » et se retranche de « notre code ».
    pub fn record_scene(
        &mut self,
        gpu: &GpuContext,
        frame: &FrameInputs<'_>,
        begun: BegunFrame,
    ) -> SceneFrame {
        let BegunFrame {
            slot,
            gpu_samples,
            wait_ms,
        } = begun;
        let started = Instant::now();
        for pass in &mut self.passes {
            pass.prepare(gpu, frame);
        }
        let mut encoder = {
            let _wgpu = zone(Zone::Wgpu);
            gpu.device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("scene"),
                })
        };
        {
            let _wgpu = zone(Zone::Wgpu);
            self.profiler.encode_deferred_resolve(&mut encoder);
        }
        {
            let _wgpu = zone(Zone::Wgpu);
            let query_set = self.profiler.query_set(slot);
            encoder.write_timestamp(query_set, timestamps::frame_begin());
            Self::clear_scene_targets(&mut encoder, &self.targets);
        }
        self.record_slots(gpu, frame, 0..TONEMAP_SLOT, None, slot, &mut encoder);
        let commands = self.finisher.start(encoder);
        SceneFrame {
            commands,
            slot,
            frame_index: frame.frame_index,
            cpu_record_ms: started.elapsed().as_secs_f64() * 1000.0,
            wait_ms,
            gpu_samples: gpu_samples.into_iter().collect(),
        }
    }

    /// Frame sans image de swapchain (Outdated, Timeout, Occluded) ou en erreur à l'acquisition : la première moitié, non
    /// soumise, est détruite avec ses tampons de commandes (rien n'est retenu, rien ne bloque) et la frame n'a laissé
    /// aucune trace dans le profileur de timestamps, dont l'emplacement reste libre. Retourne les résultats GPU
    /// d'anciennes frames que `begin_frame` avait déjà récupérés.
    pub fn abandon_scene(&mut self, scene: SceneFrame) -> Vec<GpuSample> {
        scene.gpu_samples
    }

    /// Seconde moitié (D46), après acquisition de la swapchain : `tonemap` (ou la copie de secours), effacement de la
    /// swapchain, copie facultative de l'image tonemappée (avant l'UI) vers un tampon de relecture (`capture` = texture
    /// de la swapchain, tampon, qui doit avoir l'usage `COPY_SRC`), UI. Ne soumet pas : `submit` le fait.
    pub fn record_final(
        &mut self,
        gpu: &GpuContext,
        frame: &FrameInputs<'_>,
        swapchain_view: &wgpu::TextureView,
        capture: Option<(&wgpu::Texture, &ScreenCapture)>,
        scene: SceneFrame,
        ui: &mut dyn FnMut(&mut UiSlot<'_>),
    ) -> RecordedFrame {
        let started = Instant::now();
        let mut encoder = {
            let _wgpu = zone(Zone::Wgpu);
            gpu.device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("present"),
                })
        };
        // `tonemap` (ou la copie de secours) réécrit la swapchain en entier : aucun effacement séparé.
        let slot = scene.slot;
        self.record_slots(
            gpu,
            frame,
            TONEMAP_SLOT..self.passes.len(),
            Some(swapchain_view),
            slot,
            &mut encoder,
        );
        if let Some((texture, screen)) = capture {
            let _wgpu = zone(Zone::Wgpu);
            screen.record(&mut encoder, texture);
        }
        let mut extra_commands = Vec::new();
        let query_set = self.profiler.query_set(slot);
        let (begin, end) = timestamps::pass_queries(UI_SLOT);
        write_timestamp(&mut encoder, query_set, begin);
        // egui : le rappel (`record_ui`, `submit.rs`) ouvre lui-même ses zones « wgpu » autour de ses appels wgpu.
        ui(&mut UiSlot {
            gpu,
            encoder: &mut encoder,
            target: swapchain_view,
            size: self.targets.size(),
            extra_commands: &mut extra_commands,
        });
        write_timestamp(&mut encoder, query_set, end);
        write_timestamp(&mut encoder, query_set, timestamps::frame_end());
        {
            let _wgpu = zone(Zone::Wgpu);
            extra_commands.push(encoder.finish());
        }
        // Une seule soumission, scène d'abord : `egui` peut avoir produit des tampons à passer avant le sien.
        // `None` : `finish` a paniqué sur son fil, l'erreur est déjà signalée ; l'image se réduit à la seconde moitié.
        let mut commands: Vec<wgpu::CommandBuffer> = scene.commands.wait().into_iter().collect();
        commands.extend(extra_commands);
        RecordedFrame {
            commands,
            slot,
            frame_index: scene.frame_index,
            cpu_record_ms: scene.cpu_record_ms + started.elapsed().as_secs_f64() * 1000.0,
            wait_ms: scene.wait_ms,
            gpu_samples: scene.gpu_samples,
        }
    }

    /// Enregistre les emplacements `range` (hors `ui`) dans `encoder`, chacun encadré de ses horodatages.
    /// `swapchain_view` : `None` pour la première moitié (aucune passe n'y écrit).
    fn record_slots(
        &mut self,
        gpu: &GpuContext,
        frame: &FrameInputs<'_>,
        range: std::ops::Range<usize>,
        swapchain_view: Option<&wgpu::TextureView>,
        slot: usize,
        encoder: &mut wgpu::CommandEncoder,
    ) {
        let query_set = self.profiler.query_set(slot);
        let frame_targets = FrameTargets {
            hdr_texture: &self.targets.hdr,
            hdr_view: &self.targets.hdr_view,
            depth_view: &self.targets.depth_view,
            swapchain_view,
            size: self.targets.size(),
            formats: self.formats,
        };
        let next_states: Vec<EntryState> = range
            .clone()
            .map(|index| next_entry_state(&self.passes, index))
            .collect();
        for (index, next_state) in range.zip(next_states) {
            let (begin, end) = timestamps::pass_queries(index);
            write_timestamp(encoder, query_set, begin);
            let pass = &mut self.passes[index];
            pass.record(gpu, frame, &frame_targets, encoder);
            if index == TONEMAP_SLOT
                && pass.is_placeholder()
                && let Some(view) = swapchain_view
            {
                let _wgpu = zone(Zone::Wgpu);
                self.blit
                    .record(gpu, &self.targets.hdr_view, view, SWAPCHAIN_CLEAR, encoder);
            }
            if let Some((hdr, depth)) = next_state {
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
            write_timestamp(encoder, query_set, end);
        }
    }

    /// Soumet la frame enregistrée par `record_final` (une seule soumission). Ne présente pas.
    pub fn submit(&mut self, gpu: &GpuContext, recorded: RecordedFrame) -> FrameReport {
        let RecordedFrame {
            commands,
            slot,
            frame_index,
            cpu_record_ms,
            wait_ms,
            mut gpu_samples,
        } = recorded;
        let queue_started = Instant::now();
        let submission = gpu.queue.submit(commands);
        let cpu_queue_ms = queue_started.elapsed().as_secs_f64() * 1000.0;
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
            cpu_submit_ms: cpu_record_ms + cpu_queue_ms,
            wait_ms,
            gpu_samples,
        }
    }

    /// Attend et retourne tous les résultats GPU encore en vol.
    pub fn drain_gpu_samples(&mut self, _gpu: &GpuContext) -> Vec<GpuSample> {
        self.profiler.drain()
    }

    /// Efface la cible HDR (transparent) et la profondeur.
    fn clear_scene_targets(encoder: &mut wgpu::CommandEncoder, targets: &RenderTargets) {
        let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("clear"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &targets.hdr_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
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
    use crate::pass::NoopPass;

    #[test]
    fn ui_is_the_last_slot() {
        assert_eq!(PASS_NAMES[UI_SLOT], "ui");
        assert_eq!(PASS_NAMES.len(), 7);
        assert_eq!(PASS_NAMES[TONEMAP_SLOT], "tonemap");
    }

    #[test]
    fn no_galaxy_slot() {
        assert!(!PASS_NAMES.contains(&"galaxy"));
    }

    /// Passe factice qui enregistre (ou non) des commandes.
    struct Stub(bool);
    impl RenderPass for Stub {
        fn name(&self) -> &'static str {
            "stub"
        }
        fn will_record(&self) -> bool {
            self.0
        }
        fn record(
            &mut self,
            _: &GpuContext,
            _: &FrameInputs<'_>,
            _: &FrameTargets<'_>,
            _: &mut wgpu::CommandEncoder,
        ) {
        }
    }

    fn passes(overlay_records: bool) -> Vec<Box<dyn RenderPass>> {
        PASS_NAMES
            .iter()
            .map(|&name| -> Box<dyn RenderPass> {
                match name {
                    "planets" | "overlay" => Box::new(Stub(name == "planets" || overlay_records)),
                    "tonemap" => Box::new(Stub(true)),
                    _ => Box::new(NoopPass::new(name)),
                }
            })
            .collect()
    }

    #[test]
    fn the_barrier_before_overlay_is_emitted_at_the_end_of_the_previous_recording_pass() {
        let passes = passes(true);
        // `planets` (1) : les emplacements vides jusqu'à `overlay` (4) sont sautés, la barrière d'entrée d'`overlay`
        // (cible couleur, profondeur en lecture) part avant l'horodatage de fin de `planets`.
        assert_eq!(next_entry_state(&passes, 1), ENTRY_STATES[4]);
        assert!(ENTRY_STATES[4].is_some());
        // `overlay` -> `tonemap` : la cible HDR devient ressource.
        assert_eq!(next_entry_state(&passes, 4), ENTRY_STATES[5]);
    }

    #[test]
    fn an_overlay_with_nothing_to_draw_gets_no_barrier() {
        let passes = passes(false);
        assert_eq!(next_entry_state(&passes, 1), ENTRY_STATES[5]);
    }
}
