//! Instance, adaptateur, device, surface, swapchain et cibles de rendu (lots R0, T-E4 ; porté du prototype).
//!
//! Vulkan uniquement. Les couches de validation sont demandées explicitement (`RendererConfig::validation`), jamais
//! déduites de la configuration de build. `probe_adapter` est appelée AVANT toute fenêtre (EF-34b, CA-66).

use std::fmt;

use crate::validation;

/// Format de la cible HDR.
pub const HDR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// Format de profondeur (reverse-Z).
pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// Format de la swapchain : non sRGB, le tonemapping encode lui-même.
pub const SWAPCHAIN_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Bgra8Unorm;

/// Délai maximal d'une attente GPU (soumission, relecture) avant de la déclarer bloquée.
pub const GPU_WAIT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);

/// Fonctionnalités GPU exigées : timestamps par passe (mesures CA-10, CA-11, CA-85) et textures compressées BC
/// (BC7 / BC5 / BC4 : toutes les textures livrées, D34 et D49 ; présentes sur tout GPU de bureau Vulkan).
const REQUIRED_FEATURES: wgpu::Features = wgpu::Features::TIMESTAMP_QUERY
    .union(wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS)
    .union(wgpu::Features::TEXTURE_COMPRESSION_BC);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RenderError {
    /// Aucun adaptateur Vulkan utilisable (absent, ou sans les fonctionnalités exigées).
    NoCompatibleAdapter {
        reason: String,
    },
    /// Pilote plus ancien que le minimum requis (reste à produire : le minimum n'est pas encore fixé).
    DriverTooOld {
        found: String,
        required: String,
    },
    Surface(String),
    Device(String),
}

impl fmt::Display for RenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoCompatibleAdapter { reason } => {
                write!(f, "aucun adaptateur GPU compatible : {reason}")
            }
            Self::DriverTooOld { found, required } => {
                write!(f, "pilote trop ancien : {found} (minimum {required})")
            }
            Self::Surface(detail) => write!(f, "surface : {detail}"),
            Self::Device(detail) => write!(f, "device : {detail}"),
        }
    }
}

impl std::error::Error for RenderError {}

impl RenderError {
    /// Clé i18n du message (`errors-render.ftl`).
    pub fn message_key(&self) -> &'static str {
        match self {
            Self::NoCompatibleAdapter { .. } => "render-no-adapter",
            Self::DriverTooOld { .. } => "render-driver-too-old",
            Self::Surface(_) => "render-surface",
            Self::Device(_) => "render-device",
        }
    }

    /// Arguments du message.
    pub fn message_args(&self) -> Vec<(String, String)> {
        let pair = |k: &str, v: &str| (k.to_owned(), v.to_owned());
        match self {
            Self::NoCompatibleAdapter { reason } => vec![pair("reason", reason)],
            Self::DriverTooOld { found, required } => {
                vec![pair("found", found), pair("required", required)]
            }
            Self::Surface(detail) | Self::Device(detail) => vec![pair("detail", detail)],
        }
    }
}

/// Erreur interne d'initialisation GPU (convertie en `RenderError::Device`).
#[derive(Debug)]
pub struct GpuError(pub String);

impl fmt::Display for GpuError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "erreur GPU : {}", self.0)
    }
}

impl std::error::Error for GpuError {}

