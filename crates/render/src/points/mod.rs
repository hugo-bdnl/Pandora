//! Masses-tests affichées comme des points (lot R1, EF-03). Dossier du lot ; shaders dans `shaders/points/`.
//!
//! Les positions viennent de `RenderFrame::points` (états de simulation, jamais modifiés ici). Le CPU les rend
//! relatives à la caméra (`UniversePos::to_camera_relative_f32`, soustraction entière puis f32) et les tourne dans le
//! repère vue ; le shader dessine un disque de ~2 px par point. Les points derrière la caméra sont écartés côté CPU.
//! Un tampon unique d'instances, un seul appel de dessin pour tous les points.

use bytemuck::{Pod, Zeroable};
use pandora_coords::UniversePos;

use crate::depth::DEPTH_COMPARE;
use crate::device::{DEPTH_FORMAT, GpuContext};
use crate::pass::{FrameInputs, PassResult, TargetFormats, with_validation_scope};
use crate::planet::view::{ViewBinding, ViewUniform};

const SHADER: &str = include_str!("../../shaders/points/points.wgsl");
const INITIAL_CAPACITY: usize = 1024;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PointInstance {
    position: [f32; 4],
}

const ATTRIBUTES: [wgpu::VertexAttribute; 1] = wgpu::vertex_attr_array![0 => Float32x4];

pub struct PointsRenderer {
    pipeline: wgpu::RenderPipeline,
    view: ViewBinding,
    buffer: wgpu::Buffer,
    capacity: usize,
    instances: Vec<PointInstance>,
}

impl PointsRenderer {
    pub fn new(gpu: &GpuContext, formats: &TargetFormats) -> PassResult<Self> {
        with_validation_scope(&gpu.device, || Self::build(gpu, formats))
    }

    fn build(gpu: &GpuContext, formats: &TargetFormats) -> Self {
        let device = &gpu.device;
        let view = ViewBinding::new(device, "points-view");
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("points"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("points"),
            bind_group_layouts: &[Some(&view.layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("points"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<PointInstance>() as u64,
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
                    // Pré-multiplié : le fragment renvoie (luminance x couverture, couverture).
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
            buffer: Self::make_buffer(device, INITIAL_CAPACITY),
            capacity: INITIAL_CAPACITY,
            instances: Vec::new(),
        }
    }

    fn make_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("points-instances"),
            size: (capacity * std::mem::size_of::<PointInstance>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    /// Points retenus cette frame (devant la caméra).
    pub fn visible_count(&self) -> usize {
        self.instances.len()
    }

    pub fn prepare(&mut self, gpu: &GpuContext, frame: &FrameInputs<'_>, size_px: [u32; 2]) {
        let f = frame.frame;
        let view = frame.camera.view;
        self.instances.clear();
        self.instances.extend(f.points.iter().filter_map(|&p| {
            view_space(p, f.camera.position, &view).map(|v| PointInstance {
                position: [v.x, v.y, v.z, 0.0],
            })
        }));
        if self.instances.len() > self.capacity {
            self.capacity = self.instances.len().next_power_of_two();
            self.buffer = Self::make_buffer(&gpu.device, self.capacity);
        }
        self.view
            .write(&gpu.queue, &ViewUniform::new(&frame.camera, size_px));
        if !self.instances.is_empty() {
            gpu.queue
                .write_buffer(&self.buffer, 0, bytemuck::cast_slice(&self.instances));
        }
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if self.instances.is_empty() {
            return;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.view.bind_group, &[]);
        pass.set_vertex_buffer(0, self.buffer.slice(..));
        pass.draw(0..4, 0..self.instances.len() as u32);
    }
}

/// Position d'un point dans le repère vue (m, f32), `None` s'il est derrière la caméra ou dans son plan proche.
pub fn view_space(
    point: UniversePos,
    camera: UniversePos,
    view: &glam::Mat4,
) -> Option<glam::Vec3> {
    let relative = point.to_camera_relative_f32(camera);
    let v = view.transform_vector3(relative);
    (-v.z > crate::depth::NEAR_M).then_some(v)
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{DQuat, DVec3, Mat4};

    fn pos(x: f64, y: f64, z: f64) -> UniversePos {
        UniversePos::try_from_meters(DVec3::new(x, y, z)).expect("finie")
    }

    #[test]
    fn instance_is_16_bytes() {
        assert_eq!(std::mem::size_of::<PointInstance>(), 16);
    }

    #[test]
    fn points_behind_the_camera_are_dropped() {
        let view = Mat4::IDENTITY; // la caméra regarde vers -Z
        assert!(view_space(pos(0.0, 0.0, -10.0), UniversePos::ORIGIN, &view).is_some());
        assert!(view_space(pos(0.0, 0.0, 10.0), UniversePos::ORIGIN, &view).is_none());
        assert!(view_space(pos(0.0, 0.0, -0.01), UniversePos::ORIGIN, &view).is_none());
    }

    #[test]
    fn view_space_is_relative_to_the_camera_and_rotated() {
        // Caméra en (1e15, 0, 0), regard vers +X : un point à 5 m devant elle est à 5 m devant (-Z en repère vue).
        let camera = pos(1.0e15, 0.0, 0.0);
        let orientation = DQuat::from_rotation_y(-std::f64::consts::FRAC_PI_2);
        let view = crate::depth::view_matrix(orientation);
        let v = view_space(pos(1.0e15 + 8.0, 0.0, 0.0), camera, &view).expect("devant");
        assert!(v.x.abs() < 1.0e-3 && v.y.abs() < 1.0e-3, "{v:?}");
        assert!((v.z + 8.0).abs() < 1.0e-3, "{v:?}");
    }

    #[test]
    fn the_points_shader_is_valid_wgsl() {
        let module = naga::front::wgsl::parse_str(SHADER).expect("WGSL valide");
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .expect("module valide");
    }
}
