//! Anneaux de Saturne (lot R1). Dossier du lot ; shaders dans `shaders/rings/`.
//!
//! Le disque est un plan analytique (intersection rayon / plan dans le fragment), dessiné après les sphères dans la
//! même passe de rendu : la profondeur des planètes occulte la partie des anneaux qui passe derrière elles. Un corps a
//! des anneaux si `MaterialLibrary::rings(clé)` en connaît ; le plan est l'équateur du corps (+Y du repère « sphère »
//! tourné par l'orientation IAU). Les rayons suivent `BodyDraw::radius_m` à l'échelle affichée (EF-12) : les anneaux
//! sont agrandis comme la planète.
//!
//! Dimensions : la bande de texture (Solar System Scope) n'a pas d'étendue documentée ; elle est MESURÉE. Les quatre
//! bords nets de son profil d'alpha (début de l'anneau B, fin de B, début de A, fin de A) sont ajustés linéairement sur
//! les rayons de la table NSSDC « Planetary Rings Fact Sheet »
//! (https://nssdc.gsfc.nasa.gov/planetary/factsheet/satringfact.html, consultée le 2026-10-28) : B 91 975 à 117 507 km,
//! A 122 340 à 136 780 km, rayon équatorial de Saturne 60 268 km. Résultat sur la copie WebP 4 092 px de la bibliothèque
//! locale : u = 0 à 72 633 km, u = 1 à 140 886 km, résidus de 27, 911, 1 003 et 119 km (précision de détection d'un bord :
//! ~0,01 en u, soit ~700 km). L'original 8 192 x 500 px (fourni le 2026-11-03) a le même profil d'alpha en u que la copie
//! (corrélation 0,99994, échelle/décalage optimaux 1,000 / 0,000) : la correspondance est inchangée. Contrôle indépendant
//! sur 6 repères (début C, fin B, début A, Encke, Keeler, fin A) : 71 137 à 141 149 km, résidus <= 1 795 km, soit 1,5 à 2 %
//! d'écart (la division de Cassini de la texture est plus large que la réalité) ; constante conservée.
//!
//! Au-delà du bord extérieur de l'anneau A (136 780 km, même table), la bande garde un alpha faible (7 à 36 / 255) à couleur
//! bleue résiduelle, que la normalisation de l'anneau A amplifiait en un liseré bleu : la matière s'arrête à
//! `RingSpec::edge_m` (anneaux visibles et ombre sur le globe), la correspondance u -> rayon restant celle ci-dessus. L'anneau F
//! (au-delà de ce bord) n'est donc pas dessiné.

pub mod shadow;

use bytemuck::{Pod, Zeroable};
use glam::DVec3;
use pandora_coords::UniversePos;

use crate::depth::DEPTH_COMPARE;
use crate::device::{DEPTH_FORMAT, GpuContext};
use crate::frame::BodyDraw;
use crate::pass::{FrameInputs, PassResult, TargetFormats, with_validation_scope};
use crate::planet::library::MaterialLibrary;
use crate::planet::view::{ViewBinding, ViewUniform};
use crate::planet::{PixelRect, sphere_footprint};

const SHADER: &str = include_str!("../../shaders/rings/rings.wgsl");

/// Source complète du shader des anneaux : la fonction d'ombre (lots 2a et 2b) puis le shader proprement dit.
fn shader_source() -> String {
    [crate::shadows::SHADER_PART, SHADER].join(
        "
",
    )
}
const INITIAL_CAPACITY: usize = 4;

/// Couche classique à diffusion simple d'une zone des anneaux (voir `ring_i_over_f`). `varpi_p` et `tau` sont les valeurs
/// PHYSIQUES de la zone ; `mean_alpha` et `mean_luma` sont les moyennes de la bande de texture sur la zone (alpha, et
/// luminance linéaire ; moyennes simples) : la texture ne donne que le DÉTAIL RADIAL, `varpi_p(r) = varpi_p x Y_tex(r) /
/// mean_luma` et `tau(r) = tau x alpha_tex(r) / mean_alpha` (rendu-photometrie.md § 2.2).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RingLayer {
    /// Borne supérieure de la zone en coordonnée radiale u de la bande (la zone commence à la borne de la précédente).
    pub u_max: f32,
    /// Produit albédo de diffusion simple x fonction de phase, à α = 6°.
    pub varpi_p: f32,
    /// Profondeur optique normale.
    pub tau: f32,
    pub mean_alpha: f32,
    pub mean_luma: f32,
}

