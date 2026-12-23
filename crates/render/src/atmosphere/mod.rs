//! Diffusion atmosphérique (Hillaire 2020, validée contre Bruneton, banc B6) (lot R2). Dossier du lot ; shaders dans
//! `shaders/atmosphere/`.
//!
//! Deux emplacements du graphe :
//! - `atmosphere_lut` : tables de transmittance (256 x 64), de diffusion multiple (32 x 32) et d'éclairement du sol
//!   (128 x 1, `hillaire-2020` : éclairement du sol par le ciel, décision D50), calculées UNE fois, à la
//!   création de la passe, dans leur propre soumission (elles ne dépendent que des paramètres de l'atmosphère). Calculées
//!   dans la frame, elles seraient perdues si la première frame était sautée (acquisition de la swapchain expirée : la
//!   scène enregistrée est détruite sans être soumise) et l'atmosphère serait ensuite rendue avec des tables vides ;
//! - `atmosphere` : pour chaque corps qui a une atmosphère, un rayon de vue intégré pas à pas par pixel dans l'empreinte
//!   de la coquille, borné par la profondeur de la scène.
//!
//! Licences : le modèle est celui de l'article de Hillaire (EGSR 2020), les équations et la paramétrisation sont
//! réécrites ici ; le dépôt `sebh/UnrealEngineSkyAtmosphere` (licence MIT, vérifiée le 2026-11-03) n'a servi qu'à
//! relever les valeurs des coefficients physiques de la Terre, citées plus bas. Aucun code recopié. Le banc B6
//! (`tests/b6_atmosphere.rs`) compare le résultat à une référence Monte Carlo du même transfert radiatif (`reference.rs`, écart au modèle de Bruneton expliqué dans le rapport R2).
//!
//! Limites assumées (rapport R2) : pas de table de vue du ciel ni de volume de perspective aérienne (le rayon est intégré
//! pour chaque pixel) ; pas de nuages ni d'ombre portée des anneaux sur l'atmosphère. L'ombre de la Lune sur la colonne d'air (lot 2a, `shadows`) pondère la diffusion simple ; limites : `measurements/2a/README.md`.

pub mod reference;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use bytemuck::{Pod, Zeroable};
use glam::DVec3;
use pandora_coords::UniversePos;

use crate::device::GpuContext;
use crate::frame::displayed_radius_m;
use crate::light::dominant;
use crate::pass::{
    FrameInputs, FrameTargets, PassResult, RenderPass, TargetFormats, with_validation_scope,
};
use crate::photometry;
use crate::planet::sphere_footprint;
use crate::planet::view::ViewUniform;
use crate::profiling::{Zone, zone};
use crate::shadows::{ShadowPlans, ShadowSet, ShadowSources};
use crate::tonemap::PostSettings;

const COMMON: &str = include_str!("../../shaders/atmosphere/common.part.wgsl");
const LUT: &str = include_str!("../../shaders/atmosphere/lut.part.wgsl");
const RENDER: &str = include_str!("../../shaders/atmosphere/atmosphere.part.wgsl");

/// Nombre maximal d'atmosphères dessinées par frame.
pub const MAX_DRAWS: usize = 2;

/// Paramètres physiques d'une atmosphère (kilomètres).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AtmosphereDef {
    pub key: &'static str,
    pub ground_radius_km: f32,
    pub top_radius_km: f32,
    pub rayleigh_scale_height_km: f32,
    pub mie_scale_height_km: f32,
    pub rayleigh_scattering_per_km: [f32; 3],
    pub mie_scattering_per_km: f32,
    pub mie_extinction_per_km: f32,
    pub mie_g: f32,
    pub ozone_absorption_per_km: [f32; 3],
    pub ozone_center_km: f32,
    pub ozone_half_width_km: f32,
    pub ground_albedo: f32,
}

