//! Primitives GPU de l'aperçu : tampon d'instances refait seulement quand l'aperçu ou la vue changent.

use bytemuck::{Pod, Zeroable};
use glam::{DQuat, DVec3};
use pandora_coords::UniversePos;

use super::PreviewDraw;
use super::curve::{Lens, Segment, tessellate};
use crate::depth::{DEPTH_COMPARE, NEAR_M};
use crate::device::{DEPTH_FORMAT, GpuContext};
use crate::frame::displayed_radius_m;
use crate::pass::{FrameInputs, PassResult, TargetFormats, with_validation_scope};
use crate::planet::view::{ViewBinding, ViewUniform};

pub(crate) const SHADER: &str = include_str!("../../shaders/preview/preview.wgsl");

/// Rayon apparent (pixels) à partir duquel l'astre est dessiné à sa taille ; en dessous, un repère de taille fixe.
pub(crate) const GHOST_MIN_RADIUS_PX: f64 = 6.0;
const KIND_LINE: f32 = 0.0;
const KIND_GHOST: f32 = 1.0;
const KIND_RETICLE: f32 = 2.0;
const INITIAL_CAPACITY: usize = 1_024;

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub(crate) struct Instance {
    p0: [f32; 4],
    p1: [f32; 4],
    rect: [f32; 4],
}

const ATTRIBUTES: [wgpu::VertexAttribute; 3] =
    wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4];

/// Tout ce dont dépend la géométrie à l'écran.
#[derive(Debug, Clone, PartialEq)]
struct Key {
    camera: UniversePos,
    orientation: DQuat,
    fov_y_rad: f64,
    size_px: [u32; 2],
    radius_scale: f64,
    /// En dernier : la comparaison de la ligne n'a lieu que si la vue est inchangée.
    draw: PreviewDraw,
}

pub(crate) struct PreviewRenderer {
    pipeline: wgpu::RenderPipeline,
    view: ViewBinding,
    /// Dernier uniforme de vue écrit : il ne change qu'avec le champ et la taille.
    view_written: Option<ViewUniform>,
    /// Créé au premier aperçu.
    buffer: Option<wgpu::Buffer>,
    capacity: usize,
    segments: Vec<Segment>,
    instances: Vec<Instance>,
    draw: Option<PreviewDraw>,
    key: Option<Key>,
    uploads: u64,
}

impl PreviewRenderer {
    pub(crate) fn new(gpu: &GpuContext, formats: &TargetFormats) -> PassResult<Self> {
        with_validation_scope(&gpu.device, || Self::build(gpu, formats))
    }

    fn build(gpu: &GpuContext, formats: &TargetFormats) -> Self {
        let device = &gpu.device;
        let view = ViewBinding::new(device, "preview-view");
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("preview"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("preview"),
            bind_group_layouts: &[Some(&view.layout)],
            immediate_size: 0,
        });
        let max = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Max,
        };
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("preview"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Instance>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &ATTRIBUTES,
                })],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                cull_mode: None,
                ..Default::default()
            },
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
                        color: max,
                        alpha: max,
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
            view_written: None,
            buffer: None,
            capacity: 0,
            segments: Vec::new(),
            instances: Vec::new(),
            draw: None,
            key: None,
            uploads: 0,
        }
    }

    /// Aperçu des images suivantes (copie : un compteur de référence, aucune allocation).
    pub(crate) fn set(&mut self, draw: Option<&PreviewDraw>) {
        self.draw = draw.cloned();
    }

    pub(crate) fn instance_count(&self) -> usize {
        self.instances.len()
    }

    /// Écritures du tampon d'instances depuis la création.
    pub(crate) fn uploads(&self) -> u64 {
        self.uploads
    }

    pub(crate) fn prepare(&mut self, gpu: &GpuContext, frame: &FrameInputs<'_>, size_px: [u32; 2]) {
        let Some(draw) = &self.draw else {
            self.instances.clear();
            self.key = None;
            return;
        };
        let camera = &frame.frame.camera;
        let key = Key {
            draw: draw.clone(),
            camera: camera.position,
            orientation: camera.orientation,
            fov_y_rad: camera.fov_y_rad,
            size_px,
            radius_scale: frame.frame.radius_scale,
        };
        if self.key.as_ref() == Some(&key) {
            return;
        }
        build_instances(&key, &mut self.segments, &mut self.instances);
        self.key = Some(key);
        if self.instances.is_empty() {
            return;
        }
        if self.instances.len() > self.capacity || self.buffer.is_none() {
            self.capacity = self
                .instances
                .len()
                .next_power_of_two()
                .max(INITIAL_CAPACITY);
            self.buffer = Some(gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("preview-instances"),
                size: (self.capacity * std::mem::size_of::<Instance>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }
        let uniform = ViewUniform::new(&frame.camera, size_px);
        if self.view_written != Some(uniform) {
            self.view.write(&gpu.queue, &uniform);
            self.view_written = Some(uniform);
        }
        if let Some(buffer) = &self.buffer {
            gpu.queue
                .write_buffer(buffer, 0, bytemuck::cast_slice(&self.instances));
            self.uploads += 1;
        }
    }

    pub(crate) fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        let Some(buffer) = self.buffer.as_ref().filter(|_| !self.instances.is_empty()) else {
            return;
        };
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.view.bind_group, &[]);
        pass.set_vertex_buffer(0, buffer.slice(..));
        pass.draw(0..4, 0..self.instances.len() as u32);
    }
}

