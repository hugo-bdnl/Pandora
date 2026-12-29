//! Passe planètes : rendu découpé par corps (E1), textures KTX2 / BC (D34) (lot T-E1, R1). Dossier du lot ; shaders
//! dans `shaders/planet/`.
//!
//! Découpage par corps (E1, spec 003 § 5.1). Le prototype dessinait chaque corps dans un cube englobant de côté
//! `2,04 × rayon` (faces avant ET arrière, test de profondeur désactivé par `frag_depth`) : le coût ne dépendait pas de
//! la taille réelle du corps à l'écran. Ici :
//! 1. l'empreinte écran de chaque corps (`footprint`) est calculée en f64 sur le CPU : rectangle de pixels qui
//!    contient exactement les pixels dont le centre est dans la silhouette ;
//! 2. un corps sans pixel couvert (hors champ, derrière la caméra, plus petit qu'un pixel) n'enregistre RIEN ;
//! 3. un corps visible est dessiné par UN quadrilatère aligné sur son rectangle, sous un ciseau égal à ce rectangle
//!    (un appel de dessin et un `set_scissor_rect` par corps) : au plus un fragment par pixel couvert, aucun
//!    surdessin des faces arrière ;
//! 4. si aucun corps n'est visible, la passe de rendu n'est pas ouverte : coût GPU nul hors champ.
//!
//! Les cubes et quadrilatères de test (`test:cube`, `test:quad`) gardent le rendu de `geometry.rs`, après le même
//! test d'empreinte (sphère englobante). Rien ici ne modifie l'état de simulation : la passe ne lit que
//! `RenderFrame`.
//!
//! Lot R1 : chaque sphère est texturée (albédo équirectangulaire du repère IAU du corps, `library`, `texture`), puis la
//! même passe de rendu dessine, dans cet ordre, les anneaux (`rings`). Les masses-tests en points (`points`) et les
//! marqueurs EF-11 (`markers`) sont dessinés par `markers::overlay::OverlayPass`, emplacement `overlay` du graphe : leur
//! coût n'entre pas dans celui de `planets` (CA-10). Voir
//! planètes dans les mesures CA-10 (voir le rapport du lot).

pub mod body_textures;
mod emitter;
mod footprint;
#[cfg(test)]
mod gpu_tests;
#[cfg(test)]
mod guard_tests;
pub mod library;
#[cfg(test)]
mod r1_gpu_tests;
pub mod ring_shadow;
pub mod surface;
pub mod texture;
pub mod view;

pub use footprint::{PixelRect, sphere_footprint};

use bytemuck::{Pod, Zeroable};
use glam::{DVec3, Vec3};
use pandora_coords::UniversePos;

use self::library::MaterialLibrary;
use self::view::{ViewBinding, ViewUniform};
use crate::light::{BodyLights, LightSource, ReceivedLights};
use crate::photometry;
use crate::rings::RingsRenderer;
use crate::shadows::{ShadowPlans, ShadowSet, ShadowSources, ShadowStats, participant_count};
use crate::tonemap::PostSettings;

use crate::depth::DEPTH_COMPARE;
use crate::device::{DEPTH_FORMAT, GpuContext};
use crate::frame::BodyDraw;
use crate::geometry::{GeometryRenderer, MeshKind, parse_material};
use crate::pass::{
    FrameInputs, FrameTargets, PassResult, RenderPass, TargetFormats, with_validation_scope,
};
use crate::profiling::{Zone, zone};

const SPHERE_SHADER: &str = include_str!("../../shaders/planet/sphere.wgsl");
/// Point d'entrée `fs_generated` des surfaces générées, assemblé après `sphere.wgsl`.
const GENERATED_SHADER: &str = include_str!("../../shaders/planet/generated.part.wgsl");

/// Source complète du shader des sphères : la fonction d'ombre (lot 2a), l'ombre des anneaux (lot 2b) puis le shader proprement dit.
fn shader_source() -> String {
    [
        crate::shadows::SHADER_PART,
        crate::shadows::RING_SHADER_PART,
        SPHERE_SHADER,
        GENERATED_SHADER,
    ]
    .join("\n")
}
/// Éclairage par défaut des corps confondus avec le Soleil (même valeur que `geometry.rs`).
const DEFAULT_LIGHT: Vec3 = Vec3::new(0.37, 0.74, 0.56);
/// Rayon de la sphère englobante d'un cube de demi-arête `r` (demi-diagonale `r √3`).
const CUBE_BOUND_FACTOR: f64 = 1.732_050_807_568_877_2;
/// Au-delà de ce nombre de corps dans une frame, les cubes et quadrilatères sont tous dessinés sans test
/// d'empreinte : le test coûte du CPU (~60 ns par corps) et la scène `drawcalls` (10⁴ cubes visibles, CA-14 / CA-28)
/// mesure justement le coût de soumission brut. Les sphères sont toujours testées.
const MESH_CULL_MAX_BODIES: usize = 256;
/// Capacité initiale du tampon d'instances.
const INITIAL_CAPACITY: usize = 32;
/// Lignes (`vec4`) du profil de la Lune cuivrée dans le tampon uniforme (miroir de `umbra_profile` du shader).
const UMBRA_PROFILE_ROWS: usize = 96;
const UMBRA_PROFILE_BYTES: u64 = (UMBRA_PROFILE_ROWS * 16) as u64;