/// Terre. Coefficients de Hillaire 2020 (relevés le 2026-11-03 dans `Application/SkyAtmosphereCommon.cpp` du dépôt
/// MIT `sebh/UnrealEngineSkyAtmosphere`) : Rayleigh 0,005802 / 0,013558 / 0,033100 km⁻¹ (échelle 8 km), Mie diffusion
/// 0,003996 km⁻¹ et extinction 0,004440 km⁻¹ (échelle 1,2 km, g = 0,8), ozone 0,000650 / 0,001881 / 0,000085 km⁻¹ en
/// tente de demi-largeur 15 km centrée à 25 km. Le sommet est à 100 km (ligne de Kármán, choix de l'article).
/// Rayon du sol 6 371,0 km : rayon moyen volumétrique, NSSDC « Earth Fact Sheet » (consultée le 2026-11-03) ; albédo du
/// sol 0,294 : albédo de Bond de la même fiche (le dépôt de Hillaire utilise 0).
pub const EARTH: AtmosphereDef = AtmosphereDef {
    key: "earth",
    ground_radius_km: 6371.0,
    top_radius_km: 6471.0,
    rayleigh_scale_height_km: 8.0,
    mie_scale_height_km: 1.2,
    rayleigh_scattering_per_km: [0.005_802, 0.013_558, 0.033_100],
    mie_scattering_per_km: 0.003_996,
    mie_extinction_per_km: 0.004_440,
    mie_g: 0.8,
    ozone_absorption_per_km: [0.000_650, 0.001_881, 0.000_085],
    ozone_center_km: 25.0,
    ozone_half_width_km: 15.0,
    ground_albedo: 0.294,
};

/// Atmosphère d'une clé de matériau.
pub fn def_for(key: &str) -> Option<&'static AtmosphereDef> {
    (key == EARTH.key).then_some(&EARTH)
}

/// Écart relatif sous lequel le rayon du corps est le rayon nominal de la coquille : le jeu de données donne 6 371 008,4 m
/// pour la Terre (UAI, rayon moyen) et la coquille 6 371,0 km (NSSDC, volumétrique), soit 1,3e-6 d'écart, deux sources
/// du même rayon. Une masse modifiée déplace le rayon de plusieurs ordres de grandeur de plus (1 % de masse : 3e-3).
const NOMINAL_RADIUS_TOLERANCE: f64 = 1.0e-5;

/// Échelle de la coquille (mètres par kilomètre de `def`) d'un corps de rayon `body_radius_m` dessiné au rayon
/// `displayed_m` (échelle d'affichage comprise). La coquille (sol, sommet, hauteurs d'échelle) est à rayon fixe : elle doit
/// suivre le rayon DESSINÉ. Rapportée au rayon du corps (ancien calcul : `displayed / body_radius`), elle ne retenait que le
/// facteur d'affichage : un corps de masse réduite (rayon sous celui de `def`) gardait un sol de coquille plus grand que
/// sa sphère, `h = r - ground_radius` devenait négatif, la densité divergeait et le voile de Rayleigh couvrait le disque.
/// Au rayon nominal (à `NOMINAL_RADIUS_TOLERANCE` près) le rapport reste celui du corps : la passe de référence de la
/// Terre est inchangée. `None` si le rayon dessiné n'est pas fini et > 0.
fn shell_scale(def: &AtmosphereDef, body_radius_m: f64, displayed_m: f64) -> Option<f64> {
    let nominal_m = f64::from(def.ground_radius_km) * 1000.0;
    let anchor_m = if (body_radius_m / nominal_m - 1.0).abs() <= NOMINAL_RADIUS_TOLERANCE {
        body_radius_m
    } else {
        nominal_m
    };
    let scale = displayed_m / anchor_m;
    (scale.is_finite() && scale > 0.0).then_some(scale)
}

/// Miroir du `struct Atmosphere` de `common.wgsl` (96 octets).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct AtmosphereUniform {
    pub radii_scale_heights: [f32; 4],
    pub rayleigh_scattering_g: [f32; 4],
    pub mie_scattering_ozone_center: [f32; 4],
    pub mie_extinction_ozone_width: [f32; 4],
    pub ozone_absorption: [f32; 4],
    pub ground_albedo: [f32; 4],
}