/// Astre d'abord, puis le trait (le mélange « maximum » rend l'ordre indifférent).
fn build_instances(key: &Key, segments: &mut Vec<Segment>, out: &mut Vec<Instance>) {
    out.clear();
    let lens = Lens::new(key.orientation, key.fov_y_rad, key.size_px);
    let centre_m = UniversePos::delta_m(key.camera, key.draw.centre);
    let body_m = DVec3::from_array(key.draw.body_from_centre_m);
    out.extend(body_instance(
        &lens,
        lens.to_view * (centre_m + body_m),
        key.draw.body_radius_m,
        key.radius_scale,
    ));
    tessellate(
        &lens,
        centre_m,
        &key.draw.points_from_centre_m,
        key.draw.closed,
        body_m,
        segments,
    );
    out.extend(segments.iter().map(|s| Instance {
        p0: [
            s.a_px[0] as f32,
            s.a_px[1] as f32,
            s.b_px[0] as f32,
            s.b_px[1] as f32,
        ],
        p1: [
            s.depth[0] as f32,
            s.depth[1] as f32,
            s.dash_start_px as f32,
            KIND_LINE,
        ],
        rect: [0.0; 4],
    }));
}

/// Intervalle, en tangente, couvert sur un axe par une sphère vue sous le rayon angulaire `alpha` ; `None` : il
/// traverse le plan de la caméra (tout l'axe).
fn axis_tangents(across: f64, forward: f64, sin_alpha: f64) -> Option<[f64; 2]> {
    let flat = across.hypot(forward);
    if sin_alpha >= flat {
        return None;
    }
    let middle = across.atan2(forward);
    let half = (sin_alpha / flat).asin();
    let limit = std::f64::consts::FRAC_PI_2 - 1.0e-3;
    (middle.abs() + half < limit).then(|| [(middle - half).tan(), (middle + half).tan()])
}