/// Nombre de zones d'un disque : C, B, division de Cassini, A.
pub const RING_LAYERS: usize = 4;

/// Étendue radiale d'un disque d'anneaux, en mètres, comptée depuis le centre du corps (échelle réelle), et ses zones.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RingSpec {
    pub inner_m: f64,
    /// Rayon correspondant à u = 1 de la bande : fixe la correspondance u -> rayon.
    pub outer_m: f64,
    /// Bord extérieur de la matière (`<= outer_m`) : profondeur optique nulle au-delà, quel que soit le contenu de la bande.
    pub edge_m: f64,
    pub layers: [RingLayer; RING_LAYERS],
}

impl RingSpec {
    /// Disque dont les quatre zones ont les mêmes paramètres et une bande de moyennes 1 (tests, corps sans table).
    pub fn uniform(inner_m: f64, outer_m: f64, varpi_p: f32, tau: f32) -> Self {
        let layer = RingLayer {
            u_max: 1.0,
            varpi_p,
            tau,
            mean_alpha: 1.0,
            mean_luma: 1.0,
        };
        Self {
            inner_m,
            outer_m,
            edge_m: outer_m,
            layers: [layer; RING_LAYERS],
        }
    }
}

/// Zones de la bande de Saturne : bords en u mesurés sur la texture (profil d'alpha : début de B, fin de B, début de A,
/// voir l'en-tête), paramètres physiques ajustés sur [salo-french-2010] Table 5 (F555W, α = 6°, relue dans le PDF
/// arXiv:1007.0349 le 2026-11-04) pour la loi de [cuzzi-filacchione-marouf-2018] éq. 3.5 et 3.6. AJUSTEMENT AVEC LA BANDE
/// RÉELLE (`tools/physics-lab/r2_rings_texture_fit.py`, `docs/physics/rendu-photometrie.md` § 2.2) : `mean_alpha` et
/// `mean_luma` sont des moyennes SIMPLES, non pondérées, de la bande sur les régions de la Table 5 (C 78-83 Mm, B 100-107 Mm,
/// A 127-129 Mm) ; ϖP et τ sont ceux qui, avec ces moyennes, font suivre la Table 5 au rendu moyenné par aire (l'I/F n'est pas
/// linéaire en τ : une normalisation pondérée par l'alpha, utilisée avant, rendait C 24 à 30 % trop sombre) :
/// - C : ϖP = 0,972, τ = 0,082 ;
/// - B : ϖP = 2,93, opaque (τ = 2 : sans effet sur I/F tant que τ (1/μ0 + 1/μ) > 5, NON VÉRIFIÉ) ;
/// - A : ϖP = 2,676, τ = 0,438 ;
/// - division de Cassini : paramètres de C avec ses propres moyennes de bande (NON VÉRIFIÉE : regroupée avec C dans
///   [cuzzi-filacchione-marouf-2018], aucune mesure de [salo-french-2010]).
///
/// Moyennes de luminance : celles de la bande KTX2 LIVRÉE (BC7, mesurées par calcul GPU, test
/// `the_ring_normalisation_constants_are_the_means_of_the_delivered_strip`) : C 0,0241, B 0,1765, A 0,0937, Cassini 0,0375, soit
/// +3,3 %, +0,5 %, +1,1 %, +1,6 % de celles de la copie WebP de l'ajustement (0,0233 / 0,1757 / 0,0927 / 0,0369). Les alphas sont
/// identiques à 0,1 % près. Domaine : α <= 6° (au-delà, le facteur de phase n'est pas modélisé et la face éclairée est
/// surestimée). Résidus : `TOL-46`.
pub const SATURN_RINGS: RingSpec = RingSpec {
    inner_m: 72_633.0e3,
    outer_m: 140_886.0e3,
    edge_m: 136_780.0e3,
    layers: [
        RingLayer {
            u_max: 0.2830,
            varpi_p: 0.972,
            tau: 0.082,
            mean_alpha: 0.2702,
            mean_luma: 0.0241,
        },
        RingLayer {
            u_max: 0.6708,
            varpi_p: 2.93,
            tau: 2.0,
            mean_alpha: 0.9238,
            mean_luma: 0.1765,
        },
        RingLayer {
            u_max: 0.7136,
            varpi_p: 0.972,
            tau: 0.082,
            mean_alpha: 0.3553,
            mean_luma: 0.0375,
        },
        RingLayer {
            u_max: 1.0,
            varpi_p: 2.676,
            tau: 0.438,
            mean_alpha: 0.6904,
            mean_luma: 0.0937,
        },
    ],
};