impl AtmosphereDef {
    pub fn uniform(&self) -> AtmosphereUniform {
        let m = self.mie_scattering_per_km;
        let e = self.mie_extinction_per_km;
        let [rx, ry, rz] = self.rayleigh_scattering_per_km;
        let [ox, oy, oz] = self.ozone_absorption_per_km;
        let a = self.ground_albedo;
        AtmosphereUniform {
            radii_scale_heights: [
                self.ground_radius_km,
                self.top_radius_km,
                self.rayleigh_scale_height_km,
                self.mie_scale_height_km,
            ],
            rayleigh_scattering_g: [rx, ry, rz, self.mie_g],
            mie_scattering_ozone_center: [m, m, m, self.ozone_center_km],
            mie_extinction_ozone_width: [e, e, e, self.ozone_half_width_km],
            ozone_absorption: [ox, oy, oz, 0.0],
            ground_albedo: [a, a, a, 0.0],
        }
    }
}

/// Tables et paramètres partagés entre l'emplacement des tables et celui du rendu.
pub struct AtmosphereResources {
    pub def: AtmosphereDef,
    transmittance: wgpu::TextureView,
    multi: wgpu::TextureView,
    ground: wgpu::TextureView,
    _textures: [wgpu::Texture; 3],
    sampler: wgpu::Sampler,
    params: wgpu::Buffer,
    ready: AtomicBool,
}

fn lut_texture(
    device: &wgpu::Device,
    label: &str,
    size: [u32; 2],
) -> (wgpu::Texture, wgpu::TextureView) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba16Float,
        usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (texture, view)
}

/// Texels de la table d'éclairement du sol (cosinus zénithal du Soleil de -1 à 1).
pub const GROUND_LUT_SIZE: u32 = 128;

impl AtmosphereResources {
    /// Table d'éclairement du sol (voir `lut.part.wgsl`, `ground_illumination`) : lue par la passe `planets` pour les corps
    /// à atmosphère. Calculée par `AtmosphereLutPass::new`.
    pub fn ground_illumination_view(&self) -> &wgpu::TextureView {
        &self.ground
    }