impl From<GpuError> for RenderError {
    fn from(e: GpuError) -> Self {
        Self::Device(e.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresentModeRequest {
    Immediate,
    Mailbox,
    Fifo,
}

impl PresentModeRequest {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Immediate => "immediate",
            Self::Mailbox => "mailbox",
            Self::Fifo => "fifo",
        }
    }

    fn to_wgpu(self) -> wgpu::PresentMode {
        match self {
            Self::Immediate => wgpu::PresentMode::Immediate,
            Self::Mailbox => wgpu::PresentMode::Mailbox,
            Self::Fifo => wgpu::PresentMode::Fifo,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RendererConfig {
    pub present_mode: PresentModeRequest,
    pub validation: bool,
    pub force_no_adapter: bool,
}

/// Adaptateur retenu. Les quatre derniers champs alimentent `run.json` (ajout au contrat, sans effet sur ses
/// consommateurs).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdapterInfo {
    pub name: String,
    pub driver: String,
    pub backend: String,
    pub vendor_id: u32,
    pub device_id: u32,
    pub device_type: String,
    pub driver_info: String,
}

impl AdapterInfo {
    fn from_wgpu(info: &wgpu::AdapterInfo) -> Self {
        Self {
            name: info.name.clone(),
            driver: info.driver.clone(),
            backend: format!("{:?}", info.backend),
            vendor_id: info.vendor,
            device_id: info.device,
            device_type: format!("{:?}", info.device_type),
            driver_info: info.driver_info.clone(),
        }
    }
}

/// Instance wgpu Vulkan ; `validation` active les couches Vulkan (et les messages de `wgpu-hal`).
pub fn create_instance(validation: bool) -> wgpu::Instance {
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
    desc.backends = wgpu::Backends::VULKAN;
    desc.flags = if validation {
        wgpu::InstanceFlags::DEBUG | wgpu::InstanceFlags::VALIDATION
    } else {
        wgpu::InstanceFlags::empty()
    };
    wgpu::Instance::new(desc)
}

/// Demande l'adaptateur haute performance (compatible avec `surface` si fournie) et vérifie les fonctionnalités.
fn request_adapter(
    instance: &wgpu::Instance,
    compatible_surface: Option<&wgpu::Surface<'_>>,
) -> Result<wgpu::Adapter, RenderError> {
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        force_fallback_adapter: false,
        compatible_surface,
        apply_limit_buckets: false,
    }))
    .map_err(|e| RenderError::NoCompatibleAdapter {
        reason: format!("aucun adaptateur Vulkan : {e}"),
    })?;
    let missing = REQUIRED_FEATURES - adapter.features();
    if !missing.is_empty() {
        return Err(RenderError::NoCompatibleAdapter {
            reason: missing_features_reason(&adapter.get_info().name, missing),
        });
    }
    Ok(adapter)
}

/// EF-34b : appelé AVANT toute fenêtre et tout `Renderer` ; aucun crash si aucun adaptateur Vulkan (ou forcé par
/// l'option de test).
pub fn probe_adapter(cfg: &RendererConfig) -> Result<AdapterInfo, RenderError> {
    if cfg.force_no_adapter {
        return Err(RenderError::NoCompatibleAdapter {
            reason: "forcé par --force-no-adapter".to_owned(),
        });
    }
    if cfg.validation {
        validation::install();
    }
    let instance = create_instance(cfg.validation);
    let adapter = request_adapter(&instance, None)?;
    Ok(AdapterInfo::from_wgpu(&adapter.get_info()))
}

/// Adaptateur, device et file.
pub struct GpuContext {
    pub instance: wgpu::Instance,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub info: wgpu::AdapterInfo,
}

impl GpuContext {
    /// Demande l'adaptateur haute performance (compatible avec `surface` si fournie) et un device avec
    /// timestamps GPU. Le compteur de validation reçoit les erreurs non capturées de wgpu.
    pub fn new(
        instance: wgpu::Instance,
        compatible_surface: Option<&wgpu::Surface<'_>>,
    ) -> Result<Self, RenderError> {
        let adapter = request_adapter(&instance, compatible_surface)?;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("pandora-device"),
            required_features: REQUIRED_FEATURES,
            required_limits: adapter.limits(),
            ..Default::default()
        }))
        .map_err(|e| RenderError::Device(format!("création du device : {e}")))?;
        device.on_uncaptured_error(validation::uncaptured_error_handler());
        let info = adapter.get_info();
        Ok(Self {
            instance,
            adapter,
            device,
            queue,
            info,
        })
    }

    /// Adaptateur sous la forme publique du contrat.
    pub fn adapter_info(&self) -> AdapterInfo {
        AdapterInfo::from_wgpu(&self.info)
    }
}