/// I/F d'une couche à diffusion simple ([cuzzi-filacchione-marouf-2018] éq. 3.5 et 3.6, d'après Chandrasekhar 1960) :
/// `mu0` et `mu` sont les cosinus de l'incidence et de l'émergence depuis la normale (positifs). Face éclairée (Soleil et
/// observateur du même côté) : `ϖP μ0 / (4 (μ0 + μ)) [1 - exp(-τ (1/μ0 + 1/μ))]` ; face non éclairée :
/// `ϖP μ0 / (4 (μ0 - μ)) [exp(-τ/μ0) - exp(-τ/μ)]` (limite μ -> μ0 : `ϖP τ exp(-τ/μ0) / (4 μ0)`). Miroir CPU de
/// `rings.wgsl`.
pub fn ring_i_over_f(varpi_p: f64, tau: f64, mu0: f64, mu: f64, lit_face: bool) -> f64 {
    if lit_face {
        varpi_p * mu0 / (4.0 * (mu0 + mu)) * (1.0 - (-tau * (1.0 / mu0 + 1.0 / mu)).exp())
    } else if (mu0 - mu).abs() < 1.0e-6 * mu0 {
        varpi_p * tau * (-tau / mu0).exp() / (4.0 * mu0)
    } else {
        varpi_p * mu0 / (4.0 * (mu0 - mu)) * ((-tau / mu0).exp() - (-tau / mu).exp())
    }
}

/// Anneaux connus d'une clé de matériau.
pub fn spec_for(body_key: &str) -> Option<RingSpec> {
    (body_key == "saturn").then_some(SATURN_RINGS)
}