    pub fn new(gpu: &GpuContext, def: AtmosphereDef) -> Self {
        let device = &gpu.device;
        let (t_tex, transmittance) = lut_texture(device, "atmosphere-transmittance", [256, 64]);
        let (m_tex, multi) = lut_texture(device, "atmosphere-multi-scattering", [32, 32]);
        let (g_tex, ground) = lut_texture(
            device,
            "atmosphere-ground-illumination",
            [GROUND_LUT_SIZE, 1],
        );
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("atmosphere-params"),
            size: std::mem::size_of::<AtmosphereUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        gpu.queue
            .write_buffer(&params, 0, bytemuck::bytes_of(&def.uniform()));
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("atmosphere-luts"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self {
            def,
            transmittance,
            multi,
            ground,
            _textures: [t_tex, m_tex, g_tex],
            sampler,
            params,
            ready: AtomicBool::new(false),
        }
    }
}

fn shader(parts: &[&str]) -> String {
    parts.join("\n")
}

/// Source complète des tables (pour la validation des shaders).
pub fn lut_shader_source() -> String {
    shader(&[COMMON, LUT])
}

/// Source complète du rendu.
pub fn render_shader_source() -> String {
    shader(&[crate::shadows::SHADER_PART, COMMON, RENDER])
}

fn uniform_entry(binding: u32, stages: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: stages,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

fn texture_entry(binding: u32, depth: bool) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT | wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Texture {
            sample_type: if depth {
                wgpu::TextureSampleType::Depth
            } else {
                wgpu::TextureSampleType::Float { filterable: !depth }
            },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

/// Emplacement `atmosphere_lut` : calcule les deux tables une fois.
pub struct AtmosphereLutPass {
    resources: Arc<AtmosphereResources>,
    transmittance_pipeline: wgpu::ComputePipeline,
    multi_pipeline: wgpu::ComputePipeline,
    transmittance_group: wgpu::BindGroup,
    multi_group: wgpu::BindGroup,
    ground_pipeline: wgpu::ComputePipeline,
    ground_group: wgpu::BindGroup,
}

impl AtmosphereLutPass {
    pub fn new(gpu: &GpuContext, resources: Arc<AtmosphereResources>) -> PassResult<Self> {
        with_validation_scope(&gpu.device, || Self::build(gpu, resources))
    }

    fn build(gpu: &GpuContext, resources: Arc<AtmosphereResources>) -> Self {
        let device = &gpu.device;
        let compute = wgpu::ShaderStages::COMPUTE;
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("atmosphere-lut"),
            source: wgpu::ShaderSource::Wgsl(lut_shader_source().into()),
        });
        let storage = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: compute,
            ty: wgpu::BindingType::StorageTexture {
                access: wgpu::StorageTextureAccess::WriteOnly,
                format: wgpu::TextureFormat::Rgba16Float,
                view_dimension: wgpu::TextureViewDimension::D2,
            },
            count: None,
        };
        let layout_t = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("atmosphere-transmittance"),
            entries: &[uniform_entry(0, compute), storage(1)],
        });
        let layout_m = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("atmosphere-multi"),
            entries: &[
                uniform_entry(0, compute),
                storage(2),
                texture_entry(3, false),
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: compute,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let layout_g = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("atmosphere-ground"),
            entries: &[
                uniform_entry(0, compute),
                storage(5),
                texture_entry(3, false),
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: compute,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                texture_entry(6, false),
            ],
        });
        let pipeline = |label: &str, layout: &wgpu::BindGroupLayout, entry: &str| {
            let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &[Some(layout)],
                immediate_size: 0,
            });
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(label),
                layout: Some(&pl),
                module: &module,
                entry_point: Some(entry),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                cache: None,
            })
        };
        let transmittance_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("atmosphere-transmittance"),
            layout: &layout_t,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: resources.params.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&resources.transmittance),
                },
            ],
        });
        let multi_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("atmosphere-multi"),
            layout: &layout_m,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: resources.params.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&resources.multi),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&resources.transmittance),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::Sampler(&resources.sampler),
                },
            ],
        });
        let ground_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("atmosphere-ground"),
            layout: &layout_g,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: resources.params.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::TextureView(&resources.ground),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&resources.transmittance),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::Sampler(&resources.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: wgpu::BindingResource::TextureView(&resources.multi),
                },
            ],
        });
        let this = Self {
            ground_pipeline: pipeline("atmosphere-ground", &layout_g, "ground_illumination"),
            ground_group,
            transmittance_pipeline: pipeline(
                "atmosphere-transmittance",
                &layout_t,
                "transmittance",
            ),
            multi_pipeline: pipeline("atmosphere-multi", &layout_m, "multi_scattering"),
            resources,
            transmittance_group,
            multi_group,
        };
        this.compute_tables(gpu);
        this
    }

    /// Calcule les deux tables dans une soumission à part (une seule fois ; l'ordre de la file garantit qu'elles sont
    /// prêtes avant toute frame).
    fn compute_tables(&self, gpu: &GpuContext) {
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("atmosphere-tables"),
            });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("atmosphere-transmittance"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.transmittance_pipeline);
            pass.set_bind_group(0, &self.transmittance_group, &[]);
            pass.dispatch_workgroups(32, 8, 1);
        }
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("atmosphere-multi"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.multi_pipeline);
            pass.set_bind_group(0, &self.multi_group, &[]);
            pass.dispatch_workgroups(32, 32, 1);
        }
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("atmosphere-ground"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.ground_pipeline);
            pass.set_bind_group(0, &self.ground_group, &[]);
            pass.dispatch_workgroups(GROUND_LUT_SIZE, 1, 1);
        }
        gpu.queue.submit([encoder.finish()]);
        self.resources.ready.store(true, Ordering::Relaxed);
    }
}

impl RenderPass for AtmosphereLutPass {
    fn name(&self) -> &'static str {
        "atmosphere_lut"
    }

    fn will_record(&self) -> bool {
        false
    }

    fn record(
        &mut self,
        _gpu: &GpuContext,
        _frame: &FrameInputs<'_>,
        _targets: &FrameTargets<'_>,
        _encoder: &mut wgpu::CommandEncoder,
    ) {
        // Rien à enregistrer : les tables sont calculées à la création (`compute_tables`).
    }
}