/// Données par corps lues comme attributs d'instance (112 octets).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SphereInstance {
    /// Centre (repère vue, m) et rayon (m).
    center_radius: [f32; 4],
    /// Couleur, puis 1 = ombrage lambertien / 0 = couleur unie.
    color_shade: [f32; 4],
    /// Direction de la lumière (repère vue).
    light: [f32; 4],
    /// Rectangle NDC : coin min, coin max.
    rect: [f32; 4],
    /// Quaternion (x, y, z, w) : repère « sphère » du corps -> repère vue.
    orientation: [f32; 4],
    /// Photométrie (R2) : x = éclairement x pré-exposition / pi (surface lambertienne), y = luminance du centre du disque
    /// x pré-exposition (Soleil), z = luminance maximale des lumières nocturnes x pré-exposition, w = tuiles de la
    /// texture nocturne (0 : aucune).
    photo: [f32; 4],
    /// Forme (lot 2b) : x = rapport polaire / équatorial `c / a` (1 : sphère ; `shape::BodyShape`), le pôle étant +Y du repère
    /// « sphère » ; yzw réservés. `center_radius.w` est alors le rayon ÉQUATORIAL affiché.
    shape: [f32; 4],
}

const INSTANCE_ATTRIBUTES: [wgpu::VertexAttribute; 7] = wgpu::vertex_attr_array![
    0 => Float32x4,
    1 => Float32x4,
    2 => Float32x4,
    3 => Float32x4,
    4 => Float32x4,
    5 => Float32x4,
    6 => Float32x4,
];

/// Clé de texture du Soleil. Elle ne le rend PAS émissif : seul `BodyDraw::emission` le fait (ADR-0031 point 1).
pub const SUN_MATERIAL_KEY: &str = "sun";

/// Un corps dessiné : son rectangle de ciseau et sa texture (l'instance a le même indice).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SphereDraw {
    scissor: PixelRect,
    /// Indice de la texture d'albédo dans `MaterialLibrary` ; `None` : texture blanche.
    texture: Option<usize>,
    /// Surface générée en service : clé du corps.
    surface: Option<u64>,
}

/// `true` si la clé a la forme d'un cube ou d'un quadrilatère de test : préfixe EXACT `test:cube:` ou `test:quad:`
/// (comparaison d'octets, quelques ns : elle tourne sur 10⁴ corps dans `drawcalls`). Le détail est ensuite confirmé par
/// `parse_material` quand la frame est petite ; une clé mal formée est alors rendue comme une sphère.
fn has_mesh_prefix(key: &str) -> bool {
    key.starts_with("test:cube:") || key.starts_with("test:quad:")
}

/// Passe `planets`.
pub struct PlanetsPass {
    pipeline: wgpu::RenderPipeline,
    /// Sphères à surface générée (`fs_generated`), et leurs textures.
    generated_pipeline: wgpu::RenderPipeline,
    surfaces: surface::SurfaceStore,
    view: ViewBinding,
    library: MaterialLibrary,
    rings: RingsRenderer,
    instance_buffer: wgpu::Buffer,
    capacity: usize,
    size_px: [u32; 2],
    meshes: GeometryRenderer,
    /// Corps à dessiner cette frame (remplis par `prepare`, lus par `record`).
    draws: Vec<SphereDraw>,
    instances: Vec<SphereInstance>,
    /// Indices des cubes / quadrilatères retenus, et leur copie quand tous les corps ne sont pas retenus.
    kept_meshes: Vec<usize>,
    mesh_scratch: Vec<BodyDraw>,
    mesh_count: usize,
    /// Passes de rendu ouvertes depuis la creation (preuve que rien n'est ouvert quand rien n'est visible).
    passes_opened: u64,
    /// `Some(k)` : valeur stockée de l'éclairement lambertien `E x P / pi` imposée à tous les corps (tests de R1 :
    /// `k = 1` redonne albédo x cosinus). `None` : photométrie physique.
    lambert_override: Option<f32>,
    /// Table d'éclairement du sol des corps à atmosphère (groupe 2 du pipeline des sphères). `installed` : vraie table
    /// (`set_ground_illumination`) ; sinon une table factice, jamais lue (le drapeau des instances reste à 0).
    ground_layout: wgpu::BindGroupLayout,
    ground_sampler: wgpu::Sampler,
    ground_group: wgpu::BindGroup,
    ground_installed: bool,
    /// Corps à atmosphère dessinés SANS table d'éclairement du sol installée : leur sol n'est alors atténué par rien
    /// (la passe atmosphère n'atténue plus le sol). Compté et journalisé (garde-fou : jamais de dégradation silencieuse).
    unattenuated_atmosphere_bodies: std::sync::atomic::AtomicU64,
    /// Ombres (lot 2a) : un ensemble d'occultants par sphère dessinée (même indice que `instances`), lu par le fragment
    /// par `instance_index`, et le profil de la Lune cuivrée.
    shadow_layout: wgpu::BindGroupLayout,
    shadow_buffer: wgpu::Buffer,
    shadow_profile: wgpu::Buffer,
    shadow_capacity: usize,
    shadow_sets: Vec<ShadowSet>,
    shadow_stats: ShadowStats,
    shadow_logged: bool,
    /// Candidats d'ombre de la frame, un plan par source dominante (`shadows::ShadowPlans`).
    shadow_plans: ShadowPlans,
    /// Lumière reçue par chaque sphère (même indice que `instances`) et tampon de tri des sources.
    light_sets: Vec<BodyLights>,
    received: ReceivedLights,
    light_buffer: wgpu::Buffer,
    /// Ombre des anneaux sur la planète (lot 2b) : une instance par sphère, bande radiale des anneaux.
    ring_shadows: ring_shadow::RingShadows,
    /// Réglages partagés du graphe (interrupteur des ombres : mesure du coût, comparaisons). `None` : ombres actives.
    settings: Option<std::sync::Arc<PostSettings>>,
}

