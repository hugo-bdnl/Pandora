//! Tonemapping (lot G3) : HDR RGBA16F vers la swapchain (format non sRGB : OETF sRGB appliquée dans le shader), ACES
//! (approximation de Narkowicz 2015), exposition fixe. Entrée `targets.hdr_view`, sortie `targets.swapchain_view`.
//! Seuls les fichiers de ce sous-dossier changent ; `lib.rs` est gelé.

use bytemuck::{Pod, Zeroable};

use crate::device::GpuContext;
use crate::pass::{
    FrameInputs, FrameTargets, PassResult, RenderPass, TargetFormats, with_validation_scope,
};

/// Nom de l'emplacement dans le graphe de frame.
pub const PASS_NAME: &str = "tonemap";

/// Exposition fixe appliquée à la luminance de la scène (une surface blanche lambertienne éclairée à 1 UA au
/// zénith vaut 1,0). Pas d'adaptation automatique : la mesure doit être reproductible.
pub const EXPOSURE: f32 = 1.0;

const SHADER: &str = include_str!("../../shaders/tonemap/tonemap.wgsl");

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Params {
    exposure: f32,
    pad: [f32; 3],
}

pub struct TonemapPass {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    params: wgpu::Buffer,
}

/// Construit la passe de tonemapping.
pub fn create(gpu: &GpuContext, formats: &TargetFormats) -> PassResult<TonemapPass> {
    with_validation_scope(&gpu.device, || TonemapPass::build(gpu, formats))
}

impl TonemapPass {
    fn build(gpu: &GpuContext, formats: &TargetFormats) -> Self {
        let device = &gpu.device;
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("tonemap"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("tonemap"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("tonemap"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("tonemap"),
            layout: Some(&pipeline_layout),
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
                    format: formats.swapchain,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("tonemap_params"),
            size: std::mem::size_of::<Params>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        gpu.queue.write_buffer(
            &params,
            0,
            bytemuck::bytes_of(&Params {
                exposure: EXPOSURE,
                pad: [0.0; 3],
            }),
        );
        Self {
            pipeline,
            layout,
            params,
        }
    }
}

impl RenderPass for TonemapPass {
    fn name(&self) -> &'static str {
        PASS_NAME
    }

    fn record(
        &mut self,
        gpu: &GpuContext,
        _frame: &FrameInputs<'_>,
        targets: &FrameTargets<'_>,
        encoder: &mut wgpu::CommandEncoder,
    ) {
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("tonemap"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(targets.hdr_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: self.params.as_entire_binding(),
                },
            ],
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("tonemap"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: targets.swapchain_view,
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
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
    }
}

#[cfg(test)]
mod tests {
    /// Test vide : le module est déclaré et compile (squelette L0).
    #[test]
    fn module_is_declared() {}

    #[test]
    fn exposure_is_fixed_at_one() {
        assert_eq!(super::EXPOSURE, 1.0);
    }
}