/// Mode demandé s'il figure parmi les modes proposés par la surface, sinon `Fifo` (obligatoire en Vulkan) avec la
/// raison du repli (CA-14). Fonction pure : testable avec une liste de modes simulée.
pub fn choose_present_mode(
    requested: PresentModeRequest,
    available: &[wgpu::PresentMode],
) -> (PresentModeRequest, Option<String>) {
    if available.contains(&requested.to_wgpu()) {
        return (requested, None);
    }
    let reason = format!(
        "mode {} non proposé par la surface ({available:?}) : repli sur fifo",
        requested.as_str()
    );
    (PresentModeRequest::Fifo, Some(reason))
}

/// Surface configurée et sa configuration courante.
pub struct Swapchain {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    obtained: PresentModeRequest,
    fallback_reason: Option<String>,
    reconfigure_pending: bool,
}

/// Résultat d'une acquisition.
pub enum Acquired {
    /// Image acquise, à présenter après le rendu.
    Frame(wgpu::SurfaceTexture),
    /// Aucune image cette fois (fenêtre masquée, délai, surface reconfigurée) : sauter la frame.
    Skip,
}

impl Swapchain {
    /// Mode demandé s'il est proposé par la surface, sinon `Fifo` (toujours disponible) : le mode obtenu est lu par
    /// `present_mode_obtained` (CA-14).
    pub fn new(
        gpu: &GpuContext,
        surface: wgpu::Surface<'static>,
        size: [u32; 2],
        present_mode: PresentModeRequest,
    ) -> Result<Self, RenderError> {
        let caps = surface.get_capabilities(&gpu.adapter);
        if !caps.formats.contains(&SWAPCHAIN_FORMAT) {
            return Err(RenderError::Surface(format!(
                "format {SWAPCHAIN_FORMAT:?} absent de la surface"
            )));
        }
        let (obtained, fallback_reason) = choose_present_mode(present_mode, &caps.present_modes);
        let mut config = surface
            .get_default_config(&gpu.adapter, size[0].max(1), size[1].max(1))
            .ok_or_else(|| {
                RenderError::Surface("surface incompatible avec l'adaptateur".to_owned())
            })?;
        config.usage = wgpu::TextureUsages::RENDER_ATTACHMENT;
        // Captures PNG (copie vers un tampon) : demandée seulement si la surface la propose.
        if caps.usages.contains(wgpu::TextureUsages::COPY_SRC) {
            config.usage |= wgpu::TextureUsages::COPY_SRC;
        }
        config.format = SWAPCHAIN_FORMAT;
        config.present_mode = obtained.to_wgpu();
        config.desired_maximum_frame_latency = 2;
        surface.configure(&gpu.device, &config);
        Ok(Self {
            surface,
            config,
            obtained,
            fallback_reason,
            reconfigure_pending: false,
        })
    }

    pub fn size(&self) -> [u32; 2] {
        [self.config.width, self.config.height]
    }

    /// Mode de présentation réellement configuré.
    pub fn present_mode(&self) -> PresentModeRequest {
        self.obtained
    }

    /// Raison du repli si le mode obtenu diffère du mode demandé (CA-14).
    pub fn fallback_reason(&self) -> Option<&str> {
        self.fallback_reason.as_deref()
    }

    /// Vrai si les images de la swapchain peuvent être copiées (captures PNG).
    pub fn supports_capture(&self) -> bool {
        self.config.usage.contains(wgpu::TextureUsages::COPY_SRC)
    }

    pub fn resize(&mut self, gpu: &GpuContext, size: [u32; 2]) {
        if size[0] == 0 || size[1] == 0 {
            return;
        }
        self.config.width = size[0];
        self.config.height = size[1];
        self.surface.configure(&gpu.device, &self.config);
    }

