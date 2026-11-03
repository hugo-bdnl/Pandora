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
const INITIAL_CAPACITY: usize = 4;

/// Étendue radiale d'un disque d'anneaux, en mètres, comptée depuis le centre du corps (échelle réelle).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RingSpec {
    pub inner_m: f64,
    pub outer_m: f64,
}

/// Étendue de la bande d'anneaux de Saturne, ajustée sur les bords NSSDC (voir l'en-tête).
pub const SATURN_RINGS: RingSpec = RingSpec {
    inner_m: 72_633.0e3,
    outer_m: 140_886.0e3,
};

/// Anneaux connus d'une clé de matériau.
pub fn spec_for(body_key: &str) -> Option<RingSpec> {
    (body_key == "saturn").then_some(SATURN_RINGS)
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct RingInstance {
    center_outer: [f32; 4],
    axis_inner: [f32; 4],
    light: [f32; 4],
    rect: [f32; 4],
}

const ATTRIBUTES: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![
    0 => Float32x4,
    1 => Float32x4,
    2 => Float32x4,
    3 => Float32x4,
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
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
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
        for body in f.bodies {
            let Some((spec, _)) = materials.rings(&body.material.0) else {
                continue;
            };
            if let Some((instance, draw)) = ring_instance(body, spec, f, to_view, tan_half, size_px)
            {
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

/// Instance et ciseau d'un disque, `None` s'il ne couvre aucun centre de pixel.
fn ring_instance(
    body: &BodyDraw,
    spec: &RingSpec,
    f: &crate::frame::RenderFrame<'_>,
    to_view: glam::DQuat,
    tan_half: [f64; 2],
    size_px: [u32; 2],
) -> Option<(RingInstance, RingDraw)> {
    let center = to_view * UniversePos::delta_m(f.camera.position, body.position);
    // Même échelle effective que la sphère du corps (bornée par la distance de la caméra, EF-12).
    let scale = crate::frame::displayed_radius_m(body.radius_m, f.radius_scale, center.length())
        / body.radius_m.max(1.0);
    let (inner, outer) = (spec.inner_m * scale, spec.outer_m * scale);
    let scissor = sphere_footprint(center, outer, tan_half, size_px)?;
    let to_sun = UniversePos::delta_m(body.position, f.sun);
    let light_world = if to_sun.length_squared() > 0.0 {
        to_sun.normalize()
    } else {
        DVec3::Y
    };
    let axis_world = body.orientation * DVec3::Y;
    let axis = (to_view * axis_world).as_vec3();
    let light = (to_view * light_world).as_vec3();
    let instance = RingInstance {
        center_outer: [
            center.x as f32,
            center.y as f32,
            center.z as f32,
            outer as f32,
        ],
        axis_inner: [axis.x, axis.y, axis.z, inner as f32],
        light: [light.x, light.y, light.z, 0.0],
        rect: scissor.ndc(size_px),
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
    fn instance_is_64_bytes() {
        assert_eq!(std::mem::size_of::<RingInstance>(), 64);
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
        let module = naga::front::wgsl::parse_str(SHADER).expect("WGSL valide");
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .expect("module valide");
    }
}