/// L'astre à créer : sphère translucide à son rayon (affiché, EF-12), ou repère s'il est trop petit. `None` : derrière
/// la caméra, ou caméra à l'intérieur.
fn body_instance(lens: &Lens, v: DVec3, radius_m: f64, radius_scale: f64) -> Option<Instance> {
    let distance = v.length();
    if !(distance.is_finite() && radius_m.is_finite()) || distance <= f64::from(NEAR_M) {
        return None;
    }
    let radius = displayed_radius_m(radius_m.max(0.0), radius_scale, distance);
    if radius >= distance {
        return None;
    }
    let dir = v / distance;
    let sin_alpha = radius / distance;
    let pixel = 2.0 * lens.tan_y / lens.size_px[1];
    let radius_px = sin_alpha / (1.0 - sin_alpha * sin_alpha).sqrt() / pixel;
    if radius_px < GHOST_MIN_RADIUS_PX {
        if -v.z <= f64::from(NEAR_M) {
            return None;
        }
        let px = lens.to_px(v);
        let inside = (0..2).all(|i| (-32.0..lens.size_px[i] + 32.0).contains(&px[i]));
        return inside.then(|| Instance {
            p0: [px[0] as f32, px[1] as f32, 0.0, 0.0],
            p1: [(f64::from(NEAR_M) / -v.z) as f32, 0.0, 0.0, KIND_RETICLE],
            rect: [0.0; 4],
        });
    }
    let alpha = sin_alpha.asin();
    // Entièrement derrière le plan de la caméra.
    if (-dir.z).clamp(-1.0, 1.0).acos() - alpha > std::f64::consts::FRAC_PI_2 {
        return None;
    }
    let [w, h] = lens.size_px;
    let pad = 6.0;
    let x = axis_tangents(dir.x, -dir.z, sin_alpha)
        .map_or([0.0, w], |t| t.map(|t| (t / lens.tan_x * 0.5 + 0.5) * w));
    let y = axis_tangents(dir.y, -dir.z, sin_alpha).map_or([0.0, h], |t| {
        [t[1], t[0]].map(|t| (0.5 - t / lens.tan_y * 0.5) * h)
    });
    let rect = [
        (x[0] - pad).clamp(0.0, w),
        (y[0] - pad).clamp(0.0, h),
        (x[1] + pad).clamp(0.0, w),
        (y[1] + pad).clamp(0.0, h),
    ];
    if rect[0] >= rect[2] || rect[1] >= rect[3] {
        return None;
    }
    Some(Instance {
        p0: [dir.x as f32, dir.y as f32, dir.z as f32, alpha as f32],
        p1: [distance as f32, radius_px as f32, 0.0, KIND_GHOST],
        rect: rect.map(|v| v as f32),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lens() -> Lens {
        Lens::new(DQuat::IDENTITY, std::f64::consts::FRAC_PI_3, [1920, 1080])
    }

    fn kind(i: Option<Instance>) -> Option<f32> {
        i.map(|i| i.p1[3])
    }

    #[test]
    fn a_small_body_is_a_reticle_and_a_large_one_a_disc() {
        let at = DVec3::new(0.0, 0.0, -1.0e9);
        assert_eq!(
            kind(body_instance(&lens(), at, 1.0e3, 1.0)),
            Some(KIND_RETICLE)
        );
        assert_eq!(
            kind(body_instance(&lens(), at, 5.0e7, 1.0)),
            Some(KIND_GHOST)
        );
        // Échelle agrandie (EF-12) : le même petit astre devient un disque.
        assert_eq!(
            kind(body_instance(&lens(), at, 1.0e6, 20.0)),
            Some(KIND_GHOST)
        );
        // Derrière la caméra, ou caméra dans l'astre : rien.
        assert!(body_instance(&lens(), -at, 5.0e7, 1.0).is_none());
        assert!(body_instance(&lens(), -at, 1.0e3, 1.0).is_none());
        assert!(body_instance(&lens(), at, 2.0e9, 1.0).is_none());
    }

    #[test]
    fn the_rectangle_of_a_disc_covers_its_silhouette() {
        // Astre hors axe : des points de sa silhouette, projetés, tombent dans le rectangle.
        let v = DVec3::new(4.0, 2.0, -10.0);
        let radius = 2.0;
        let i = body_instance(&lens(), v, radius, 1.0).expect("visible");
        let dir = v.normalize();
        let side = dir.any_orthonormal_vector();
        let up = dir.cross(side);
        let sin = radius / v.length();
        let cos = (1.0 - sin * sin).sqrt();
        for k in 0..64 {
            let a = std::f64::consts::TAU * f64::from(k) / 64.0;
            let edge = dir * cos + (side * a.cos() + up * a.sin()) * sin;
            let px = lens().to_px(edge);
            let [x0, y0, x1, y1] = i.rect.map(f64::from);
            let inside = (x0..=x1).contains(&px[0].clamp(0.0, 1920.0))
                && (y0..=y1).contains(&px[1].clamp(0.0, 1080.0));
            assert!(inside, "{px:?} hors de {:?}", i.rect);
        }
    }

    #[test]
    fn the_preview_shader_is_valid_wgsl() {
        let module = naga::front::wgsl::parse_str(SHADER).expect("WGSL valide");
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .expect("module valide");
    }
}