    pub fn acquire(&mut self, gpu: &GpuContext) -> Result<Acquired, RenderError> {
        if std::mem::take(&mut self.reconfigure_pending) {
            self.surface.configure(&gpu.device, &self.config);
        }
        match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame) => Ok(Acquired::Frame(frame)),
            // Image valide mais configuration non optimale : on s'en sert (la sauter en boucle ne ferait que
            // perdre des frames) et la surface est reconfigurée à l'acquisition suivante.
            wgpu::CurrentSurfaceTexture::Suboptimal(frame) => {
                self.reconfigure_pending = true;
                Ok(Acquired::Frame(frame))
            }
            wgpu::CurrentSurfaceTexture::Outdated => {
                self.surface.configure(&gpu.device, &self.config);
                Ok(Acquired::Skip)
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                Ok(Acquired::Skip)
            }
            wgpu::CurrentSurfaceTexture::Lost => {
                Err(RenderError::Surface("surface perdue (Lost)".to_owned()))
            }
            wgpu::CurrentSurfaceTexture::Validation => Err(RenderError::Surface(
                "erreur de validation à l'acquisition de la surface".to_owned(),
            )),
        }
    }
}

/// Instance, adaptateur, device, file, surface et mode de présentation obtenu (lots R0, T-E4).
///
/// Ordre des champs = ordre de destruction (T-E3) : la surface (swapchain) est détruite AVANT le device et l'instance
/// dont elle dépend, comme le faisait la fin de run explicite du prototype.
pub struct DeviceState {
    pub swapchain: Swapchain,
    pub gpu: GpuContext,
}

/// Cibles HDR et profondeur, recréées au changement de taille.
pub struct RenderTargets {
    size: [u32; 2],
    pub hdr: wgpu::Texture,
    pub hdr_view: wgpu::TextureView,
    pub depth: wgpu::Texture,
    pub depth_view: wgpu::TextureView,
}

