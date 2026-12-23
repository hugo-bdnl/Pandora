//! Exposition automatique physique, bloom, tonemapping (lot R2, OD-2 A, D38). Dossier du lot ; shaders dans
//! `shaders/tonemap/`.
//!
//! Chaîne (toute sur le GPU, aucune relecture) :
//! 1. `exposure.wgsl` : histogramme de la luminance, mesure (voir le fichier), facteur d'affichage dans `ExposureBuffer` ;
//! 2. `bloom.wgsl` : réduction puis remontée sur `BLOOM_LEVELS` niveaux, à partir de valeurs d'affichage bornées ;
//! 3. `tonemap.wgsl` : exposition + bloom, Reinhard étendu, OETF sRGB, tramage, glyphes d'interface.
//!
//! Le facteur d'exposition est UNIQUE pour la frame : aucun gain n'est propre à une classe d'objets (CA-62 d). Le
//! réglage manuel est une compensation en EV : celle de la caméra du produit (`CameraView::exposure_bias_ev`, lue par
//! `photometry::effective_bias_ev`) s'ajoute à `PostSettings::set_exposure_bias_ev` (moteur, tests). Les marqueurs et points
//! d'affichage ne passent pas par cette chaîne (couche de glyphes en valeurs d'affichage, `markers::overlay`).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use bytemuck::{Pod, Zeroable};

use crate::device::GpuContext;
use crate::pass::{
    FrameInputs, FrameTargets, PassResult, RenderPass, TargetFormats, with_validation_scope,
};
use crate::photometry;
use crate::profiling::{Zone, zone};

const EXPOSURE_SHADER: &str = include_str!("../../shaders/tonemap/exposure.wgsl");
const BLOOM_SHADER: &str = include_str!("../../shaders/tonemap/bloom.wgsl");
const TONEMAP_SHADER: &str = include_str!("../../shaders/tonemap/tonemap.wgsl");

/// Niveaux de la chaîne de bloom (le premier a la moitié de la résolution de l'image).
pub const BLOOM_LEVELS: usize = 6;
/// Part de l'énergie de l'image réinjectée par le bloom, tous niveaux confondus (choix de réalisation, D15 : halo
/// discret, jamais un voile). Chaque niveau conserve l'énergie de la source ; le facteur appliqué à la somme est
/// donc `BLOOM_STRENGTH / BLOOM_LEVELS`.
pub const BLOOM_STRENGTH: f32 = 0.04;
/// Valeur d'affichage (exposée, linéaire) à partir de laquelle une source cesse d'alimenter le bloom. Sans borne, le
/// halo physique d'un point comme le Soleil (1e9 cd/m²) couvrirait l'écran entier ; avec elle, le halo garde une
/// extension finie. Choix de réalisation NON physique, présenté à l'owner comme option (rapport R2).
pub const BLOOM_INPUT_CLAMP: f32 = 64.0;
/// Valeur d'affichage linéaire reproduite en blanc par la courbe de Reinhard étendue.
pub const WHITE_POINT: f32 = 4.0;
/// Constante de temps de l'adaptation de l'exposition (s), en log2 : le temps pour parcourir 63 % d'un changement de
/// luminance. Choix de réalisation (paramètre d'appareil).
pub const ADAPTATION_TAU_S: f32 = 0.4;

/// État d'exposition de la frame, tel qu'écrit par le shader (octets 0..16 du tampon).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct ExposureReadout {
    /// Multiplicateur de la valeur stockée vers la valeur d'affichage linéaire.
    pub display_scale: f32,
    /// Luminance moyenne mesurée (cd/m²).
    pub avg_luminance_cd_m2: f32,
    /// EV100 correspondant.
    pub ev100: f32,
    pub pad: f32,
}

/// Tampon d'état de l'exposition, partagé entre les passes qui le lisent.
#[derive(Clone)]
pub struct ExposureBuffer {
    pub buffer: wgpu::Buffer,
}

impl ExposureBuffer {
    pub fn new(device: &wgpu::Device) -> Self {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("exposure-state"),
            size: std::mem::size_of::<ExposureReadout>() as u64,
            usage: wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::COPY_SRC
                | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self { buffer }
    }