/// Opacité de la couche vue sous le cosinus d'émergence `mu` : `1 - exp(-τ/μ)`.
pub fn ring_opacity(tau: f64, mu: f64) -> f64 {
    1.0 - (-tau / mu).exp()
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct RingInstance {
    center_outer: [f32; 4],
    axis_inner: [f32; 4],
    light: [f32; 4],
    rect: [f32; 4],
    /// Par zone : (ϖP / luminance moyenne de la bande, τ / alpha moyen de la bande, borne u, 0) ; `layers[3].w` : rayon du
    /// bord extérieur de la matière (m, à l'échelle affichée).
    layers: [[f32; 4]; RING_LAYERS],
    /// Ombre de la planète sur les anneaux (lot 2b) : xyz = direction unitaire vers le Soleil (repère vue), w = distance (m).
    sun: [f32; 4],
    /// x = rayon équatorial de la planète (m), y = rapport polaire / équatorial, z = 1 si l'ombre est active (0 : coupée, ou
    /// mode agrandi, D116), w = rayon du Soleil (m).
    shape: [f32; 4],
    /// Couleur de la source dominante (luminance 1).
    colour: [f32; 4],
}

const ATTRIBUTES: [wgpu::VertexAttribute; 11] = wgpu::vertex_attr_array![
    0 => Float32x4,
    1 => Float32x4,
    2 => Float32x4,
    3 => Float32x4,
    4 => Float32x4,
    5 => Float32x4,
    6 => Float32x4,
    7 => Float32x4,
    8 => Float32x4,
    9 => Float32x4,
    10 => Float32x4,
];

/// Un disque dessiné : rectangle de ciseau et texture (indice dans la liste des matériaux d'anneaux de la frame).
struct RingDraw {
    scissor: PixelRect,
    key: String,
}

pub struct RingsRenderer {
    pipeline: wgpu::RenderPipeline,
    view: ViewBinding,
    instances_buffer: wgpu::Buffer,
    capacity: usize,
    instances: Vec<RingInstance>,
    draws: Vec<RingDraw>,
}

impl RingsRenderer {
    pub fn new(
        gpu: &GpuContext,
        formats: &TargetFormats,
        materials: &wgpu::BindGroupLayout,
    ) -> PassResult<Self> {
        with_validation_scope(&gpu.device, || Self::build(gpu, formats, materials))
    }

    fn build(gpu: &GpuContext, formats: &TargetFormats, materials: &wgpu::BindGroupLayout) -> Self {
        let device = &gpu.device;
        let view = ViewBinding::new(device, "rings-view");
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("rings"),
            source: wgpu::ShaderSource::Wgsl(shader_source().into()),
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("rings"),
            bind_group_layouts: &[Some(&view.layout), Some(materials)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("rings"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<RingInstance>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &ATTRIBUTES,
                })],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                cull_mode: None,
                ..Default::default()
            },
            // Test de profondeur contre les planètes, sans écriture (transparence).
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(DEPTH_COMPARE),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: formats.hdr,
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::One,
                            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                            operation: wgpu::BlendOperation::Add,
                        },
                        alpha: wgpu::BlendComponent::OVER,
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        Self {
            pipeline,
            view,
            instances_buffer: Self::make_buffer(device, INITIAL_CAPACITY),
            capacity: INITIAL_CAPACITY,
            instances: Vec::new(),
            draws: Vec::new(),
        }
    }

    fn make_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("rings-instances"),
            size: (capacity * std::mem::size_of::<RingInstance>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    /// Disques retenus cette frame.
    pub fn visible_count(&self) -> usize {
        self.draws.len()
    }

    /// Rectangles de ciseau des disques retenus.
    pub fn scissors(&self) -> Vec<PixelRect> {
        self.draws.iter().map(|d| d.scissor).collect()
    }

    /// Prépare les disques des corps qui ont des anneaux et dont l'empreinte couvre un centre de pixel.
    pub fn prepare(
        &mut self,
        gpu: &GpuContext,
        frame: &FrameInputs<'_>,
        materials: &MaterialLibrary,
        size_px: [u32; 2],
        lambert_override: Option<f32>,
        shadows: bool,
    ) {
        self.draws.clear();
        self.instances.clear();
        let f = frame.frame;
        let to_view = f.camera.orientation.conjugate();
        let tan_y = (f.camera.fov_y_rad * 0.5).tan();
        let tan_half = [
            tan_y * f64::from(size_px[0]) / f64::from(size_px[1].max(1)),
            tan_y,
        ];
        let setup = RingSetup {
            tan_half,
            size_px,
            lambert_override,
            shadows,
        };
        for body in f.bodies {
            let Some((spec, _)) = materials.rings(&body.material.0) else {
                continue;
            };
            if let Some((instance, draw)) = ring_instance(body, spec, f, to_view, &setup) {
                self.instances.push(instance);
                self.draws.push(draw);
            }
        }
        if self.instances.len() > self.capacity {
            self.capacity = self.instances.len().next_power_of_two();
            self.instances_buffer = Self::make_buffer(&gpu.device, self.capacity);
        }
        self.view
            .write(&gpu.queue, &ViewUniform::new(&frame.camera, size_px));
        if !self.instances.is_empty() {
            gpu.queue.write_buffer(
                &self.instances_buffer,
                0,
                bytemuck::cast_slice(&self.instances),
            );
        }
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, materials: &MaterialLibrary) {
        if self.draws.is_empty() {
            return;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.view.bind_group, &[]);
        pass.set_vertex_buffer(0, self.instances_buffer.slice(..));
        for (index, draw) in self.draws.iter().enumerate() {
            let Some((_, texture)) = materials.rings(&draw.key) else {
                continue;
            };
            let r = draw.scissor;
            pass.set_scissor_rect(r.x, r.y, r.width, r.height);
            pass.set_bind_group(1, &texture.bind_group, &[]);
            pass.draw(0..4, index as u32..index as u32 + 1);
        }
    }
}

/// Réglages de la frame communs à tous les disques.
struct RingSetup {
    tan_half: [f64; 2],
    size_px: [u32; 2],
    lambert_override: Option<f32>,
    shadows: bool,
}

