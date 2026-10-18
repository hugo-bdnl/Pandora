//! Géométrie de test des scénarios (cubes, quads) : positions hiérarchiques, rendu relatif caméra, reverse-Z.
//!
//! `GeometryRenderer` dessine une liste de `TestObject` dans n'importe quelle cible (cible HDR du graphe, ou cible
//! hors écran pour les mesures `jitter` / `zfight`). Toutes les translations sont calculées en f64 côté CPU puis
//! envoyées en f32 relatives à la caméra (F3).

use bytemuck::{Pod, Zeroable};
use glam::{Mat3, Mat4, Quat, Vec3};
use pandora_coords::UniversePos;

use crate::depth::{CLEAR_DEPTH, DEPTH_COMPARE};
use crate::device::{DEPTH_FORMAT, GpuContext};
use crate::pass::{CameraInput, PassError, PassResult, with_validation_scope};

const SHADER: &str = include_str!("../shaders/geometry/geometry.wgsl");
const INSTANCE_BYTES: u64 = 96;
const LIGHT_DIR: Vec3 = Vec3::new(0.37, 0.74, 0.56);
/// Format de la cible hors écran des mesures.
pub const OFFSCREEN_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// Maillage disponible.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeshKind {
    /// Cube unité centré (côté 1).
    Cube,
    /// Carré unité centré dans le plan XY, normale +Z.
    Quad,
}

