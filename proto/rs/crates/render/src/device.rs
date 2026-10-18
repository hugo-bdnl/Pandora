//! Instance, adaptateur, device, surface, swapchain et cibles de rendu (F1).
//!
//! Vulkan uniquement. Modes de présentation `immediate` (mesures) et `fifo`. Les couches de validation sont
//! demandées explicitement (`validation`), jamais déduites de la configuration de build.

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

/// Erreur d'initialisation GPU.
#[derive(Debug)]
pub struct GpuError(pub String);

impl fmt::Display for GpuError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "erreur GPU : {}", self.0)
    }
}

impl std::error::Error for GpuError {}

/// Mode de présentation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresentMode {
    Immediate,
    Fifo,
}

impl PresentMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Immediate => "immediate",
            Self::Fifo => "fifo",
        }
    }

    fn to_wgpu(self) -> wgpu::PresentMode {
        match self {
            Self::Immediate => wgpu::PresentMode::Immediate,
            Self::Fifo => wgpu::PresentMode::Fifo,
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
    ) -> Result<Self, GpuError> {
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: false,
            compatible_surface,
            apply_limit_buckets: false,
        }))
        .map_err(|e| GpuError(format!("aucun adaptateur Vulkan : {e}")))?;

        let required_features =
            wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS;
        if !adapter.features().contains(required_features) {
            return Err(GpuError(
                "timestamps GPU (TIMESTAMP_QUERY + INSIDE_ENCODERS) non pris en charge".to_string(),
            ));
        }
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("pandora-device"),
            required_features,
            required_limits: adapter.limits(),
            ..Default::default()
        }))
        .map_err(|e| GpuError(format!("création du device : {e}")))?;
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
}

/// Surface configurée et sa configuration courante.
pub struct Swapchain {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
}

/// Résultat d'une acquisition.
pub enum Acquired {
    /// Image acquise, à présenter après le rendu.
    Frame(wgpu::SurfaceTexture),
    /// Aucune image cette fois (fenêtre masquée, délai, surface reconfigurée) : sauter la frame.
    Skip,
}

impl Swapchain {
    pub fn new(
        gpu: &GpuContext,
        surface: wgpu::Surface<'static>,
        size: [u32; 2],
        present_mode: PresentMode,
    ) -> Result<Self, GpuError> {
        let caps = surface.get_capabilities(&gpu.adapter);
        if !caps.formats.contains(&SWAPCHAIN_FORMAT) {
            return Err(GpuError(format!(
                "format {SWAPCHAIN_FORMAT:?} absent de la surface"
            )));
        }
        let wanted = present_mode.to_wgpu();
        if !caps.present_modes.contains(&wanted) {
            return Err(GpuError(format!(
                "mode de présentation {wanted:?} non pris en charge ({:?})",
                caps.present_modes
            )));
        }
        let mut config = surface
            .get_default_config(&gpu.adapter, size[0].max(1), size[1].max(1))
            .ok_or_else(|| GpuError("surface incompatible avec l'adaptateur".to_string()))?;
        config.usage = wgpu::TextureUsages::RENDER_ATTACHMENT;
        // Captures PNG des scénarios (copie vers un tampon) : demandée seulement si la surface la propose.
        if caps.usages.contains(wgpu::TextureUsages::COPY_SRC) {
            config.usage |= wgpu::TextureUsages::COPY_SRC;
        }

        config.format = SWAPCHAIN_FORMAT;
        config.present_mode = wanted;
        config.desired_maximum_frame_latency = 2;
        surface.configure(&gpu.device, &config);
        Ok(Self { surface, config })
    }

    pub fn size(&self) -> [u32; 2] {
        [self.config.width, self.config.height]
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

    pub fn acquire(&mut self, gpu: &GpuContext) -> Result<Acquired, GpuError> {
        match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame) => Ok(Acquired::Frame(frame)),
            wgpu::CurrentSurfaceTexture::Suboptimal(frame) => {
                drop(frame);
                self.surface.configure(&gpu.device, &self.config);
                Ok(Acquired::Skip)
            }
            wgpu::CurrentSurfaceTexture::Outdated => {
                self.surface.configure(&gpu.device, &self.config);
                Ok(Acquired::Skip)
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                Ok(Acquired::Skip)
            }
            wgpu::CurrentSurfaceTexture::Lost => Err(GpuError("surface perdue (Lost)".to_string())),
            wgpu::CurrentSurfaceTexture::Validation => Err(GpuError(
                "erreur de validation à l'acquisition de la surface".to_string(),
            )),
        }
    }
}

/// Cibles HDR et profondeur, recréées au changement de taille.
pub struct RenderTargets {
    size: [u32; 2],
    pub hdr: wgpu::Texture,
    pub hdr_view: wgpu::TextureView,
    _depth: wgpu::Texture,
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
        let hdr = make(
            "hdr",
            HDR_FORMAT,
            usage | wgpu::TextureUsages::COPY_SRC,
        );
        let depth = make("depth", DEPTH_FORMAT, usage);
        let hdr_view = hdr.create_view(&wgpu::TextureViewDescriptor::default());
        let depth_view = depth.create_view(&wgpu::TextureViewDescriptor::default());
        Self {
            size,
            hdr,
            hdr_view,
            _depth: depth,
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

    #[test]
    fn module_is_declared() {}

    #[test]
    fn present_mode_names_match_the_cli() {
        assert_eq!(PresentMode::Immediate.as_str(), "immediate");
        assert_eq!(PresentMode::Fifo.as_str(), "fifo");
    }
}