/// Sort de l'atténuation atmosphérique du sol d'un corps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GroundAttenuation {
    /// Pas d'atmosphère : rien à atténuer.
    NotApplicable,
    /// Table installée : le sol est atténué par la table.
    Table,
    /// Atmosphère mais aucune table : sol NON atténué (erreur de montage du graphe).
    MissingTable,
}

pub(crate) fn ground_attenuation(table_installed: bool, has_atmosphere: bool) -> GroundAttenuation {
    match (has_atmosphere, table_installed) {
        (false, _) => GroundAttenuation::NotApplicable,
        (true, true) => GroundAttenuation::Table,
        (true, false) => GroundAttenuation::MissingTable,
    }
}

impl PlanetsPass {
    /// Nombre de dessins de corps à atmosphère faits sans table d'éclairement du sol (doit rester 0 en production).
    pub fn unattenuated_atmosphere_bodies(&self) -> u64 {
        self.unattenuated_atmosphere_bodies
            .load(std::sync::atomic::Ordering::Relaxed)
    }

    pub fn new(gpu: &GpuContext, formats: &TargetFormats) -> PassResult<Self> {
        let meshes = GeometryRenderer::new(gpu, formats.hdr)?;
        let library = MaterialLibrary::new(gpu);
        let rings = RingsRenderer::new(gpu, formats, &library.layout)?;
        with_validation_scope(&gpu.device, || {
            Self::build(gpu, formats, meshes, library, rings)
        })
    }