/// Objet de test.
#[derive(Debug, Clone, Copy)]
pub struct TestObject {
    pub mesh: MeshKind,
    pub position: UniversePos,
    pub rotation: Quat,
    /// Dimensions en mètres.
    pub scale: Vec3,
    pub color: [f32; 3],
    /// Ombrage lambertien (cubes) ou couleur unie (quads de mesure).
    pub shaded: bool,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct CameraUniform {
    view_proj: [[f32; 4]; 4],
    light_dir: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct InstanceUniform {
    model: [[f32; 4]; 4],
    color: [f32; 4],
    shade: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Vertex {
    position: [f32; 3],
    normal: [f32; 3],
}

struct MeshRange {
    first_index: u32,
    index_count: u32,
}

fn build_meshes() -> (Vec<Vertex>, Vec<u32>, MeshRange, MeshRange) {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    let faces: [(Vec3, Vec3, Vec3); 6] = [
        (Vec3::X, Vec3::Y, Vec3::Z),
        (Vec3::NEG_X, Vec3::Z, Vec3::Y),
        (Vec3::Y, Vec3::Z, Vec3::X),
        (Vec3::NEG_Y, Vec3::X, Vec3::Z),
        (Vec3::Z, Vec3::X, Vec3::Y),
        (Vec3::NEG_Z, Vec3::Y, Vec3::X),
    ];
    for (normal, u, v) in faces {
        let base = vertices.len() as u32;
        for (su, sv) in [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] {
            let p = normal * 0.5 + u * su + v * sv;
            vertices.push(Vertex {
                position: p.to_array(),
                normal: normal.to_array(),
            });
        }
        // Enroulement anti-horaire vu de l'extérieur : (u, v, normal) est main droite pour chaque face.
        indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    let cube = MeshRange {
        first_index: 0,
        index_count: indices.len() as u32,
    };
    let base = vertices.len() as u32;
    for (x, y) in [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] {
        vertices.push(Vertex {
            position: [x, y, 0.0],
            normal: [0.0, 0.0, 1.0],
        });
    }
    let first = indices.len() as u32;
    indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    let quad = MeshRange {
        first_index: first,
        index_count: 6,
    };
    (vertices, indices, cube, quad)
}

fn align_up(value: u64, alignment: u64) -> u64 {
    value.div_ceil(alignment) * alignment
}

pub struct GeometryRenderer {
    pipeline: wgpu::RenderPipeline,
    camera_buffer: wgpu::Buffer,
    camera_bind_group: wgpu::BindGroup,
    instance_layout: wgpu::BindGroupLayout,
    instance_buffer: wgpu::Buffer,
    instance_bind_group: wgpu::BindGroup,
    capacity: usize,
    stride: u64,
    vertex_buffer: wgpu::Buffer,
    index_buffer: wgpu::Buffer,
    cube: MeshRange,
    quad: MeshRange,
    scratch: Vec<u8>,
    prepared: Vec<MeshKind>,
}

impl GeometryRenderer {
    pub fn new(gpu: &GpuContext, color_format: wgpu::TextureFormat) -> PassResult<Self> {
        with_validation_scope(&gpu.device, || Self::build(gpu, color_format))?
    }

    fn build(gpu: &GpuContext, color_format: wgpu::TextureFormat) -> PassResult<Self> {
        let device = &gpu.device;
        let stride = align_up(
            INSTANCE_BYTES,
            u64::from(device.limits().min_uniform_buffer_offset_alignment),
        );
        let uniform_entry = |dynamic: bool, size: u64| wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: dynamic,
                min_binding_size: wgpu::BufferSize::new(size),
            },
            count: None,
        };
        let camera_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("geometry-camera"),
            entries: &[uniform_entry(
                false,
                std::mem::size_of::<CameraUniform>() as u64,
            )],
        });
        let instance_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("geometry-instance"),
            entries: &[uniform_entry(true, INSTANCE_BYTES)],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("geometry"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("geometry"),
            bind_group_layouts: &[Some(&camera_layout), Some(&instance_layout)],
            immediate_size: 0,
        });
        let attributes = [
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x3,
                offset: 0,
                shader_location: 0,
            },
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x3,
                offset: 12,
                shader_location: 1,
            },
        ];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("geometry"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &attributes,
                })],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                front_face: wgpu::FrontFace::Ccw,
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
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: color_format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });

        let camera_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("geometry-camera"),
            size: std::mem::size_of::<CameraUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let camera_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("geometry-camera"),
            layout: &camera_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: camera_buffer.as_entire_binding(),
            }],
        });
        let (vertices, indices, cube, quad) = build_meshes();
        let make = |label: &str, bytes: &[u8], usage: wgpu::BufferUsages| {
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: bytes.len() as u64,
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            gpu.queue.write_buffer(&buffer, 0, bytes);
            buffer
        };
        let vertex_buffer = make(
            "geometry-vertices",
            bytemuck::cast_slice(&vertices),
            wgpu::BufferUsages::VERTEX,
        );
        let index_buffer = make(
            "geometry-indices",
            bytemuck::cast_slice(&indices),
            wgpu::BufferUsages::INDEX,
        );
        let capacity = 16;
        let (instance_buffer, instance_bind_group) =
            Self::make_instances(device, &instance_layout, capacity, stride);
        Ok(Self {
            pipeline,
            camera_buffer,
            camera_bind_group,
            instance_layout,
            instance_buffer,
            instance_bind_group,
            capacity,
            stride,
            vertex_buffer,
            index_buffer,
            cube,
            quad,
            scratch: Vec::new(),
            prepared: Vec::new(),
        })
    }

    fn make_instances(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        capacity: usize,
        stride: u64,
    ) -> (wgpu::Buffer, wgpu::BindGroup) {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("geometry-instances"),
            size: capacity as u64 * stride,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("geometry-instances"),
            layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &buffer,
                    offset: 0,
                    size: wgpu::BufferSize::new(INSTANCE_BYTES),
                }),
            }],
        });
        (buffer, bind_group)
    }

    /// Calcule les translations relatives caméra (f64 puis f32) et envoie les uniformes. À appeler avant `draw`.
    pub fn prepare(&mut self, gpu: &GpuContext, camera: &CameraInput, objects: &[TestObject]) {
        if objects.len() > self.capacity {
            self.capacity = objects.len().next_power_of_two();
            let (buffer, bind_group) = Self::make_instances(
                &gpu.device,
                &self.instance_layout,
                self.capacity,
                self.stride,
            );
            self.instance_buffer = buffer;
            self.instance_bind_group = bind_group;
        }
        let camera_uniform = CameraUniform {
            view_proj: camera.view_proj.to_cols_array_2d(),
            light_dir: LIGHT_DIR.normalize().extend(0.0).to_array(),
        };
        gpu.queue
            .write_buffer(&self.camera_buffer, 0, bytemuck::bytes_of(&camera_uniform));

        let stride = self.stride as usize;
        self.scratch.clear();
        self.scratch.resize(objects.len() * stride, 0);
        self.prepared.clear();
        for (index, object) in objects.iter().enumerate() {
            let relative = object.position.to_camera_relative_f32(camera.position);
            let linear = Mat3::from_quat(object.rotation) * Mat3::from_diagonal(object.scale);
            let model = Mat4::from_cols(
                linear.x_axis.extend(0.0),
                linear.y_axis.extend(0.0),
                linear.z_axis.extend(0.0),
                relative.extend(1.0),
            );
            let uniform = InstanceUniform {
                model: model.to_cols_array_2d(),
                color: [object.color[0], object.color[1], object.color[2], 1.0],
                shade: [f32::from(u8::from(object.shaded)), 0.0, 0.0, 0.0],
            };
            let at = index * stride;
            self.scratch[at..at + INSTANCE_BYTES as usize]
                .copy_from_slice(bytemuck::bytes_of(&uniform));
            self.prepared.push(object.mesh);
        }
        if !self.scratch.is_empty() {
            gpu.queue
                .write_buffer(&self.instance_buffer, 0, &self.scratch);
        }
    }

    /// Enregistre un appel de dessin par objet préparé.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if self.prepared.is_empty() {
            return;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.camera_bind_group, &[]);
        pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
        pass.set_index_buffer(self.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
        for (index, mesh) in self.prepared.iter().enumerate() {
            let range = match mesh {
                MeshKind::Cube => &self.cube,
                MeshKind::Quad => &self.quad,
            };
            let offset = (index as u64 * self.stride) as u32;
            pass.set_bind_group(1, &self.instance_bind_group, &[offset]);
            pass.draw_indexed(
                range.first_index..range.first_index + range.index_count,
                0,
                0..1,
            );
        }
    }
}