impl RenderTargets {
    pub fn new(device: &wgpu::Device, size: [u32; 2]) -> Self {
        let size = [size[0].max(1), size[1].max(1)];
        let extent = wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        };
        let make = |label: &str, format: wgpu::TextureFormat, usage: wgpu::TextureUsages| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: extent,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
            })
        };
        let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
        let hdr = make("hdr", HDR_FORMAT, usage | wgpu::TextureUsages::COPY_SRC);
        let depth = make("depth", DEPTH_FORMAT, usage);
        let hdr_view = hdr.create_view(&wgpu::TextureViewDescriptor::default());
        let depth_view = depth.create_view(&wgpu::TextureViewDescriptor::default());
        Self {
            size,
            hdr,
            hdr_view,
            depth,
            depth_view,
        }
    }

    pub fn size(&self) -> [u32; 2] {
        self.size
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(force_no_adapter: bool) -> RendererConfig {
        RendererConfig {
            present_mode: PresentModeRequest::Fifo,
            validation: false,
            force_no_adapter,
        }
    }

    #[test]
    fn requested_present_mode_is_kept_when_offered() {
        let offered = [wgpu::PresentMode::Fifo, wgpu::PresentMode::Immediate];
        assert_eq!(
            choose_present_mode(PresentModeRequest::Immediate, &offered),
            (PresentModeRequest::Immediate, None)
        );
        assert_eq!(
            choose_present_mode(PresentModeRequest::Fifo, &offered),
            (PresentModeRequest::Fifo, None)
        );
    }

    /// CA-14 : mode indisponible -> repli sur fifo, raison journalisée (nomme le mode demandé et les modes offerts).
    #[test]
    fn unavailable_present_mode_falls_back_to_fifo_with_a_reason() {
        let offered = [wgpu::PresentMode::Fifo, wgpu::PresentMode::Mailbox];
        let (obtained, reason) = choose_present_mode(PresentModeRequest::Immediate, &offered);
        assert_eq!(obtained, PresentModeRequest::Fifo);
        let reason = reason.expect("raison du repli");
        assert!(
            reason.contains("immediate") && reason.contains("Mailbox"),
            "{reason}"
        );
        let (obtained, reason) =
            choose_present_mode(PresentModeRequest::Mailbox, &[wgpu::PresentMode::Fifo]);
        assert_eq!(
            (obtained, reason.is_some()),
            (PresentModeRequest::Fifo, true)
        );
    }

    #[test]
    fn present_mode_names_match_the_cli() {
        assert_eq!(PresentModeRequest::Immediate.as_str(), "immediate");
        assert_eq!(PresentModeRequest::Mailbox.as_str(), "mailbox");
        assert_eq!(PresentModeRequest::Fifo.as_str(), "fifo");
    }

    /// CA-66 (volet rendu) : l'option de test refuse l'adaptateur sans toucher au GPU, avec une erreur typée.
    #[test]
    fn forced_absence_of_adapter_is_a_typed_error() {
        match probe_adapter(&config(true)) {
            Err(RenderError::NoCompatibleAdapter { reason }) => {
                assert!(reason.contains("--force-no-adapter"), "{reason}");
            }
            other => panic!("attendu NoCompatibleAdapter, obtenu {other:?}"),
        }
    }

    #[test]
    fn every_error_has_a_key_and_its_arguments() {
        let cases = [
            (
                RenderError::NoCompatibleAdapter { reason: "r".into() },
                "render-no-adapter",
                vec![("reason", "r")],
            ),
            (
                RenderError::DriverTooOld {
                    found: "1".into(),
                    required: "2".into(),
                },
                "render-driver-too-old",
                vec![("found", "1"), ("required", "2")],
            ),
            (
                RenderError::Surface("s".into()),
                "render-surface",
                vec![("detail", "s")],
            ),
            (
                RenderError::Device("d".into()),
                "render-device",
                vec![("detail", "d")],
            ),
        ];
        for (error, key, args) in cases {
            assert_eq!(error.message_key(), key);
            let expected: Vec<(String, String)> = args
                .into_iter()
                .map(|(k, v)| (k.to_owned(), v.to_owned()))
                .collect();
            assert_eq!(error.message_args(), expected);
            assert!(!error.to_string().is_empty());
        }
    }
}

/// Message d'un adaptateur refusé : nomme chaque fonctionnalité manquante (timestamps pour les mesures, BC pour les
/// textures), pour que la boîte de dialogue « GPU incompatible » dise quoi faire.
fn missing_features_reason(adapter_name: &str, missing: wgpu::Features) -> String {
    let mut parts = Vec::new();
    if missing.intersects(
        wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS,
    ) {
        parts.push("timestamps GPU (TIMESTAMP_QUERY + INSIDE_ENCODERS)");
    }
    if missing.contains(wgpu::Features::TEXTURE_COMPRESSION_BC) {
        parts.push("textures compressées BC (TEXTURE_COMPRESSION_BC)");
    }
    format!("{adapter_name} : {} non pris en charge", parts.join(" et "))
}

#[cfg(test)]
mod feature_tests {
    use super::*;

    #[test]
    fn bc_textures_are_required() {
        assert!(REQUIRED_FEATURES.contains(wgpu::Features::TEXTURE_COMPRESSION_BC));
    }

    #[test]
    fn the_refusal_names_every_missing_feature() {
        let reason = missing_features_reason(
            "GPU de test",
            wgpu::Features::TEXTURE_COMPRESSION_BC | wgpu::Features::TIMESTAMP_QUERY,
        );
        assert!(
            reason.contains("GPU de test")
                && reason.contains("BC")
                && reason.contains("timestamps")
        );
        let only_bc = missing_features_reason("X", wgpu::Features::TEXTURE_COMPRESSION_BC);
        assert!(only_bc.contains("BC") && !only_bc.contains("timestamps"));
    }
}