    /// Relit l'état (tests et affichage de diagnostic ; attente GPU, jamais dans le chemin de frame).
    pub fn read(&self, gpu: &GpuContext) -> Result<ExposureReadout, String> {
        let staging = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("exposure-readback"),
            size: std::mem::size_of::<ExposureReadout>() as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("exposure-readback"),
            });
        encoder.copy_buffer_to_buffer(&self.buffer, 0, &staging, 0, staging.size());
        gpu.queue.submit([encoder.finish()]);
        let (sender, receiver) = std::sync::mpsc::channel();
        staging
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                let _ = sender.send(result);
            });
        gpu.device
            .poll(wgpu::PollType::Wait {
                submission_index: None,
                timeout: Some(crate::device::GPU_WAIT_TIMEOUT),
            })
            .map_err(|e| format!("attente GPU : {e}"))?;
        receiver
            .recv()
            .map_err(|e| format!("relecture : {e}"))?
            .map_err(|e| format!("mappage : {e}"))?;
        let readout = {
            let mapped = staging
                .slice(..)
                .get_mapped_range()
                .map_err(|e| format!("plage mappée : {e}"))?;
            *bytemuck::from_bytes::<ExposureReadout>(&mapped)
        };
        staging.unmap();
        Ok(readout)
    }
}

/// Réglages de l'appareil, modifiables depuis un autre fil (l'application) sans verrou.
#[derive(Debug)]
pub struct PostSettings {
    bias_ev_bits: AtomicU32,
    bloom: AtomicBool,
    shadows: AtomicBool,
    shadow_spacing_bits: AtomicU32,
    shadow_multi_weighted: AtomicBool,
    /// Participants du dernier plan d'ombres construit par la passe `planets` (0 : plan inactif). Lu par `run.json`.
    shadow_participants: AtomicU32,
}

impl Default for PostSettings {
    fn default() -> Self {
        Self {
            bias_ev_bits: AtomicU32::new(0.0f32.to_bits()),
            bloom: AtomicBool::new(true),
            shadows: AtomicBool::new(true),
            shadow_spacing_bits: AtomicU32::new(DEFAULT_SHADOW_SPACING.to_bits()),
            shadow_multi_weighted: AtomicBool::new(false),
            shadow_participants: AtomicU32::new(0),
        }
    }
}

impl PostSettings {
    /// Compensation d'exposition manuelle (EV, + : plus clair), ajoutée à la mesure automatique.
    pub fn set_exposure_bias_ev(&self, ev: f32) {
        let ev = if ev.is_finite() {
            ev.clamp(-8.0, 8.0)
        } else {
            0.0
        };
        self.bias_ev_bits.store(ev.to_bits(), Ordering::Relaxed);
    }

    pub fn exposure_bias_ev(&self) -> f32 {
        f32::from_bits(self.bias_ev_bits.load(Ordering::Relaxed))
    }

    /// Active ou coupe le bloom (mesures de coût, comparaisons).
    pub fn set_bloom_enabled(&self, enabled: bool) {
        self.bloom.store(enabled, Ordering::Relaxed);
    }

    pub fn bloom_enabled(&self) -> bool {
        self.bloom.load(Ordering::Relaxed)
    }

    /// Active ou coupe les ombres et éclipses (lot 2a) : mesure du sous-budget « ombres » (coût avec / sans), comparaisons.
    pub fn set_shadows_enabled(&self, enabled: bool) {
        self.shadows.store(enabled, Ordering::Relaxed);
    }

    pub fn shadows_enabled(&self) -> bool {
        self.shadows.load(Ordering::Relaxed)
    }

    /// Enregistré par la passe `planets` à chaque frame : nombre de participants du plan d'ombres construit (0 : ombres coupées
    /// ou plan inactif, `radius_scale > 1`).
    pub fn record_shadow_participants(&self, count: usize) {
        self.shadow_participants
            .store(u32::try_from(count).unwrap_or(u32::MAX), Ordering::Relaxed);
    }

    /// Participants du plan d'ombres de la dernière frame préparée (`run.json`, `shadows.participants`).
    pub fn shadow_participants(&self) -> usize {
        self.shadow_participants.load(Ordering::Relaxed) as usize
    }

    /// Espacement des points de contrôle de la fonction d'ombre dans l'atmosphère, en fraction de l'échelle de la pénombre
    /// (`shadows::march_spacing_m`) ; 0 = évaluation exacte à chaque pas (référence des tests de l'optimisation). Non fini ou
    /// négatif : 0.
    pub fn set_shadow_spacing(&self, factor: f32) {
        let factor = if factor.is_finite() {
            factor.max(0.0)
        } else {
            0.0
        };
        self.shadow_spacing_bits
            .store(factor.to_bits(), Ordering::Relaxed);
    }