/// Données par atmosphère dessinée (miroir de `Draw` dans `atmosphere.wgsl`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
struct DrawUniform {
    /// xyz : centre (m, repère vue) ; w : échelle d'affichage.
    center_scale: [f32; 4],
    /// xyz : direction du Soleil ; w : éclairement x pré-exposition.
    sun_dir_e: [f32; 4],
    /// Ellipsoïde dessiné (lot 3x) : xyz = pôle du corps (repère vue) ; w = `a / c - 1` (0 : sphère).
    ellipsoid: [f32; 4],
    /// x : rapport de la sphère de la coquille au demi-axe équatorial dessiné (1 : sphère).
    dilation: [f32; 4],
    /// Couleur de la source dominante (luminance 1).
    light_rgb: [f32; 4],
    /// Ombres (lot 2a) : Soleil et occultants relatifs au centre de la planète (m, repère vue), `ShadowSet`.
    shadow: ShadowSet,
}

struct Draw {
    scissor: crate::planet::PixelRect,
    uniform: wgpu::Buffer,
    bind_group: Option<wgpu::BindGroup>,
}

/// Emplacement `atmosphere`.
pub struct AtmospherePass {
    resources: Arc<AtmosphereResources>,
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    view_buffer: wgpu::Buffer,
    /// Un emplacement par atmosphère possible ; `active` en compte les utilisés cette frame.
    draws: Vec<Draw>,
    active: usize,
    /// Atmosphères visibles cette frame mais SANS emplacement (au-delà de `MAX_DRAWS`) : leur sol reste éclairé par la table
    /// mais sans diffusion ni halo. Compté et journalisé, jamais silencieux.
    dropped: usize,
    dropped_logged: bool,
    scratch: Option<(wgpu::Texture, wgpu::TextureView)>,
    size_px: [u32; 2],
    bindings_dirty: bool,
    /// Réglages partagés du graphe (interrupteur des ombres). `None` : ombres actives.
    settings: Option<std::sync::Arc<PostSettings>>,
    /// Candidats d'ombre de la frame, un plan par source dominante, construit au premier corps à atmosphère visible.
    shadow_plans: ShadowPlans,
}

impl AtmospherePass {
    /// Partage les réglages du graphe (interrupteur des ombres, `PostSettings::set_shadows_enabled`).
    pub fn set_settings(&mut self, settings: std::sync::Arc<PostSettings>) {
        self.settings = Some(settings);
    }

    pub fn new(
        gpu: &GpuContext,
        formats: &TargetFormats,
        resources: Arc<AtmosphereResources>,
    ) -> PassResult<Self> {
        with_validation_scope(&gpu.device, || Self::build(gpu, formats, resources))
    }