/// Instance et ciseau d'un disque, `None` s'il ne couvre aucun centre de pixel.
fn ring_instance(
    body: &BodyDraw,
    spec: &RingSpec,
    f: &crate::frame::RenderFrame<'_>,
    to_view: glam::DQuat,
    setup: &RingSetup,
) -> Option<(RingInstance, RingDraw)> {
    let RingSetup {
        tan_half,
        size_px,
        lambert_override,
        shadows,
    } = *setup;
    let center = to_view * UniversePos::delta_m(f.camera.position, body.position);
    // Même échelle effective que la sphère du corps (bornée par la distance de la caméra, EF-12).
    let scale = crate::frame::displayed_radius_m(body.radius_m, f.radius_scale, center.length())
        / body.radius_m.max(1.0);
    let (inner, outer) = (spec.inner_m * scale, spec.outer_m * scale);
    let scissor = sphere_footprint(center, outer, tan_half, size_px)?;
    let source = crate::light::dominant(f.lights, body.position).map(|i| &f.lights[i]);
    let to_sun = source.map_or(DVec3::ZERO, |l| {
        UniversePos::delta_m(body.position, l.position)
    });
    let light_world = if to_sun.length_squared() > 0.0 {
        to_sun.normalize()
    } else {
        DVec3::Y
    };
    // Éclairement stocké `E x P / pi` à la distance du corps au Soleil (la même valeur que pour la sphère).
    let sun_distance = if to_sun.length_squared() > 0.0 {
        to_sun.length()
    } else {
        crate::photometry::AU_M
    };
    let illumination = lambert_override.unwrap_or_else(|| {
        source.map_or(0.0, |l| {
            (l.illuminance_lux(sun_distance) * crate::photometry::HDR_PRE_EXPOSURE
                / std::f64::consts::PI) as f32
        })
    });
    let colour = source.map_or([1.0; 3], |l| l.rgb);
    let axis_world = body.orientation * DVec3::Y;
    let axis = (to_view * axis_world).as_vec3();
    let light = (to_view * light_world).as_vec3();
    // Ombre de la planète sur les anneaux : active à l'échelle réelle seulement (D116). Planète sans forme (`BodyDraw::shape`) : sphère de
    // rayon `radius_m` (c / a = 1) ; l'ombre n'est jamais coupée pour ce motif.
    let shadow_on = shadows && f.radius_scale <= 1.0 && to_sun.length_squared() > 0.0;
    let sun_distance_m = to_sun.length();
    let sun_view = (to_view * (to_sun / sun_distance_m.max(f64::MIN_POSITIVE))).as_vec3();
    let (equatorial_m, polar_ratio) = body
        .shape
        .map_or((body.radius_m, 1.0), |s| (s.equatorial_m, s.polar_ratio));
    let (sun, shape) = if shadow_on {
        (
            [sun_view.x, sun_view.y, sun_view.z, sun_distance_m as f32],
            [
                equatorial_m as f32,
                polar_ratio as f32,
                1.0,
                source.map_or(0.0, |l| l.radius_m) as f32,
            ],
        )
    } else {
        ([0.0; 4], [1.0, 1.0, 0.0, 0.0])
    };
    let mut layers = spec.layers.map(|l| {
        [
            l.varpi_p / l.mean_luma.max(1.0e-6),
            l.tau / l.mean_alpha.max(1.0e-6),
            l.u_max,
            0.0,
        ]
    });
    layers[RING_LAYERS - 1][3] = (spec.edge_m * scale) as f32;
    let instance = RingInstance {
        center_outer: [
            center.x as f32,
            center.y as f32,
            center.z as f32,
            outer as f32,
        ],
        axis_inner: [axis.x, axis.y, axis.z, inner as f32],
        light: [light.x, light.y, light.z, illumination],
        rect: scissor.ndc(size_px),
        layers,
        sun,
        shape,
        colour: [colour[0], colour[1], colour[2], 0.0],
    };
    Some((
        instance,
        RingDraw {
            scissor,
            key: body.material.0.clone(),
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instance_is_176_bytes() {
        assert_eq!(std::mem::size_of::<RingInstance>(), 176);
    }

    #[test]
    fn the_saturn_strip_maps_the_nssdc_ring_edges_within_one_edge_detection_error() {
        // Bords NSSDC (km) et position u mesurée sur la texture (profil d'alpha, 4 092 px) : la fonction linéaire de la
        // constante doit les retrouver à moins de ~1 100 km (0,016 en u).
        let spec = spec_for("saturn").expect("anneaux");
        for (u, edge_km) in [
            (0.2830, 91_975.0),
            (0.6708, 117_507.0),
            (0.7136, 122_340.0),
            (0.9416, 136_780.0),
        ] {
            let r_km = (spec.inner_m + u * (spec.outer_m - spec.inner_m)) / 1.0e3;
            assert!(
                (r_km - edge_km).abs() < 1_100.0,
                "u = {u} : {r_km} km pour {edge_km} km"
            );
        }
        assert!(spec.inner_m > 60_268.0e3, "au-delà de la planète");
        assert!(spec_for("jupiter").is_none());
    }

    #[test]
    fn the_rings_shader_is_valid_wgsl() {
        let module = naga::front::wgsl::parse_str(&shader_source()).expect("WGSL valide");
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .expect("module valide");
    }
}