/// Cible hors écran (RGBA8 + profondeur reverse-Z) avec relecture CPU, pour les mesures `jitter` et `zfight`.
pub struct OffscreenTarget {
    size: [u32; 2],
    color: wgpu::Texture,
    color_view: wgpu::TextureView,
    _depth: wgpu::Texture,
    depth_view: wgpu::TextureView,
    readback: wgpu::Buffer,
    padded_row_bytes: u32,
}

impl OffscreenTarget {
    pub fn new(device: &wgpu::Device, size: [u32; 2]) -> Self {
        let extent = wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        };
        let make = |label: &str, format, usage| {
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
        let color = make(
            "offscreen-color",
            OFFSCREEN_FORMAT,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        );
        let depth = make(
            "offscreen-depth",
            DEPTH_FORMAT,
            wgpu::TextureUsages::RENDER_ATTACHMENT,
        );
        let padded_row_bytes = align_up(u64::from(size[0]) * 4, 256) as u32;
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("offscreen-readback"),
            size: u64::from(padded_row_bytes) * u64::from(size[1]),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            size,
            color_view: color.create_view(&wgpu::TextureViewDescriptor::default()),
            color,
            depth_view: depth.create_view(&wgpu::TextureViewDescriptor::default()),
            _depth: depth,
            readback,
            padded_row_bytes,
        }
    }

    pub fn size(&self) -> [u32; 2] {
        self.size
    }

    /// Dessine `objects` (fond `clear`) puis relit l'image : RGBA8, lignes contiguës, `taille.x * taille.y * 4` octets.
    pub fn render_and_read(
        &self,
        gpu: &GpuContext,
        renderer: &mut GeometryRenderer,
        camera: &CameraInput,
        objects: &[TestObject],
        clear: wgpu::Color,
    ) -> Result<Vec<u8>, PassError> {
        renderer.prepare(gpu, camera, objects);
        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("offscreen"),
            });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("offscreen"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.color_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(clear),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(CLEAR_DEPTH),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            renderer.draw(&mut pass);
        }
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &self.color,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &self.readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(self.padded_row_bytes),
                    rows_per_image: Some(self.size[1]),
                },
            },
            wgpu::Extent3d {
                width: self.size[0],
                height: self.size[1],
                depth_or_array_layers: 1,
            },
        );
        let submission = gpu.queue.submit([encoder.finish()]);
        let (sender, receiver) = std::sync::mpsc::channel();
        self.readback
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                let _ = sender.send(result);
            });
        gpu.device
            .poll(wgpu::PollType::Wait {
                submission_index: Some(submission),
                timeout: Some(crate::device::GPU_WAIT_TIMEOUT),
            })
            .map_err(|e| PassError(format!("attente GPU : {e}")))?;
        receiver
            .recv()
            .map_err(|e| PassError(format!("relecture : {e}")))?
            .map_err(|e| PassError(format!("mappage : {e}")))?;
        let row = self.size[0] as usize * 4;
        let mut pixels = Vec::with_capacity(row * self.size[1] as usize);
        {
            let mapped = self
                .readback
                .slice(..)
                .get_mapped_range()
                .map_err(|e| PassError(format!("plage mappée : {e}")))?;
            for y in 0..self.size[1] as usize {
                let start = y * self.padded_row_bytes as usize;
                pixels.extend_from_slice(&mapped[start..start + row]);
            }
        }
        self.readback.unmap();
        Ok(pixels)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_is_declared() {}

    #[test]
    fn meshes_are_consistent() {
        let (vertices, indices, cube, quad) = super::build_meshes();
        assert_eq!(cube.index_count, 36);
        assert_eq!(quad.index_count, 6);
        assert_eq!(vertices.len(), 28);
        assert!(indices.iter().all(|&i| (i as usize) < vertices.len()));
    }
}