    fn build(
        gpu: &GpuContext,
        formats: &TargetFormats,
        meshes: GeometryRenderer,
        library: MaterialLibrary,
        rings: RingsRenderer,
    ) -> Self {
        let device = &gpu.device;
        let view = ViewBinding::new(device, "planets-view");
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("planets-sphere"),
            source: wgpu::ShaderSource::Wgsl(shader_source().into()),
        });
        let ground_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("planets-ground"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let ground_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("planets-ground"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let dummy = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("planets-ground-dummy"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let ground_group = Self::make_ground_group(
            device,
            &ground_layout,
            &ground_sampler,
            &dummy.create_view(&wgpu::TextureViewDescriptor::default()),
        );
        let shadow_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("planets-shadows"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(
                            std::mem::size_of::<ShadowSet>() as u64
                        ),
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(UMBRA_PROFILE_BYTES),
                    },
                    count: None,
                },
                ring_shadow::RingShadows::layout_entries()[0],
                ring_shadow::RingShadows::layout_entries()[1],
                ring_shadow::RingShadows::layout_entries()[2],
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(
                            std::mem::size_of::<BodyLights>() as u64
                        ),
                    },
                    count: None,
                },
            ],
        });
        let shadow_buffer = Self::make_shadow_buffer(device, INITIAL_CAPACITY);
        let shadow_profile = Self::make_profile_buffer(gpu);
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("planets"),
            bind_group_layouts: &[
                Some(&view.layout),
                Some(&library.layout),
                Some(&ground_layout),
                Some(&shadow_layout),
            ],
            immediate_size: 0,
        });
        let sphere_pipeline = |label, layout: &wgpu::PipelineLayout, entry| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_main"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<SphereInstance>() as u64,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &INSTANCE_ATTRIBUTES,
                    })],
                },
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleStrip,
                    cull_mode: None,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(DEPTH_COMPARE),
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(entry),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: formats.hdr,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let pipeline = sphere_pipeline("planets-sphere", &pipeline_layout, "fs_main");
        let surfaces = surface::SurfaceStore::new(device);
        let generated_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("planets-generated"),
            bind_group_layouts: &[
                Some(&view.layout),
                Some(&surfaces.layout),
                Some(&ground_layout),
                Some(&shadow_layout),
            ],
            immediate_size: 0,
        });
        let generated_pipeline =
            sphere_pipeline("planets-generated", &generated_layout, "fs_generated");
        Self {
            pipeline,
            generated_pipeline,
            surfaces,
            view,
            library,
            rings,
            instance_buffer: Self::make_instance_buffer(device, INITIAL_CAPACITY),
            capacity: INITIAL_CAPACITY,
            size_px: [1, 1],
            meshes,
            draws: Vec::new(),
            instances: Vec::new(),
            kept_meshes: Vec::new(),
            mesh_scratch: Vec::new(),
            mesh_count: 0,
            passes_opened: 0,
            lambert_override: None,
            ground_layout,
            ground_sampler,
            ground_group,
            ground_installed: false,
            unattenuated_atmosphere_bodies: std::sync::atomic::AtomicU64::new(0),
            shadow_layout,
            shadow_buffer,
            shadow_profile,
            ring_shadows: ring_shadow::RingShadows::new(gpu, INITIAL_CAPACITY),
            shadow_capacity: INITIAL_CAPACITY,
            shadow_sets: Vec::new(),
            shadow_stats: ShadowStats::default(),
            shadow_logged: false,
            shadow_plans: ShadowPlans::default(),
            light_sets: Vec::new(),
            received: ReceivedLights::default(),
            light_buffer: Self::make_light_buffer(device, INITIAL_CAPACITY),
            settings: None,
        }
    }

    fn make_shadow_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("planets-shadow-sets"),
            size: (capacity * std::mem::size_of::<ShadowSet>()) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    fn make_light_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("planets-body-lights"),
            size: (capacity * std::mem::size_of::<BodyLights>()) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    /// Profil de la Lune cuivrée (`shadows::umbra::render_table`) : 96 `vec4`, `ln e(q)` RVB, calculé une fois.
    fn make_profile_buffer(gpu: &GpuContext) -> wgpu::Buffer {
        let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("planets-umbra-profile"),
            size: UMBRA_PROFILE_BYTES,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut rows = [[0.0_f32; 4]; UMBRA_PROFILE_ROWS];
        rows[..crate::shadows::umbra::Q_COUNT]
            .copy_from_slice(crate::shadows::umbra::render_table());
        gpu.queue
            .write_buffer(&buffer, 0, bytemuck::cast_slice(&rows));
        buffer
    }

    /// Partage les réglages du graphe (interrupteur des ombres, `PostSettings::set_shadows_enabled`).
    pub fn set_settings(&mut self, settings: std::sync::Arc<PostSettings>) {
        self.settings = Some(settings);
    }

    fn shadows_enabled(&self) -> bool {
        self.settings.as_ref().is_none_or(|s| s.shadows_enabled())
    }

    /// Bilan de la construction des occultants de la dernière frame (occultants écartés, ombres coupées).
    pub fn shadow_stats(&self) -> ShadowStats {
        self.shadow_stats
    }

    /// Sources pour lesquelles un plan d'ombres a été construit à la dernière frame.
    #[cfg(test)]
    pub(crate) fn shadow_plan_sources(&self) -> Vec<u64> {
        self.shadow_plans.source_keys().collect()
    }

    /// Ensembles d'occultants des sphères dessinées cette frame (même ordre que `sphere_scissors`).
    pub fn shadow_sets(&self) -> &[ShadowSet] {
        &self.shadow_sets
    }

    fn make_ground_group(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
        view: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("planets-ground"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        })
    }

    /// Installe la table d'éclairement du sol (`AtmosphereResources::ground_illumination_view`) : les corps à atmosphère
    /// (`atmosphere::def_for`) sont alors éclairés par `albédo x S(mu)` (transmittance du Soleil et ciel inclus).
    pub fn set_ground_illumination(&mut self, gpu: &GpuContext, view: &wgpu::TextureView) {
        self.ground_group =
            Self::make_ground_group(&gpu.device, &self.ground_layout, &self.ground_sampler, view);
        self.ground_installed = true;
    }

    /// Impose la valeur stockée `E x P / pi` de tous les corps lambertiens (tests : `Some(1.0)` = albédo x cosinus).
    pub fn set_lambert_override(&mut self, value: Option<f32>) {
        self.lambert_override = value;
    }

    /// Point d'entrée des surfaces générées, pour le fil qui les calcule.
    pub fn surface_hub(&self) -> surface::SurfaceHub {
        self.surfaces.hub()
    }

    /// Table des matériaux (textures d'albédo et anneaux).
    pub fn materials(&self) -> &MaterialLibrary {
        &self.library
    }

    /// Charge les textures `<dir>/<clé>.ktx2` (voir `MaterialLibrary::load_dir`) ; journalise le bilan.
    pub fn load_textures(
        &mut self,
        gpu: &GpuContext,
        dir: &std::path::Path,
    ) -> library::LoadReport {
        let report = self.library.load_dir(gpu, dir);
        self.ring_shadows.invalidate();
        // CA-137 : une texture de lune absente d'un clone (KTX2 hors git, D49) est signalée, jamais silencieuse.
        let absent = body_textures::missing(dir, &body_textures::MOON_TEXTURES);
        if !absent.is_empty() {
            log::warn!(
                "textures des lunes absentes de {} : {} (corps en gris uni ; `python -I tools/textures/build_textures.py all`)",
                dir.display(),
                absent.join(", ")
            );
        }
        log::info!(
            "textures : {} chargée(s), {} refusée(s), {:.1} Mo de VRAM",
            report.loaded.len(),
            report.failed.len(),
            self.library.total_bytes() as f64 / 1.0e6
        );
        report
    }

    /// Enregistre l'albédo de `key` depuis une image déjà décodée (textures de substitution des tests).
    pub fn register_texture(
        &mut self,
        gpu: &GpuContext,
        key: &str,
        image: &texture::TextureImage,
    ) -> Result<(), texture::TextureError> {
        self.library.add_body(gpu, key, image)
    }

    /// Enregistre les anneaux de `key` (bande radiale RGBA, alpha compris).
    pub fn register_rings(
        &mut self,
        gpu: &GpuContext,
        key: &str,
        spec: crate::rings::RingSpec,
        image: &texture::TextureImage,
    ) -> Result<(), texture::TextureError> {
        self.ring_shadows.invalidate();
        self.library.add_rings(gpu, key, spec, image)
    }

    fn make_instance_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("planets-instances"),
            size: (capacity * std::mem::size_of::<SphereInstance>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    /// Corps retenus cette frame (sphères, cubes et quadrilatères), après le test d'empreinte.
    pub fn visible_count(&self) -> usize {
        self.draws.len() + self.mesh_count
    }

    /// Éléments dessinés en plus des corps : disques d'anneaux (les points et les marqueurs ont leur propre
    /// emplacement, `overlay`).
    pub fn overlay_count(&self) -> usize {
        self.rings.visible_count()
    }

    /// Passes de rendu ouvertes depuis la creation de la passe.
    pub fn render_passes_opened(&self) -> u64 {
        self.passes_opened
    }

    /// Rectangles de ciseau des sphères retenues cette frame.
    pub fn sphere_scissors(&self) -> Vec<PixelRect> {
        self.draws.iter().map(|d| d.scissor).collect()
    }

    /// Classe les corps : sphères (instances), cubes et quadrilatères (indices retenus).
    fn collect_visible(&mut self, frame: &FrameInputs<'_>) {
        let f = frame.frame;
        let camera = &f.camera;
        let to_view = camera.orientation.conjugate();
        let tan_y = (camera.fov_y_rad * 0.5).tan();
        let tan_half = [
            tan_y * f64::from(self.size_px[0]) / f64::from(self.size_px[1].max(1)),
            tan_y,
        ];
        self.draws.clear();
        self.instances.clear();
        self.shadow_sets.clear();
        self.light_sets.clear();
        self.ring_shadows.begin_frame();
        self.shadow_stats = ShadowStats::default();
        let shadows_on = self.shadows_enabled();
        let sources = ShadowSources { frame: f };
        self.shadow_plans.begin_frame();
        if let Some(settings) = &self.settings {
            settings.record_shadow_participants(if shadows_on { participant_count(f) } else { 0 });
        }
        self.kept_meshes.clear();
        let cull_meshes = f.bodies.len() <= MESH_CULL_MAX_BODIES;
        for (index, body) in f.bodies.iter().enumerate() {
            // Au-delà de `MESH_CULL_MAX_BODIES` : le préfixe seul décide (pas d'analyse de clé par corps).
            let style = has_mesh_prefix(&body.material.0)
                .then(|| cull_meshes.then(|| parse_material(&body.material)))
                .flatten();
            let is_mesh = match style {
                Some(style) => style.mesh != MeshKind::Sphere,
                None => has_mesh_prefix(&body.material.0),
            };
            if is_mesh {
                if !cull_meshes {
                    self.kept_meshes.push(index);
                    continue;
                }
                let center = to_view * UniversePos::delta_m(camera.position, body.position);
                let bound = body.radius_m * CUBE_BOUND_FACTOR;
                if sphere_footprint(center, bound, tan_half, self.size_px).is_some() {
                    self.kept_meshes.push(index);
                }
                continue;
            }
            let center = to_view * UniversePos::delta_m(camera.position, body.position);
            let radius_m =
                crate::frame::displayed_radius_m(body.radius_m, f.radius_scale, center.length());
            // Corps aplati (lots 2b et 2c) : `body.shape` porte le demi-axe équatorial et le rapport c / a à l'échelle du rayon de la
            // simulation ; l'instance porte le rayon équatorial AFFICHÉ (la caméra reste hors de l'ellipsoïde agrandi) et c / a.
            let drawn_radius_m = body.shape.map_or(radius_m, |s| {
                s.drawn_equatorial_m(body.radius_m, radius_m, f.radius_scale, center.length())
            });
            // Étoile de moins de 2 px : source ponctuelle de la passe `stars`, jamais les deux (CA-62 a).
            if body.emission.is_some()
                && !photometry::sun_is_resolved(
                    radius_m,
                    center.length(),
                    camera.fov_y_rad,
                    self.size_px[1],
                )
            {
                continue;
            }
            let Some(scissor) = sphere_footprint(center, drawn_radius_m, tan_half, self.size_px)
            else {
                continue;
            };
            let style = style.unwrap_or_else(|| parse_material(&body.material));
            // Texture d'albédo : les clés de test n'en ont jamais (pas de recherche par chaîne pour elles), ni un corps à
            // teinte unie ni une étoile. Texturé : teinte blanche, ombrage lambertien ; sinon la couleur de la clé.
            let plain = body.tint.is_some() || body.emission.is_some();
            let texture = if plain || body.material.0.starts_with("test:") {
                None
            } else {
                self.library.slot(&body.material.0)
            };
            // Ombrage 3 : le Soleil de référence, dessiné sans marque d'émetteur (image d'E1.2) ; 2 : étoile colorée.
            let (color, shade) = if let Some(emission) = &body.emission {
                let shade = if emission.reference_white { 3.0 } else { 2.0 };
                (emission.rgb(), shade)
            } else if let Some(tint) = &body.tint {
                (tint.reflectance(), 1.0)
            } else if texture.is_some() {
                ([1.0, 1.0, 1.0], 1.0)
            } else {
                (style.color, f32::from(u8::from(!style.flat)))
            };
            let (dominant, lights) = self.received.for_body(f.lights, body.position, to_view);
            let light_source = dominant.map(|i| &f.lights[i]);
            let mut photo = self.photometry(body, texture, light_source);
            // Petit disque d'une étoile créée : flux exact, continu avec la source ponctuelle (le Soleil de référence reste
            // tel quel, image d'E1.2).
            if body.emission.is_some_and(|e| !e.reference_white)
                && photometry::apparent_diameter_px(
                    radius_m,
                    center.length(),
                    camera.fov_y_rad,
                    self.size_px[1],
                ) < emitter::CORRECTED_BELOW_PX
            {
                photo[1] *=
                    emitter::flux_correction(center, drawn_radius_m, tan_half, self.size_px) as f32;
            }
            let to_sun = light_source.map_or(DVec3::ZERO, |l| {
                UniversePos::delta_m(body.position, l.position)
            });
            let light_world = if to_sun.length_squared() > 0.0 {
                to_sun.normalize()
            } else {
                DVec3::from(DEFAULT_LIGHT).normalize()
            };
            let light = (to_view * light_world).as_vec3();
            let orientation = (to_view * body.orientation).normalize();
            // Surface générée en service (corps créé à teinte unie) : le motif remplace la teinte, de même moyenne.
            let generated = body
                .tint
                // Un amas ni un trou noir n'en ont, même si un calcul fini trop tard en a laissé une sous son identifiant.
                .filter(|t| {
                    use crate::light::TintClass::{BlackHole, Debris};
                    body.emission.is_none() && !matches!(t.class, Debris | BlackHole)
                })
                .and_then(|tint| self.surfaces.terms(body.key, tint.bond_albedo));
            let color = generated.map_or(color, |(mul, _)| [mul; 3]);
            self.instances.push(SphereInstance {
                center_radius: [
                    center.x as f32,
                    center.y as f32,
                    center.z as f32,
                    drawn_radius_m as f32,
                ],
                color_shade: [color[0], color[1], color[2], shade],
                light: [
                    light.x,
                    light.y,
                    light.z,
                    self.library.tiles(texture) as f32,
                ],
                rect: scissor.ndc(self.size_px),
                orientation: [
                    orientation.x as f32,
                    orientation.y as f32,
                    orientation.z as f32,
                    orientation.w as f32,
                ],
                photo,
                shape: [
                    body.shape.map_or(1.0, |s| s.polar_ratio as f32),
                    generated.map_or(0.0, |(_, add)| add),
                    0.0,
                    0.0,
                ],
            });
            self.draws.push(SphereDraw {
                scissor,
                texture,
                surface: generated.map(|_| body.key),
            });
            self.light_sets.push(lights);
            let (set, stats) = match light_source {
                Some(source) if shadows_on && body.emission.is_none() => self
                    .shadow_plans
                    .plan_for(&sources, source)
                    .set_for(&sources, index, to_view, None),
                _ => (ShadowSet::EMPTY, ShadowStats::default()),
            };
            self.shadow_stats.dropped_occluders += stats.dropped_occluders;
            self.shadow_stats.light_time_fallbacks += stats.light_time_fallbacks;
            self.shadow_sets.push(set);
            // Ombre des anneaux sur la planète : échelle réelle seulement (D116).
            self.ring_shadows.push(
                &self.library,
                body,
                to_view,
                light_source,
                shadows_on && f.radius_scale <= 1.0,
            );
        }
        self.log_shadow_degradation();
    }

    /// Jamais de dégradation silencieuse : un occultant écarté ou des ombres coupées sont journalisés (une fois par épisode).
    fn log_shadow_degradation(&mut self) {
        let degraded =
            self.shadow_stats.dropped_occluders > 0 || self.shadow_stats.light_time_fallbacks > 0;
        if degraded && !self.shadow_logged {
            log::warn!(
                "ombres : {} occultant(s) pertinent(s) écarté(s) (maximum {} par corps), {} lecture(s) retardée(s) remplacée(s) par \
                 la position géométrique",
                self.shadow_stats.dropped_occluders,
                crate::shadows::MAX_OCCLUDERS,
                self.shadow_stats.light_time_fallbacks
            );
        }
        self.shadow_logged = degraded;
    }

    /// Photométrie d'un corps (`SphereInstance::photo`). `light` : sa source dominante.
    fn photometry(
        &self,
        body: &BodyDraw,
        texture: Option<usize>,
        light: Option<&LightSource>,
    ) -> [f32; 4] {
        if let Some(emission) = &body.emission {
            let centre = emission.luminance_cd_m2 / photometry::limb_darkening_disc_mean()
                * photometry::HDR_PRE_EXPOSURE;
            return [0.0, centre as f32, 0.0, 0.0];
        }
        let key = body.material.0.as_str();
        // Sans source : aucune lumière (le corps reste noir).
        let lambert = self.lambert_override.unwrap_or_else(|| {
            light.map_or(0.0, |l| {
                let distance = UniversePos::delta_m(body.position, l.position).length();
                let distance = if distance > 0.0 {
                    distance
                } else {
                    photometry::AU_M
                };
                (l.illuminance_lux(distance) * photometry::HDR_PRE_EXPOSURE / std::f64::consts::PI)
                    as f32
            })
        });
        let night_tiles = if texture.is_some() {
            self.library.night_tiles(key)
        } else {
            0
        };
        let night = if night_tiles > 0 {
            (photometry::NIGHT_LIGHTS_MAX_CD_M2 * photometry::HDR_PRE_EXPOSURE) as f32
        } else {
            0.0
        };
        let state = ground_attenuation(
            self.ground_installed,
            crate::atmosphere::def_for(key).is_some(),
        );
        if state == GroundAttenuation::MissingTable
            && self
                .unattenuated_atmosphere_bodies
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
                == 0
        {
            log::error!(
                "corps à atmosphère « {key} » dessiné sans table d'éclairement du sol (set_ground_illumination non appelé) :                  sol non atténué par l'atmosphère"
            );
        }
        let atmosphere = f32::from(u8::from(state == GroundAttenuation::Table));
        [lambert, atmosphere, night, night_tiles as f32]
    }

    /// Prépare `GeometryRenderer` pour les cubes et quadrilatères retenus. Quand tous les corps de la frame le sont
    /// (scénario `drawcalls`), la tranche d'origine est passée telle quelle, sans copie.
    fn prepare_meshes(&mut self, gpu: &GpuContext, frame: &FrameInputs<'_>) {
        let f = frame.frame;
        self.mesh_count = self.kept_meshes.len();
        if self.kept_meshes.len() == f.bodies.len() {
            self.meshes.prepare(
                gpu,
                &frame.camera,
                f.first_light_position(),
                f.bodies,
                f.radius_scale,
            );
            return;
        }
        self.mesh_scratch.truncate(self.kept_meshes.len());
        for (slot, &index) in self.kept_meshes.iter().enumerate() {
            let source = &f.bodies[index];
            if let Some(copy) = self.mesh_scratch.get_mut(slot) {
                copy.key = source.key;
                copy.position = source.position;
                copy.radius_m = source.radius_m;
                copy.orientation = source.orientation;
                copy.material.0.clone_from(&source.material.0);
                copy.emission = source.emission;
                copy.tint = source.tint;
            } else {
                self.mesh_scratch.push(source.clone());
            }
        }
        self.meshes.prepare(
            gpu,
            &frame.camera,
            f.first_light_position(),
            &self.mesh_scratch,
            f.radius_scale,
        );
    }

    fn upload_spheres(&mut self, gpu: &GpuContext, frame: &FrameInputs<'_>) {
        let _wgpu = zone(Zone::Wgpu);
        if self.instances.len() > self.capacity {
            self.capacity = self.instances.len().next_power_of_two();
            self.instance_buffer = Self::make_instance_buffer(&gpu.device, self.capacity);
        }
        if self.shadow_sets.len() > self.shadow_capacity {
            self.shadow_capacity = self.shadow_sets.len().next_power_of_two();
            self.shadow_buffer = Self::make_shadow_buffer(&gpu.device, self.shadow_capacity);
            self.light_buffer = Self::make_light_buffer(&gpu.device, self.shadow_capacity);
            self.ring_shadows.invalidate();
        }
        if !self.shadow_sets.is_empty() {
            gpu.queue.write_buffer(
                &self.shadow_buffer,
                0,
                bytemuck::cast_slice(&self.shadow_sets),
            );
            gpu.queue.write_buffer(
                &self.light_buffer,
                0,
                bytemuck::cast_slice(&self.light_sets),
            );
        }
        self.ring_shadows.upload(gpu);
        self.ring_shadows.prepare_groups(
            gpu,
            &self.shadow_layout,
            &self.shadow_buffer,
            &self.shadow_profile,
            &self.light_buffer,
            &self.library,
        );
        self.view
            .write(&gpu.queue, &ViewUniform::new(&frame.camera, self.size_px));
        if !self.instances.is_empty() {
            gpu.queue.write_buffer(
                &self.instance_buffer,
                0,
                bytemuck::cast_slice(&self.instances),
            );
        }
    }
}

