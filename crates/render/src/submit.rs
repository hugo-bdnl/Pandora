//! `Renderer` : enregistrement, soumission, présentation (lot R0 seul ; T-E1 remplit les zones de `profiling.rs`
//! depuis ses fichiers, sans éditer ce fichier).

use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use pandora_coords::UniversePos;

use self::stage::Stage;
use crate::device::{
    Acquired, DeviceState, GpuContext, PresentModeRequest, RenderError, RendererConfig,
    SWAPCHAIN_FORMAT, Swapchain, create_instance,
};
use crate::frame::{RenderFrame, StarDraw};
use crate::frame_graph::{FrameGraph, SceneFrame, ScreenCapture, UiSlot};
use crate::pass::{CameraInput, FrameInputs};
use crate::profiling::{Zone, zone};
use crate::timestamps::GpuSample;
use crate::{AdapterInfo, hal_trap, validation};

/// Étape courante du rendu, lisible depuis un autre fil (CA-13, T-E3) : un arrêt silencieux (blocage GPU ou pilote
/// dans `Renderer::render`) se diagnostique si le chien de garde de l'application sait dans quel appel le fil de
/// rendu se trouvait. Écrit par le fil de rendu seulement, lu par le chien de garde ; un seul `AtomicU8`, aucun verrou,
/// aucun effet sur l'état de simulation (le rendu lit la simulation, jamais l'inverse).
pub mod stage {
    use std::sync::atomic::{AtomicU8, Ordering};

    /// Étapes d'une frame, dans l'ordre où `Renderer::render` les traverse.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    #[repr(u8)]
    pub enum Stage {
        /// Hors de `Renderer::render` (état initial et fin d'une frame).
        Idle = 0,
        /// `Surface::get_current_texture` (attente d'une image de la swapchain).
        Acquire,
        /// Attente des résultats GPU de l'ancienne frame de l'emplacement (timestamps).
        TimestampWait,
        /// Préparation des passes et enregistrement des commandes.
        Record,
        /// `Queue::submit`.
        Submit,
        /// Relecture non bloquante des timestamps.
        Collect,
        /// `Queue::present`.
        Present,
        /// Relecture d'une capture (attente GPU bornée).
        Capture,
        /// Fin de run : attente des résultats GPU encore en vol.
        Drain,
        /// Destruction du `Renderer` : attente des soumissions en vol.
        Shutdown,
    }

    impl Stage {
        pub const fn name(self) -> &'static str {
            match self {
                Self::Idle => "idle",
                Self::Acquire => "acquire",
                Self::TimestampWait => "timestamp_wait",
                Self::Record => "record",
                Self::Submit => "submit",
                Self::Collect => "collect",
                Self::Present => "present",
                Self::Capture => "capture",
                Self::Drain => "drain",
                Self::Shutdown => "shutdown",
            }
        }

        const ALL: [Self; 10] = [
            Self::Idle,
            Self::Acquire,
            Self::TimestampWait,
            Self::Record,
            Self::Submit,
            Self::Collect,
            Self::Present,
            Self::Capture,
            Self::Drain,
            Self::Shutdown,
        ];
    }

    static CURRENT: AtomicU8 = AtomicU8::new(Stage::Idle as u8);

    /// Annonce l'étape en cours.
    pub fn enter(stage: Stage) {
        CURRENT.store(stage as u8, Ordering::Relaxed);
    }

    /// Dernière étape annoncée.
    pub fn current() -> Stage {
        let raw = CURRENT.load(Ordering::Relaxed);
        Stage::ALL
            .get(usize::from(raw))
            .copied()
            .unwrap_or(Stage::Idle)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn every_stage_round_trips_through_the_atomic() {
            for stage in Stage::ALL {
                enter(stage);
                assert_eq!(current(), stage);
            }
            enter(Stage::Idle);
        }

        #[test]
        fn names_are_distinct() {
            let mut names: Vec<_> = Stage::ALL.iter().map(|s| s.name()).collect();
            names.sort_unstable();
            names.dedup();
            assert_eq!(names.len(), Stage::ALL.len());
        }
    }
}