    pub fn shadow_spacing(&self) -> f32 {
        f32::from_bits(self.shadow_spacing_bits.load(Ordering::Relaxed))
    }

    /// Essai (mesure de l'erreur de la diffusion multiple, lot 2a) : pondère aussi la diffusion multiple par la fraction du
    /// flux solaire au point de diffusion. Désactivé par défaut.
    pub fn set_shadow_multi_weighted(&self, enabled: bool) {
        self.shadow_multi_weighted.store(enabled, Ordering::Relaxed);
    }

    pub fn shadow_multi_weighted(&self) -> bool {
        self.shadow_multi_weighted.load(Ordering::Relaxed)
    }
}

/// Espacement par défaut des points de contrôle de la fonction d'ombre dans l'atmosphère (voir `PostSettings::set_shadow_spacing`).
pub const DEFAULT_SHADOW_SPACING: f32 = 0.015;

/// Histogramme d'exposition : deux jeux de 128 classes (`exposure.wgsl`).
const HISTOGRAM_BYTES: u64 = 256 * 4;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ExposureParams {
    size: [u32; 2],
    bias_ev: f32,
    dt_s: f32,
    pre_exposure: f32,
    floor_lum: f32,
    ceil_lum: f32,
    middle_grey: f32,
    tau_s: f32,
    highlight_display: f32,
    highlight_tail: f32,
    ceil_bright_lum: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct BloomParams {
    texel: [f32; 2],
    clamp_value: f32,
    pad: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct FinalParams {
    bloom_factor: f32,
    white_point: f32,
    frame: u32,
    pad: u32,
}

/// Ressources qui dépendent de la taille de la cible.
struct SizedResources {
    size: [u32; 2],
    /// Niveaux de bloom (RGBA16F), du plus grand au plus petit.
    bloom: Vec<(wgpu::Texture, wgpu::TextureView)>,
    bloom_params: Vec<wgpu::Buffer>,
}

/// Liaisons qui dépendent des vues de la frame (cible HDR, glyphes) : refaites après chaque redimensionnement.
struct Bindings {
    exposure: wgpu::BindGroup,
    /// Réduction : indice 0 lit l'image HDR, indice i lit le niveau i - 1.
    down: Vec<wgpu::BindGroup>,
    /// Remontée : indice i (1..) lit le niveau i et écrit le niveau i - 1.
    up: Vec<wgpu::BindGroup>,
    last: wgpu::BindGroup,
}

pub struct TonemapPass {
    exposure_pipeline: wgpu::ComputePipeline,
    resolve_pipeline: wgpu::ComputePipeline,
    exposure_layout: wgpu::BindGroupLayout,
    down_first: wgpu::RenderPipeline,
    down: wgpu::RenderPipeline,
    up: wgpu::RenderPipeline,
    bloom_layout: wgpu::BindGroupLayout,
    bloom_first_layout: wgpu::BindGroupLayout,
    last: wgpu::RenderPipeline,
    last_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    exposure: ExposureBuffer,
    histogram: wgpu::Buffer,
    exposure_params: wgpu::Buffer,
    final_params: wgpu::Buffer,
    settings: Arc<PostSettings>,
    glyphs: Option<wgpu::TextureView>,
    sized: Option<SizedResources>,
    bindings: Option<Bindings>,
    /// Instant mural de la frame précédente (s) ; `None` : première frame, exposition sans adaptation.
    last_time_s: Option<f64>,
    bloom_active: bool,
}

fn bgl_texture(binding: u32, filterable: bool) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT | wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

fn bgl_buffer(
    binding: u32,
    ty: wgpu::BufferBindingType,
    stages: wgpu::ShaderStages,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: stages,
        ty: wgpu::BindingType::Buffer {
            ty,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

impl TonemapPass {
    pub fn new(
        gpu: &GpuContext,
        formats: &TargetFormats,
        exposure: ExposureBuffer,
        settings: Arc<PostSettings>,
    ) -> PassResult<Self> {
        with_validation_scope(&gpu.device, || {
            Self::build(gpu, formats, exposure, settings)
        })
    }

    fn build(
        gpu: &GpuContext,
        formats: &TargetFormats,
        exposure: ExposureBuffer,
        settings: Arc<PostSettings>,
    ) -> Self {
        let device = &gpu.device;
        let compute = wgpu::ShaderStages::COMPUTE;
        let exposure_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("exposure"),
            entries: &[
                bgl_texture(0, false),
                bgl_buffer(
                    1,
                    wgpu::BufferBindingType::Storage { read_only: false },
                    compute,
                ),
                bgl_buffer(2, wgpu::BufferBindingType::Uniform, compute),
                bgl_buffer(
                    3,
                    wgpu::BufferBindingType::Storage { read_only: false },
                    compute,
                ),
            ],
        });
        let exposure_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("exposure"),
            source: wgpu::ShaderSource::Wgsl(EXPOSURE_SHADER.into()),
        });
        let exposure_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("exposure"),
            bind_group_layouts: &[Some(&exposure_layout)],
            immediate_size: 0,
        });
        let compute_pipeline = |entry: &str| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout: Some(&exposure_pl),
                module: &exposure_module,
                entry_point: Some(entry),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                cache: None,
            })
        };
        let exposure_pipeline = compute_pipeline("histogram");
        let resolve_pipeline = compute_pipeline("resolve");

        let fragment = wgpu::ShaderStages::FRAGMENT;
        let bloom_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("bloom"),
            entries: &[
                bgl_texture(0, true),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: fragment,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                bgl_buffer(
                    2,
                    wgpu::BufferBindingType::Storage { read_only: true },
                    fragment,
                ),
                bgl_buffer(3, wgpu::BufferBindingType::Uniform, fragment),
            ],
        });
        // Première réduction : la source est le HDR `Rgba32Float`, non filtrable (ADR-0026) ; lue par `textureLoad`.
        let bloom_first_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("bloom-first"),
                entries: &[
                    bgl_texture(0, false),
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: fragment,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                    bgl_buffer(
                        2,
                        wgpu::BufferBindingType::Storage { read_only: true },
                        fragment,
                    ),
                    bgl_buffer(3, wgpu::BufferBindingType::Uniform, fragment),
                ],
            });
        let bloom_first_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("bloom-first"),
            bind_group_layouts: &[Some(&bloom_first_layout)],
            immediate_size: 0,
        });
        let bloom_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("bloom"),
            source: wgpu::ShaderSource::Wgsl(BLOOM_SHADER.into()),
        });
        let bloom_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("bloom"),
            bind_group_layouts: &[Some(&bloom_layout)],
            immediate_size: 0,
        });
        let fullscreen = |label: &str,
                          module: &wgpu::ShaderModule,
                          layout: &wgpu::PipelineLayout,
                          fs: &str,
                          format: wgpu::TextureFormat,
                          blend: Option<wgpu::BlendState>| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module,
                    entry_point: Some("vs_main"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module,
                    entry_point: Some(fs),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let bloom_format = wgpu::TextureFormat::Rgba16Float;
        let additive = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Zero,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
        };
        let down_first = fullscreen(
            "bloom-down-first",
            &bloom_module,
            &bloom_first_pl,
            "fs_down_first",
            bloom_format,
            None,
        );
        let down = fullscreen(
            "bloom-down",
            &bloom_module,
            &bloom_pl,
            "fs_down",
            bloom_format,
            None,
        );
        let up = fullscreen(
            "bloom-up",
            &bloom_module,
            &bloom_pl,
            "fs_up",
            bloom_format,
            Some(additive),
        );

        let last_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("tonemap"),
            entries: &[
                bgl_texture(0, false),
                bgl_texture(1, true),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: fragment,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                bgl_texture(3, false),
                bgl_buffer(
                    4,
                    wgpu::BufferBindingType::Storage { read_only: true },
                    fragment,
                ),
                bgl_buffer(5, wgpu::BufferBindingType::Uniform, fragment),
            ],
        });
        let tonemap_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("tonemap"),
            source: wgpu::ShaderSource::Wgsl(TONEMAP_SHADER.into()),
        });
        let tonemap_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("tonemap"),
            bind_group_layouts: &[Some(&last_layout)],
            immediate_size: 0,
        });
        let last = fullscreen(
            "tonemap",
            &tonemap_module,
            &tonemap_pl,
            "fs_main",
            formats.swapchain,
            None,
        );

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("bloom"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let histogram = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("exposure-histogram"),
            size: HISTOGRAM_BYTES,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let uniform = |label: &str, size: usize| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: size as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        // État initial : facteur 1, pas de mesure ; la première frame saute à la valeur mesurée.
        gpu.queue.write_buffer(
            &exposure.buffer,
            0,
            bytemuck::bytes_of(&ExposureReadout {
                display_scale: 1.0,
                avg_luminance_cd_m2: 0.0,
                ev100: 0.0,
                pad: 0.0,
            }),
        );
        gpu.queue
            .write_buffer(&histogram, 0, &[0u8; HISTOGRAM_BYTES as usize]);
        Self {
            exposure_pipeline,
            resolve_pipeline,
            exposure_layout,
            down_first,
            down,
            up,
            bloom_layout,
            bloom_first_layout,
            last,
            last_layout,
            sampler,
            exposure,
            histogram,
            exposure_params: uniform("exposure-params", std::mem::size_of::<ExposureParams>()),
            final_params: uniform("tonemap-params", std::mem::size_of::<FinalParams>()),
            settings,
            glyphs: None,
            sized: None,
            bindings: None,
            last_time_s: None,
            bloom_active: true,
        }
    }

    /// Tailles des niveaux de bloom pour une image de `size`.
    pub fn bloom_sizes(size: [u32; 2]) -> Vec<[u32; 2]> {
        let mut sizes = Vec::with_capacity(BLOOM_LEVELS);
        let mut current = [size[0].div_ceil(2).max(1), size[1].div_ceil(2).max(1)];
        for _ in 0..BLOOM_LEVELS {
            sizes.push(current);
            current = [(current[0] / 2).max(1), (current[1] / 2).max(1)];
        }
        sizes
    }

    fn make_sized(&self, gpu: &GpuContext, size: [u32; 2]) -> SizedResources {
        let device = &gpu.device;
        let bloom = Self::bloom_sizes(size)
            .into_iter()
            .enumerate()
            .map(|(level, s)| {
                let texture = device.create_texture(&wgpu::TextureDescriptor {
                    label: Some(&format!("bloom-{level}")),
                    size: wgpu::Extent3d {
                        width: s[0],
                        height: s[1],
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba16Float,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                });
                let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
                (texture, view)
            })
            .collect();
        // Un tampon de paramètres par passe : réduction (BLOOM_LEVELS) puis remontée (BLOOM_LEVELS - 1).
        let bloom_params = (0..2 * BLOOM_LEVELS)
            .map(|i| {
                device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(&format!("bloom-params-{i}")),
                    size: std::mem::size_of::<BloomParams>() as u64,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                })
            })
            .collect();
        SizedResources {
            size,
            bloom,
            bloom_params,
        }
    }

    fn make_bindings(
        &self,
        gpu: &GpuContext,
        sized: &SizedResources,
        hdr_view: &wgpu::TextureView,
        glyphs: &wgpu::TextureView,
    ) -> Bindings {
        let device = &gpu.device;
        let exposure = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("exposure"),
            layout: &self.exposure_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(hdr_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: self.histogram.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: self.exposure_params.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: self.exposure.buffer.as_entire_binding(),
                },
            ],
        });
        let bloom_group = |label: &str,
                           layout: &wgpu::BindGroupLayout,
                           view: &wgpu::TextureView,
                           params: &wgpu::Buffer| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: self.exposure.buffer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: params.as_entire_binding(),
                    },
                ],
            })
        };
        let down = (0..BLOOM_LEVELS)
            .map(|i| {
                let (layout, source) = if i == 0 {
                    (&self.bloom_first_layout, hdr_view)
                } else {
                    (&self.bloom_layout, &sized.bloom[i - 1].1)
                };
                bloom_group("bloom-down", layout, source, &sized.bloom_params[i])
            })
            .collect();
        let up = (0..BLOOM_LEVELS)
            .map(|i| {
                bloom_group(
                    "bloom-up",
                    &self.bloom_layout,
                    &sized.bloom[i].1,
                    &sized.bloom_params[BLOOM_LEVELS + i],
                )
            })
            .collect();
        let last = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("tonemap"),
            layout: &self.last_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(hdr_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&sized.bloom[0].1),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(glyphs),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: self.exposure.buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: self.final_params.as_entire_binding(),
                },
            ],
        });
        Bindings {
            exposure,
            down,
            up,
            last,
        }
    }

    fn write_params(&mut self, gpu: &GpuContext, frame: &FrameInputs<'_>) {
        let Some(sized) = &self.sized else {
            return;
        };
        let dt = self
            .last_time_s
            .map_or(0.0, |last| (frame.wall_time_s - last).max(0.0));
        self.last_time_s = Some(frame.wall_time_s);
        let exposure = ExposureParams {
            size: sized.size,
            bias_ev: photometry::effective_bias_ev(
                f64::from(frame.camera.exposure_bias_ev),
                f64::from(self.settings.exposure_bias_ev()),
            ) as f32,
            dt_s: dt as f32,
            pre_exposure: photometry::HDR_PRE_EXPOSURE as f32,
            floor_lum: photometry::METER_FLOOR_CD_M2 as f32,
            ceil_lum: photometry::METER_CEILING_CD_M2 as f32,
            middle_grey: photometry::MIDDLE_GREY as f32,
            tau_s: ADAPTATION_TAU_S,
            highlight_display: photometry::HIGHLIGHT_DISPLAY as f32,
            highlight_tail: photometry::HIGHLIGHT_TAIL as f32,
            ceil_bright_lum: photometry::METER_CEILING_BRIGHT_CD_M2 as f32,
        };
        gpu.queue
            .write_buffer(&self.exposure_params, 0, bytemuck::bytes_of(&exposure));
        self.bloom_active = self.settings.bloom_enabled();
        let last = FinalParams {
            bloom_factor: if self.bloom_active {
                BLOOM_STRENGTH / BLOOM_LEVELS as f32
            } else {
                0.0
            },
            white_point: WHITE_POINT,
            frame: frame.frame_index as u32,
            pad: 0,
        };
        gpu.queue
            .write_buffer(&self.final_params, 0, bytemuck::bytes_of(&last));
        let sizes = Self::bloom_sizes(sized.size);
        for level in 0..BLOOM_LEVELS {
            // Réduction : la source est l'image (niveau 0) ou le niveau précédent.
            let src = if level == 0 {
                sized.size
            } else {
                sizes[level - 1]
            };
            let down = BloomParams {
                texel: [1.0 / src[0] as f32, 1.0 / src[1] as f32],
                clamp_value: BLOOM_INPUT_CLAMP,
                pad: 0.0,
            };
            gpu.queue
                .write_buffer(&sized.bloom_params[level], 0, bytemuck::bytes_of(&down));
            // Remontée : la source est le niveau `level`.
            let up = BloomParams {
                texel: [1.0 / sizes[level][0] as f32, 1.0 / sizes[level][1] as f32],
                clamp_value: BLOOM_INPUT_CLAMP,
                pad: 0.0,
            };
            gpu.queue.write_buffer(
                &sized.bloom_params[BLOOM_LEVELS + level],
                0,
                bytemuck::bytes_of(&up),
            );
        }
    }
}