    fn build(
        gpu: &GpuContext,
        formats: &TargetFormats,
        resources: Arc<AtmosphereResources>,
    ) -> Self {
        let device = &gpu.device;
        let fragment = wgpu::ShaderStages::FRAGMENT;
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("atmosphere"),
            entries: &[
                uniform_entry(0, fragment | wgpu::ShaderStages::VERTEX),
                uniform_entry(1, fragment),
                uniform_entry(2, fragment),
                texture_entry(3, false).with_non_filterable(),
                texture_entry(4, true),
                texture_entry(5, false),
                texture_entry(6, false),
                wgpu::BindGroupLayoutEntry {
                    binding: 7,
                    visibility: fragment,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("atmosphere"),
            source: wgpu::ShaderSource::Wgsl(render_shader_source().into()),
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("atmosphere"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("atmosphere"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: formats.hdr,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let view_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("atmosphere-view"),
            size: std::mem::size_of::<ViewUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            resources,
            pipeline,
            layout,
            view_buffer,
            draws: Vec::new(),
            active: 0,
            dropped: 0,
            dropped_logged: false,
            scratch: None,
            size_px: [1, 1],
            bindings_dirty: true,
            settings: None,
            shadow_plans: ShadowPlans::default(),
        }
    }

    /// Atmosphères visibles cette frame mais non dessinées faute d'emplacement (`MAX_DRAWS`) : doit rester 0.
    pub fn dropped_count(&self) -> usize {
        self.dropped
    }

    /// Atmosphères dessinées cette frame.
    pub fn visible_count(&self) -> usize {
        self.active
    }

    fn make_scratch(
        &self,
        gpu: &GpuContext,
        hdr_format: wgpu::TextureFormat,
    ) -> (wgpu::Texture, wgpu::TextureView) {
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("atmosphere-scene-copy"),
            size: wgpu::Extent3d {
                width: self.size_px[0],
                height: self.size_px[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: hdr_format,
            usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        (texture, view)
    }
}

/// Petit utilitaire : l'entrée de texture de la copie de scène est lue par `textureLoad` (non filtrable).
trait NonFilterable {
    fn with_non_filterable(self) -> Self;
}

impl NonFilterable for wgpu::BindGroupLayoutEntry {
    fn with_non_filterable(mut self) -> Self {
        if let wgpu::BindingType::Texture { sample_type, .. } = &mut self.ty {
            *sample_type = wgpu::TextureSampleType::Float { filterable: false };
        }
        self
    }
}

impl RenderPass for AtmospherePass {
    fn name(&self) -> &'static str {
        "atmosphere"
    }

    fn will_record(&self) -> bool {
        self.active > 0
    }

    fn resize(&mut self, gpu: &GpuContext, size: [u32; 2], formats: &TargetFormats) {
        self.size_px = size;
        self.scratch = Some(self.make_scratch(gpu, formats.hdr));
        self.bindings_dirty = true;
    }

    fn prepare(&mut self, gpu: &GpuContext, frame: &FrameInputs<'_>) {
        let _ours = zone(Zone::Ours);
        self.active = 0;
        self.dropped = 0;
        let f = frame.frame;
        let to_view = f.camera.orientation.conjugate();
        let tan_y = (f.camera.fov_y_rad * 0.5).tan();
        let tan_half = [
            tan_y * f64::from(self.size_px[0]) / f64::from(self.size_px[1].max(1)),
            tan_y,
        ];
        let shadows_on = self.settings.as_ref().is_none_or(|s| s.shadows_enabled());
        let sources = ShadowSources { frame: f };
        self.shadow_plans.begin_frame();
        let (spacing, multi_weighted) = self
            .settings
            .as_ref()
            .map_or((crate::tonemap::DEFAULT_SHADOW_SPACING, false), |s| {
                (s.shadow_spacing(), s.shadow_multi_weighted())
            });
        for (index, body) in f.bodies.iter().enumerate() {
            let Some(def) = def_for(&body.material.0) else {
                continue;
            };
            let center = to_view * UniversePos::delta_m(f.camera.position, body.position);
            let displayed = displayed_radius_m(body.radius_m, f.radius_scale, center.length());
            let Some(scale) = shell_scale(def, body.radius_m, displayed) else {
                continue;
            };
            let top_m = f64::from(def.top_radius_km) * 1000.0 * scale;
            // Corps aplati (lot 2c) : la coquille suit l'ellipsoïde dessiné par la dilatation affine qui le ramène à la sphère de
            // la coquille (`dilate`, atmosphere.part.wgsl). Sa dilatation équatoriale `e` est le rapport du sol de la coquille au
            // demi-axe équatorial dessiné ; la coquille aplatie est contenue dans la sphère de rayon `top_m / e` (le rapport
            // polaire est plus grand), qui sert d'empreinte et de récepteur d'ombre. Sphère : identité exacte.
            let (pole, stretch, dilation) = match body.shape {
                Some(shape) => {
                    let a_m = shape.drawn_equatorial_m(
                        body.radius_m,
                        displayed,
                        f.radius_scale,
                        center.length(),
                    );
                    let pole = (to_view * body.orientation).normalize() * DVec3::Y;
                    let ground_m = f64::from(def.ground_radius_km) * 1000.0 * scale;
                    (pole, 1.0 / shape.polar_ratio - 1.0, ground_m / a_m)
                }
                None => (DVec3::Y, 0.0, 1.0),
            };
            let bound_m = top_m / dilation;
            if !(bound_m.is_finite() && stretch.is_finite()) {
                continue;
            }
            let Some(scissor) = sphere_footprint(center, bound_m, tan_half, self.size_px) else {
                continue;
            };
            if self.active == MAX_DRAWS {
                self.dropped += 1;
                continue;
            }
            // Le ciel n'est diffusé que pour la source dominante (ADR-0031 point 5) ; sans source il reste noir.
            let Some(source) = dominant(f.lights, body.position).map(|i| &f.lights[i]) else {
                continue;
            };
            let to_sun = UniversePos::delta_m(body.position, source.position);
            let sun_distance = to_sun.length().max(1.0);
            let sun = (to_view * (to_sun / sun_distance)).as_vec3();
            // Ombre des autres corps (la Lune) dans la colonne d'air : la diffusion simple est pondérée par la fraction du flux
            // solaire reçue au point de diffusion. L'ombre de la planète elle-même est celle de `hits_ground`.
            // Le récepteur est la coquille entière (sommet de l'atmosphère), pas le sol : la pénombre qui n'effleure que la
            // colonne d'air compte.
            let mut shadow = if shadows_on {
                self.shadow_plans
                    .plan_for(&sources, source)
                    .set_for(&sources, index, to_view, Some(bound_m))
                    .0
            } else {
                ShadowSet::EMPTY
            };
            shadow.info[1] = u32::from(multi_weighted);
            shadow.info[3] = crate::shadows::march_spacing_m(&shadow, spacing).to_bits();
            let uniform = DrawUniform {
                center_scale: [
                    center.x as f32,
                    center.y as f32,
                    center.z as f32,
                    scale as f32,
                ],
                sun_dir_e: [
                    sun.x,
                    sun.y,
                    sun.z,
                    (source.illuminance_lux(sun_distance) * photometry::HDR_PRE_EXPOSURE) as f32,
                ],
                ellipsoid: [pole.x as f32, pole.y as f32, pole.z as f32, stretch as f32],
                dilation: [dilation as f32, 0.0, 0.0, 0.0],
                light_rgb: [source.rgb[0], source.rgb[1], source.rgb[2], 0.0],
                shadow,
            };
            if self.draws.len() <= self.active {
                let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("atmosphere-draw"),
                    size: std::mem::size_of::<DrawUniform>() as u64,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                self.draws.push(Draw {
                    scissor,
                    uniform: buffer,
                    bind_group: None,
                });
                self.bindings_dirty = true;
            }
            let draw = &mut self.draws[self.active];
            draw.scissor = scissor;
            gpu.queue
                .write_buffer(&draw.uniform, 0, bytemuck::bytes_of(&uniform));
            self.active += 1;
        }
        if self.dropped > 0 && !self.dropped_logged {
            log::error!(
                "{} atmosphère(s) visible(s) sans emplacement (MAX_DRAWS = {MAX_DRAWS}) : non dessinée(s)",
                self.dropped
            );
        }
        self.dropped_logged = self.dropped > 0;
        if self.active > 0 {
            let view = ViewUniform::new(&frame.camera, self.size_px);
            gpu.queue
                .write_buffer(&self.view_buffer, 0, bytemuck::bytes_of(&view));
        }
    }

    fn record(
        &mut self,
        gpu: &GpuContext,
        _frame: &FrameInputs<'_>,
        targets: &FrameTargets<'_>,
        encoder: &mut wgpu::CommandEncoder,
    ) {
        let Some((scratch_texture, scratch_view)) = &self.scratch else {
            return;
        };
        if self.active == 0 {
            return;
        }
        let _wgpu = zone(Zone::Wgpu);
        if self.bindings_dirty {
            for draw in &mut self.draws {
                draw.bind_group = Some(gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("atmosphere"),
                    layout: &self.layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: self.view_buffer.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: self.resources.params.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: draw.uniform.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 3,
                            resource: wgpu::BindingResource::TextureView(scratch_view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 4,
                            resource: wgpu::BindingResource::TextureView(targets.depth_view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 5,
                            resource: wgpu::BindingResource::TextureView(
                                &self.resources.transmittance,
                            ),
                        },
                        wgpu::BindGroupEntry {
                            binding: 6,
                            resource: wgpu::BindingResource::TextureView(&self.resources.multi),
                        },
                        wgpu::BindGroupEntry {
                            binding: 7,
                            resource: wgpu::BindingResource::Sampler(&self.resources.sampler),
                        },
                    ],
                }));
            }
            self.bindings_dirty = false;
        }
        for draw in self.draws.iter().take(self.active) {
            let Some(bind_group) = &draw.bind_group else {
                continue;
            };
            let r = draw.scissor;
            // Copie de la zone concernée de la scène : le shader lit l'arrière-plan et écrit le résultat dans la cible.
            encoder.copy_texture_to_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: targets.hdr_texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d {
                        x: r.x,
                        y: r.y,
                        z: 0,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::TexelCopyTextureInfo {
                    texture: scratch_texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d {
                        x: r.x,
                        y: r.y,
                        z: 0,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::Extent3d {
                    width: r.width,
                    height: r.height,
                    depth_or_array_layers: 1,
                },
            );
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("atmosphere"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: targets.hdr_view,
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
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, bind_group, &[]);
            pass.set_scissor_rect(r.x, r.y, r.width, r.height);
            pass.draw(0..3, 0..1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_uniform_mirrors_the_wgsl_struct() {
        assert_eq!(std::mem::size_of::<AtmosphereUniform>(), 96);
        assert_eq!(std::mem::size_of::<DrawUniform>(), 32 + 32 + 16 + 240);
    }

    #[test]
    fn the_earth_is_the_only_atmosphere_and_has_a_100_km_shell() {
        assert!(def_for("earth").is_some());
        assert!(def_for("mars").is_none());
        assert!((EARTH.top_radius_km - EARTH.ground_radius_km - 100.0).abs() < 1e-6);
        // Mie : extinction = diffusion + absorption (0,000 444 km⁻¹, relevé de Hillaire).
        const { assert!(EARTH.mie_extinction_per_km > EARTH.mie_scattering_per_km) };
    }

    /// Une Terre dessinée à 0,9 ou 1,1 fois son rayon nominal (masse modifiée, échelle agrandie) : le sol de la coquille
    /// doit coïncider avec la sphère dessinée. Sinon, sous le rayon nominal, `h = r - ground_radius` devient négatif sur
    /// toute la surface et le voile de Rayleigh couvre le disque.
    #[test]
    fn the_shell_ground_follows_the_drawn_radius_below_and_above_nominal() {
        let nominal_m = f64::from(EARTH.ground_radius_km) * 1000.0;
        for factor in [0.9, 1.0, 1.1] {
            for enlarge in [1.0, 20.0] {
                let body_m = nominal_m * factor;
                let displayed_m = body_m * enlarge;
                let scale = shell_scale(&EARTH, body_m, displayed_m).expect("échelle finie");
                assert!(scale.is_finite() && scale > 0.0);
                let ground_m = nominal_m * scale;
                assert!(
                    (ground_m - displayed_m).abs() <= displayed_m * 1e-12,
                    "x{factor} agrandi x{enlarge} : sol de la coquille {ground_m} m, sphère {displayed_m} m"
                );
            }
        }
        // Rayon nominal exact, échelle réelle : identité au bit près (passe de référence de la Terre inchangée).
        assert_eq!(shell_scale(&EARTH, nominal_m, nominal_m), Some(1.0));
        // Rayon du jeu de données (6 371 008,4 m) : même rapport que l'ancien calcul, à l'échelle d'affichage près.
        for enlarge in [1.0, 20.0] {
            let data_m = 6_371_008.4;
            assert_eq!(shell_scale(&EARTH, data_m, data_m * enlarge), Some(enlarge));
        }
    }

    #[test]
    fn a_degenerate_radius_never_gives_a_non_finite_or_null_scale() {
        for displayed_m in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert_eq!(shell_scale(&EARTH, 6.371e6, displayed_m), None);
        }
    }

    #[test]
    fn the_atmosphere_shaders_are_valid_wgsl() {
        for (name, source) in [
            ("lut", lut_shader_source()),
            ("render", render_shader_source()),
        ] {
            let module = naga::front::wgsl::parse_str(&source)
                .unwrap_or_else(|e| panic!("{name} : {}", e.emit_to_string(&source)));
            naga::valid::Validator::new(
                naga::valid::ValidationFlags::all(),
                naga::valid::Capabilities::all(),
            )
            .validate(&module)
            .unwrap_or_else(|e| panic!("{name} : {e:?}"));
        }
    }
}