/// Primitives egui tessellées + textures delta.
pub struct UiPaint {
    pub primitives: Vec<egui::ClippedPrimitive>,
    pub textures_delta: egui::TexturesDelta,
    pub pixels_per_point: f32,
}

impl UiPaint {
    /// Retire les textures à créer, mettre à jour ou libérer : le rendu en devient propriétaire jusqu'à les avoir
    /// appliquées. `TexturesDelta` vérifie à sa destruction (profil avec assertions de débogage) qu'elle est vide : une
    /// `UiPaint` détruite avec ses deltas non repris panique, ce qui, dans la boucle d'événements, figeait l'image après
    /// la première frame en profil `dev` (le profil `release` ne vérifie pas).
    pub fn take_textures(&mut self) -> egui::TexturesDelta {
        std::mem::take(&mut self.textures_delta)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FrameTimings {
    /// Durées GPU par passe de la dernière frame dont les timestamps sont revenus (en retard de quelques frames).
    pub gpu_pass_ms: Vec<(&'static str, f64)>,
    /// Préparation des passes et enregistrement des commandes, UI comprise (ms).
    pub cpu_record_ms: f64,
    /// Appel à `queue.submit` (ms). `cpu_record_ms + cpu_submit_ms` est le `cpu_submit_ms` de la spec 002 (CA-28).
    pub cpu_submit_ms: f64,
}

/// Image de la swapchain relue (avant l'UI), RGBA8 en lignes contiguës.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Capture {
    pub size: [u32; 2],
    pub rgba: Vec<u8>,
}

/// Device, graphe de frame, passes.
///
/// Ordre des champs = ordre de destruction (T-E3) : ressources dérivées (capture, egui, graphe), puis swapchain et
/// device, puis la fenêtre dont dépend la surface. `Drop` attend d'abord, de façon bornée, les soumissions en vol.
pub struct Renderer {
    screen: Option<ScreenCapture>,
    egui: egui_wgpu::Renderer,
    /// Textures egui reprises des `UiPaint` et pas encore appliquées (une frame sautée les garde pour la suivante).
    pending_textures: egui::TexturesDelta,
    graph: FrameGraph,
    device: DeviceState,
    window: Arc<winit::window::Window>,
    capture_requested: bool,
    capture_ready: bool,
    validation_layer_active: bool,
    frame_index: u64,
    started: Instant,
    skipped_frames: u64,
    surface_recoveries: u64,
    last_wait_ms: f64,
    gpu_samples: Vec<GpuSample>,
    latest_gpu: Option<GpuSample>,
}

const SURFACE_RETRY_PAUSE: std::time::Duration = std::time::Duration::from_millis(20);

impl Renderer {
    /// `assets` : racine des assets ; les textures sont lues dans `assets/textures/*.ktx2` (R1).
    pub fn new(
        window: Arc<winit::window::Window>,
        cfg: RendererConfig,
        assets: &Path,
    ) -> Result<Self, RenderError> {
        if cfg.validation {
            validation::install();
        }
        let instance = create_instance(cfg.validation);
        if cfg.validation && !hal_trap::validation_layer_loaded(&instance) {
            return Err(RenderError::Device(
                "validation demandée mais la couche VK_LAYER_KHRONOS_validation n'est pas chargée \
                 (installer le SDK Vulkan ou relancer sans --validation)"
                    .to_owned(),
            ));
        }
        let surface = instance
            .create_surface(Arc::clone(&window))
            .map_err(|e| RenderError::Surface(format!("création de la surface : {e}")))?;
        let gpu = GpuContext::new(instance, Some(&surface))?;
        if cfg.validation {
            // La couche est « active » seulement si une vraie erreur de sa part atteint le compteur (CA-67).
            let received = validation::probe_received(|| {
                hal_trap::provoke_vulkan_validation_error(&gpu.device)
            });
            if !received {
                return Err(RenderError::Device(
                    "la sonde de validation n'a pas été reçue : la couche ne signale pas ses erreurs"
                        .to_owned(),
                ));
            }
        }
        let inner = window.inner_size();
        let swapchain =
            Swapchain::new(&gpu, surface, [inner.width, inner.height], cfg.present_mode)?;
        let graph = FrameGraph::with_assets(&gpu, swapchain.size(), Some(assets))?;
        let egui = egui_wgpu::Renderer::new(
            &gpu.device,
            SWAPCHAIN_FORMAT,
            egui_wgpu::RendererOptions::default(),
        );
        Ok(Self {
            device: DeviceState { gpu, swapchain },
            window,
            graph,
            egui,
            pending_textures: egui::TexturesDelta::default(),
            screen: None,
            capture_requested: false,
            capture_ready: false,
            validation_layer_active: cfg.validation,
            frame_index: 0,
            started: Instant::now(),
            skipped_frames: 0,
            surface_recoveries: 0,
            last_wait_ms: 0.0,
            gpu_samples: Vec::new(),
            latest_gpu: None,
        })
    }

    /// Tentatives de recréation de la surface après une perte, depuis la création du renderer.
    pub fn surface_recoveries(&self) -> u64 {
        self.surface_recoveries
    }

    /// L'accès à l'écran a été perdu : nouvelle surface sur la même fenêtre, le reste du rendu est gardé.
    fn recreate_surface(&mut self) {
        self.surface_recoveries += 1;
        log::error!("surface perdue : recréée");
        // Perte qui dure : pas de boucle à vide.
        std::thread::sleep(SURFACE_RETRY_PAUSE);
        let DeviceState { gpu, swapchain } = &mut self.device;
        let window = Arc::clone(&self.window);
        swapchain.replace_surface(gpu, || {
            gpu.instance
                .create_surface(window)
                .map_err(|e| e.to_string())
        });
    }

    /// Cause de la dernière perte de la surface (diagnostic).
    pub fn surface_loss_cause(&self) -> &str {
        self.device.swapchain.loss_cause()
    }

    pub fn resize(&mut self, width_px: u32, height_px: u32) {
        if width_px == 0 || height_px == 0 {
            return;
        }
        self.device
            .swapchain
            .resize(&self.device.gpu, [width_px, height_px]);
        self.graph
            .resize(&self.device.gpu, self.device.swapchain.size());
    }

    /// Au chargement seulement (R3) : la parallaxe, le mouvement propre et la distance à la caméra sont calculés par
    /// image sur le GPU (`RenderFrame::t_tdb_s`), un saut de date n'impose donc aucun nouvel appel. `origin` : le
    /// point d'où le catalogue est vu (barycentre du système solaire, `solar_system_origin()`).
    pub fn set_stars(&mut self, origin: UniversePos, stars: &[StarDraw]) {
        self.graph.set_stars(&self.device.gpu, origin, stars);
    }

    /// Aperçu d'orbite du créateur (EF-49), à donner avant `render` ; `None` : aucun.
    pub fn set_orbit_preview(&mut self, preview: Option<&crate::preview::PreviewDraw>) {
        self.graph.set_preview(preview);
    }

    /// Point d'entrée des surfaces générées des planètes créées, utilisable depuis un autre fil.
    pub fn surface_hub(&self) -> crate::planet::surface::SurfaceHub {
        self.graph.surface_hub()
    }

    /// Compensation d'exposition manuelle en EV (OD-2 A), ajoutée à l'exposition automatique ; bornée à +-8 EV.
    pub fn set_exposure_bias_ev(&self, ev: f32) {
        self.graph.settings().set_exposure_bias_ev(ev);
    }

    /// Compensation d'exposition en cours (EV).
    pub fn exposure_bias_ev(&self) -> f32 {
        self.graph.settings().exposure_bias_ev()
    }

    /// Active ou coupe le bloom (D15).
    pub fn set_bloom_enabled(&self, enabled: bool) {
        self.graph.settings().set_bloom_enabled(enabled);
    }

    /// Vrai si les ombres et éclipses sont actives (réglage `PostSettings` réellement lu par les passes) : consigné dans
    /// `run.json` (`shadows.enabled`, CA-150, CA-152).
    pub fn shadows_enabled(&self) -> bool {
        self.graph.settings().shadows_enabled()
    }

    /// Participants du plan d'ombres de la dernière frame préparée (0 : ombres coupées ou plan inactif) : maximum sur la fenêtre
    /// mesurée dans `run.json` (`shadows.participants`).
    pub fn shadow_participants(&self) -> usize {
        self.graph.settings().shadow_participants()
    }

    /// État d'exposition de la dernière frame soumise (EV100, luminance mesurée) ; attente GPU : diagnostic seulement.
    pub fn read_exposure(&self) -> Result<crate::tonemap::ExposureReadout, RenderError> {
        self.graph
            .exposure()
            .read(&self.device.gpu)
            .map_err(RenderError::Device)
    }

    /// Rend une frame et la présente. Une frame sans image de swapchain (fenêtre masquée, surface reconfigurée) est
    /// sautée : `skipped_frames` augmente et les durées retournées sont nulles.
    pub fn render(
        &mut self,
        frame: &RenderFrame<'_>,
        mut ui: Option<&mut UiPaint>,
    ) -> Result<FrameTimings, RenderError> {
        // Les textures de l'UI sont reprises tout de suite : quelle que soit la sortie (frame sautée, erreur), la
        // `UiPaint` de l'appelant peut être détruite sans perdre une mise à jour de texture.
        if let Some(paint) = ui.as_deref_mut() {
            self.pending_textures.append(paint.take_textures());
        }
        let ui = ui.as_deref();
        // Acquisition tardive (D46) : la scène (cibles HDR et profondeur) est enregistrée AVANT l'acquisition de la
        // swapchain, dont l'attente se recouvre ainsi avec du travail CPU utile ; `tonemap` et l'UI sont enregistrés
        // après, puis tout est soumis en une fois (soumettre la scène avant l'acquisition est plus lent, voir
        // `frame_graph.rs`).
        // Attente des timestamps : hors de toute zone (exclue de l'actif, § 5.2).
        let begun = self.graph.begin_frame(self.frame_index);
        let size = self.device.swapchain.size();
        let (inputs, capture) = {
            let _zone = zone(Zone::Ours);
            let aspect = size[0] as f32 / size[1].max(1) as f32;
            let inputs = FrameInputs {
                frame_index: self.frame_index,
                wall_time_s: self.started.elapsed().as_secs_f64(),
                camera: CameraInput::from_view(&frame.camera, aspect),
                frame,
            };
            (inputs, self.prepare_capture(size)?)
        };
        let scene = {
            let _zone = zone(Zone::Ours);
            self.graph.record_scene(&self.device.gpu, &inputs, begun)
        };

        // Attente de l'image de la swapchain : hors de toute zone, comptée en attente (`last_wait_ms`).
        let acquire_started = Instant::now();
        stage::enter(Stage::Acquire);
        let acquired = self.device.swapchain.acquire(&self.device.gpu);
        stage::enter(Stage::Idle);
        let acquire_ms = acquire_started.elapsed().as_secs_f64() * 1000.0;
        let surface_texture = match acquired {
            Ok(Acquired::Frame(surface_texture)) => surface_texture,
            // Surface perdue ou invalide : la scène enregistrée, non soumise, est détruite.
            Err(error) => {
                self.keep_gpu_samples(scene);
                return Err(error);
            }
            // Outdated / Timeout / Occluded / Lost : frame sautée, la scène enregistrée est détruite sans être soumise.
            Ok(skipped @ (Acquired::Skip | Acquired::Lost)) => {
                self.skipped_frames += 1;
                self.last_wait_ms = acquire_ms + scene.wait_ms();
                self.keep_gpu_samples(scene);
                if matches!(skipped, Acquired::Lost) {
                    self.recreate_surface();
                }
                return Ok(FrameTimings {
                    gpu_pass_ms: self.latest_pass_ms(),
                    cpu_record_ms: 0.0,
                    cpu_submit_ms: 0.0,
                });
            }
        };
        stage::enter(Stage::Record);
        let view = {
            let _zone = zone(Zone::Wgpu);
            surface_texture
                .texture
                .create_view(&wgpu::TextureViewDescriptor::default())
        };
        let recorded = {
            let _zone = zone(Zone::Ours);
            let Self {
                device,
                graph,
                egui,
                pending_textures,
                screen,
                ..
            } = self;
            let target = if capture {
                screen.as_ref().map(|s| (&surface_texture.texture, s))
            } else {
                None
            };
            graph.record_final(&device.gpu, &inputs, &view, target, scene, &mut |slot| {
                if let Some(paint) = ui {
                    record_ui(egui, pending_textures, slot, paint);
                }
            })
        };
        stage::enter(Stage::Submit);
        let report = {
            let _zone = zone(Zone::Wgpu);
            self.graph.submit(&self.device.gpu, recorded)
        };
        let present_started = Instant::now();
        {
            let _zone = zone(Zone::Driver);
            stage::enter(Stage::Present);
            self.window.pre_present_notify();
            self.device.gpu.queue.present(surface_texture);
            stage::enter(Stage::Idle);
        }
        self.last_wait_ms =
            acquire_ms + report.wait_ms + present_started.elapsed().as_secs_f64() * 1000.0;
        self.frame_index += 1;
        if capture {
            self.capture_requested = false;
            self.capture_ready = true;
        }
        for sample in report.gpu_samples {
            self.latest_gpu = Some(sample.clone());
            self.gpu_samples.push(sample);
        }
        Ok(FrameTimings {
            gpu_pass_ms: self.latest_pass_ms(),
            cpu_record_ms: report.cpu_record_ms,
            cpu_submit_ms: report.cpu_queue_ms,
        })
    }

    /// Attentes de synchronisation de la dernière frame : acquisition, résultats GPU des timestamps, présentation
    /// (ms). Exclues du CPU actif (spec 003 § 5.2).
    pub fn last_cpu_wait_ms(&self) -> f64 {
        self.last_wait_ms
    }

    /// CA-14.
    pub fn present_mode_obtained(&self) -> PresentModeRequest {
        self.device.swapchain.present_mode()
    }

    /// Raison du repli du mode de présentation, s'il y en a un (CA-14).
    pub fn present_fallback_reason(&self) -> Option<&str> {
        self.device.swapchain.fallback_reason()
    }

    /// Adaptateur retenu (`run.json`).
    pub fn adapter_info(&self) -> AdapterInfo {
        self.device.gpu.adapter_info()
    }

    /// Vrai si la couche de validation a été demandée et prouvée active (sonde reçue).
    pub fn validation_layer_active(&self) -> bool {
        self.validation_layer_active
    }

    /// Taille de la swapchain (px).
    pub fn size_px(&self) -> [u32; 2] {
        self.device.swapchain.size()
    }

    /// Frames présentées jusqu'ici.
    pub fn frames_rendered(&self) -> u64 {
        self.frame_index
    }

    /// Frames sautées faute d'image de swapchain.
    pub fn frames_skipped(&self) -> u64 {
        self.skipped_frames
    }

    /// Résultats GPU devenus disponibles depuis le dernier appel, chacun tagué par son numéro de frame
    /// (`frames_rendered` au moment de son rendu).
    pub fn take_gpu_samples(&mut self) -> Vec<GpuSample> {
        std::mem::take(&mut self.gpu_samples)
    }

    /// Fin de run : attend et retourne tous les résultats GPU encore en vol.
    pub fn drain_gpu_samples(&mut self) -> Vec<GpuSample> {
        let mut samples = std::mem::take(&mut self.gpu_samples);
        stage::enter(Stage::Drain);
        samples.extend(self.graph.drain_gpu_samples(&self.device.gpu));
        stage::enter(Stage::Idle);
        samples
    }

    /// Demande la copie de l'image de la prochaine frame (avant l'UI) ; `take_capture` la relit.
    pub fn request_capture(&mut self) {
        self.capture_requested = true;
    }

    /// Relit l'image demandée par `request_capture` et déjà rendue (attente GPU bornée). `None` si aucune.
    pub fn take_capture(&mut self) -> Result<Option<Capture>, RenderError> {
        if !self.capture_ready {
            return Ok(None);
        }
        let Some(screen) = self.screen.as_ref() else {
            return Ok(None);
        };
        self.capture_ready = false;
        stage::enter(Stage::Capture);
        let rgba = screen.read_rgba(&self.device.gpu);
        stage::enter(Stage::Idle);
        let rgba = rgba?;
        Ok(Some(Capture {
            size: screen.size(),
            rgba,
        }))
    }

    /// Prépare la relecture si elle est demandée ; vrai si la frame courante doit être copiée.
    fn prepare_capture(&mut self, size: [u32; 2]) -> Result<bool, RenderError> {
        if !self.capture_requested {
            return Ok(false);
        }
        if !self.device.swapchain.supports_capture() {
            return Err(RenderError::Surface(
                "capture demandée mais la surface n'accepte pas COPY_SRC".to_owned(),
            ));
        }
        if self.screen.as_ref().is_none_or(|s| s.size() != size) {
            self.screen = Some(ScreenCapture::new(&self.device.gpu.device, size));
        }
        Ok(true)
    }

    /// Abandonne la frame dont la scène est enregistrée, sans perdre les résultats GPU déjà obtenus.
    fn keep_gpu_samples(&mut self, scene: SceneFrame) {
        for sample in self.graph.abandon_scene(scene) {
            self.latest_gpu = Some(sample.clone());
            self.gpu_samples.push(sample);
        }
    }

    fn latest_pass_ms(&self) -> Vec<(&'static str, f64)> {
        self.latest_gpu.as_ref().map_or_else(Vec::new, |sample| {
            crate::frame_graph::PASS_NAMES
                .iter()
                .copied()
                .zip(sample.pass_ms)
                .collect()
        })
    }
}

impl Drop for Renderer {
    /// Attente bornée de la fin des soumissions en vol avant de détruire les ressources (le prototype attendait sans
    /// borne ; une attente bornée garde la fin de run sous le contrôle du chien de garde de l'application).
    fn drop(&mut self) {
        stage::enter(Stage::Shutdown);
        // Deltas jamais appliqués (dernière frame sautée) : abandon voulu, sans l'assertion de `TexturesDelta`.
        self.pending_textures.clear();
        let _ = self.device.gpu.device.poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(crate::device::GPU_WAIT_TIMEOUT),
        });
        stage::enter(Stage::Idle);
    }
}

/// Enregistre le rendu egui sur la swapchain (emplacement `ui` du graphe).
fn record_ui(
    egui: &mut egui_wgpu::Renderer,
    textures: &mut egui::TexturesDelta,
    slot: &mut UiSlot<'_>,
    paint: &UiPaint,
) {
    // Tout le corps est de l'egui-wgpu (mise à jour de textures et de tampons, passe) : appels wgpu.
    let _wgpu = zone(Zone::Wgpu);
    let (device, queue) = (&slot.gpu.device, &slot.gpu.queue);
    for (id, deltas) in &textures.set {
        for delta in deltas {
            egui.update_texture(device, queue, *id, delta);
        }
    }
    let screen = egui_wgpu::ScreenDescriptor {
        size_in_pixels: slot.size,
        pixels_per_point: paint.pixels_per_point,
    };
    let extra = egui.update_buffers(device, queue, slot.encoder, &paint.primitives, &screen);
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
        egui.render(&mut pass, &paint.primitives, &screen);
    }
    for id in &textures.free {
        egui.free_texture(id);
    }
    textures.clear();
}