/// Passe plein écran dans `view` (effacée ou chargée).
fn fullscreen_pass(
    encoder: &mut wgpu::CommandEncoder,
    label: &str,
    view: &wgpu::TextureView,
    load: wgpu::LoadOp<wgpu::Color>,
    pipeline: &wgpu::RenderPipeline,
    bind_group: &wgpu::BindGroup,
) {
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load,
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, bind_group, &[]);
    pass.draw(0..3, 0..1);
}

impl RenderPass for TonemapPass {
    fn name(&self) -> &'static str {
        "tonemap"
    }

    fn resize(&mut self, gpu: &GpuContext, size: [u32; 2], _formats: &TargetFormats) {
        self.sized = Some(self.make_sized(gpu, size));
        self.bindings = None;
    }

    fn set_glyph_layer(&mut self, view: &wgpu::TextureView) {
        self.glyphs = Some(view.clone());
        self.bindings = None;
    }

    fn prepare(&mut self, gpu: &GpuContext, frame: &FrameInputs<'_>) {
        let _wgpu = zone(Zone::Wgpu);
        self.write_params(gpu, frame);
    }

    fn record(
        &mut self,
        gpu: &GpuContext,
        _frame: &FrameInputs<'_>,
        targets: &FrameTargets<'_>,
        encoder: &mut wgpu::CommandEncoder,
    ) {
        let (Some(sized), Some(swapchain), Some(glyphs)) =
            (&self.sized, targets.swapchain_view, &self.glyphs)
        else {
            return;
        };
        if self.bindings.is_none() {
            let _ours = zone(Zone::Ours);
            let _wgpu = zone(Zone::Wgpu);
            self.bindings = Some(self.make_bindings(gpu, sized, targets.hdr_view, glyphs));
        }
        let Some(bindings) = &self.bindings else {
            return;
        };
        let _wgpu = zone(Zone::Wgpu);
        // 1-2. Mesure de l'exposition.
        let groups = [sized.size[0].div_ceil(32), sized.size[1].div_ceil(32)];
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("exposure-histogram"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.exposure_pipeline);
            pass.set_bind_group(0, &bindings.exposure, &[]);
            pass.dispatch_workgroups(groups[0], groups[1], 1);
        }
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("exposure-resolve"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.resolve_pipeline);
            pass.set_bind_group(0, &bindings.exposure, &[]);
            pass.dispatch_workgroups(1, 1, 1);
        }
        // 3. Bloom.
        if self.bloom_active {
            for level in 0..BLOOM_LEVELS {
                let pipeline = if level == 0 {
                    &self.down_first
                } else {
                    &self.down
                };
                fullscreen_pass(
                    encoder,
                    "bloom-down",
                    &sized.bloom[level].1,
                    wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    pipeline,
                    &bindings.down[level],
                );
            }
            for level in (1..BLOOM_LEVELS).rev() {
                fullscreen_pass(
                    encoder,
                    "bloom-up",
                    &sized.bloom[level - 1].1,
                    wgpu::LoadOp::Load,
                    &self.up,
                    &bindings.up[level],
                );
            }
        }
        // 4. Image finale (écrit tous les pixels de la swapchain).
        fullscreen_pass(
            encoder,
            "tonemap",
            swapchain,
            wgpu::LoadOp::Clear(wgpu::Color::BLACK),
            &self.last,
            &bindings.last,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shadow_participants_are_recorded_for_the_run_report() {
        let settings = PostSettings::default();
        assert_eq!(settings.shadow_participants(), 0);
        settings.record_shadow_participants(25);
        assert_eq!(settings.shadow_participants(), 25);
        settings.record_shadow_participants(0);
        assert_eq!(settings.shadow_participants(), 0);
    }

    #[test]
    fn gpu_structures_have_the_layout_the_shaders_expect() {
        assert_eq!(std::mem::size_of::<ExposureParams>(), 48);
        assert_eq!(std::mem::size_of::<BloomParams>(), 16);
        assert_eq!(std::mem::size_of::<FinalParams>(), 16);
        assert_eq!(std::mem::size_of::<ExposureReadout>(), 16);
    }

    #[test]
    fn the_bloom_chain_halves_each_level_down_to_one_texel() {
        let sizes = TonemapPass::bloom_sizes([1920, 1080]);
        assert_eq!(sizes.len(), BLOOM_LEVELS);
        assert_eq!(sizes[0], [960, 540]);
        assert_eq!(sizes[5], [30, 16]);
        assert_eq!(TonemapPass::bloom_sizes([3, 1])[5], [1, 1]);
    }

    #[test]
    fn the_exposure_bias_is_clamped_and_finite() {
        let settings = PostSettings::default();
        settings.set_exposure_bias_ev(2.5);
        assert_eq!(settings.exposure_bias_ev(), 2.5);
        settings.set_exposure_bias_ev(100.0);
        assert_eq!(settings.exposure_bias_ev(), 8.0);
        settings.set_exposure_bias_ev(f32::NAN);
        assert_eq!(settings.exposure_bias_ev(), 0.0);
    }

    #[test]
    fn the_three_shaders_are_valid_wgsl() {
        for (name, source) in [
            ("exposure", EXPOSURE_SHADER),
            ("bloom", BLOOM_SHADER),
            ("tonemap", TONEMAP_SHADER),
        ] {
            let module = naga::front::wgsl::parse_str(source)
                .unwrap_or_else(|e| panic!("{name} : {}", e.emit_to_string(source)));
            naga::valid::Validator::new(
                naga::valid::ValidationFlags::all(),
                naga::valid::Capabilities::all(),
            )
            .validate(&module)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"));
        }
    }
}