impl RenderPass for PlanetsPass {
    fn name(&self) -> &'static str {
        "planets"
    }

    fn resize(&mut self, _gpu: &GpuContext, size: [u32; 2], _formats: &TargetFormats) {
        self.size_px = size;
    }

    fn register_material(
        &mut self,
        gpu: &GpuContext,
        key: &str,
        albedo: Option<&texture::TextureImage>,
        rings: Option<(crate::rings::RingSpec, &texture::TextureImage)>,
    ) {
        if let Some(image) = albedo {
            self.register_texture(gpu, key, image)
                .expect("albédo de substitution");
        }
        if let Some((spec, image)) = rings {
            self.register_rings(gpu, key, spec, image)
                .expect("anneaux de substitution");
        }
    }

    fn prepare(&mut self, gpu: &GpuContext, frame: &FrameInputs<'_>) {
        {
            let _wgpu = zone(Zone::Wgpu);
            self.surfaces.prepare(gpu);
        }
        {
            let _ours = zone(Zone::Ours);
            self.collect_visible(frame);
        }
        {
            // `GeometryRenderer::prepare` est du code Pandora (copies, matrices) ; son `write_buffer` n'est pas séparable.
            let _ours = zone(Zone::Ours);
            self.prepare_meshes(gpu, frame);
        }
        self.upload_spheres(gpu, frame);
        {
            // Anneaux : code Pandora (projection, tampons) ; leurs écritures de tampon sont
            // comptées dans « notre code » comme celles de `GeometryRenderer`.
            let _ours = zone(Zone::Ours);
            self.rings.prepare(
                gpu,
                frame,
                &self.library,
                self.size_px,
                self.lambert_override,
                self.shadows_enabled(),
            );
        }
    }

    fn record(
        &mut self,
        gpu: &GpuContext,
        _frame: &FrameInputs<'_>,
        targets: &FrameTargets<'_>,
        encoder: &mut wgpu::CommandEncoder,
    ) {
        self.surfaces.record_copies(gpu, encoder);
        if self.visible_count() == 0 && self.overlay_count() == 0 {
            return; // rien à dessiner (aucun centre de pixel couvert, aucun anneau, point ni marqueur) : coût GPU nul
        }
        self.passes_opened += 1;
        let _wgpu = zone(Zone::Wgpu);
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("planets"),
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
        // Cubes et quadrilatères d'abord (ils n'utilisent pas le ciseau) ; les sphères ensuite, chacune sous son
        // ciseau, qui reste actif jusqu'à la fin de la passe.
        if self.mesh_count > 0 {
            self.meshes.draw(&mut pass);
        }
        if !self.draws.is_empty() {
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.view.bind_group, &[]);
            pass.set_bind_group(2, &self.ground_group, &[]);
            pass.set_vertex_buffer(0, self.instance_buffer.slice(..));
            for (index, draw) in self.draws.iter().enumerate() {
                let r = draw.scissor;
                pass.set_scissor_rect(r.x, r.y, r.width, r.height);
                match draw.surface.and_then(|key| self.surfaces.group(key)) {
                    Some(group) => {
                        pass.set_pipeline(&self.generated_pipeline);
                        pass.set_bind_group(1, group, &[]);
                    }
                    None => {
                        pass.set_pipeline(&self.pipeline);
                        pass.set_bind_group(1, self.library.bind_group(draw.texture), &[]);
                    }
                }
                pass.set_bind_group(3, self.ring_shadows.group(index), &[]);
                pass.draw(0..4, index as u32..index as u32 + 1);
            }
        }
        // Recouvrements : le ciseau est rendu à la cible entière (les sphères l'ont réduit à leur rectangle).
        pass.set_scissor_rect(0, 0, self.size_px[0], self.size_px[1]);
        self.rings.draw(&mut pass, &self.library);
        pass.set_scissor_rect(0, 0, self.size_px[0], self.size_px[1]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mesh_keys_are_recognised_by_prefix_only() {
        assert!(has_mesh_prefix("test:cube:e65933"));
        assert!(has_mesh_prefix("test:quad:ffffff:flat"));
        assert!(!has_mesh_prefix("test:cube"));
        assert!(!has_mesh_prefix("test:cubes:e65933"));
        assert!(!has_mesh_prefix("test:sphere:3c6ebe"));
        assert!(!has_mesh_prefix("earth"));
        assert!(!has_mesh_prefix("test:"));
        // Prefixe exact mais cle mal formee (couleur absente) : parse_material en fait une sphere, que la voie
        // sphere dessine ; la voie maillage ne la recoit pas.
        let key = crate::frame::MaterialKey("test:cube:zz".to_owned());
        assert!(has_mesh_prefix(&key.0));
        assert_eq!(parse_material(&key).mesh, MeshKind::Sphere);
    }

    #[test]
    fn sphere_instance_is_112_bytes() {
        assert_eq!(std::mem::size_of::<SphereInstance>(), 112);
    }

    /// Miroir CPU de l'intersection du shader (mêmes opérations en f32) : normale de surface au point vu.
    fn shader_normal_f32(centre: Vec3, radius: f32, ray: Vec3) -> Option<Vec3> {
        let along = centre.dot(ray);
        let perp = centre - along * ray;
        let h2 = radius * radius - perp.dot(perp);
        if h2 < 0.0 || along <= 0.0 {
            return None;
        }
        let t = along - h2.sqrt();
        (t > 0.0).then(|| ((ray * t) - centre).normalize())
    }

    /// Notes de T-E1 (point 8 de la revue) : l'erreur f32 de la normale près de la surface doit rester très inférieure
    /// à un texel de la texture de la Terre (21 600 px, OD-3). Altitudes de D39 (400 km) à la limite de netteté (2 000 km).
    #[test]
    fn the_f32_surface_normal_stays_far_below_one_earth_texel_near_the_surface() {
        let radius_m = 6_371_000.0_f64;
        let texel_rad = std::f64::consts::TAU / 21_600.0;
        for altitude_m in [4.0e5, 1.0e6, 2.0e6] {
            let distance = radius_m + altitude_m;
            let limb = (radius_m / distance).asin();
            let mut worst = 0.0_f64;
            // Balayage de la silhouette : angle de visée de 0 à 99,9 % de l'angle du limbe, plusieurs azimuts.
            for step in 0..200 {
                let angle = limb * 0.999 * f64::from(step) / 199.0;
                for az in 0..8 {
                    let phi = f64::from(az) * std::f64::consts::FRAC_PI_4;
                    let ray64 = DVec3::new(
                        angle.sin() * phi.cos(),
                        angle.sin() * phi.sin(),
                        -angle.cos(),
                    );
                    // Référence f64.
                    let centre64 = DVec3::new(0.0, 0.0, -distance);
                    let along = centre64.dot(ray64);
                    let perp = centre64 - along * ray64;
                    let t = along - (radius_m * radius_m - perp.length_squared()).sqrt();
                    let exact = (ray64 * t - centre64).normalize();
                    let ray32 = ray64.as_vec3().normalize();
                    let n32 = shader_normal_f32(centre64.as_vec3(), radius_m as f32, ray32)
                        .expect("le rayon touche la sphère");
                    let error = f64::from(n32.as_dvec3().angle_between(exact) as f32);
                    worst = worst.max(error);
                }
            }
            // Au limbe (rayon rasant) la normale est mal conditionnée par nature : on borne à 99,9 % de l'angle.
            assert!(
                worst < texel_rad,
                "altitude {altitude_m} m : erreur {worst:.3e} rad >= 1 texel ({texel_rad:.3e} rad)"
            );
            eprintln!(
                "altitude {altitude_m:.0} m : pire erreur {worst:.3e} rad = {:.3} texel",
                worst / texel_rad
            );
        }
    }

    #[test]
    fn the_sphere_shader_is_valid_wgsl() {
        let source = shader_source();
        let module = naga::front::wgsl::parse_str(&source).expect("WGSL valide");
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .expect("module valide");
    }
}
