//! Passe `atmosphere` : copie la cible HDR, puis la recompose avec l'atmosphère (scène * T + L) en lisant la
//! profondeur (voir `composite.part.wgsl`). Elle ne modifie que la cible HDR.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use super::luts::{
    AtmosphereResources, bgl_entry, filtering_sampler, texture_2d, texture_3d, uniform_buffer,
};
use super::shaders;
use crate::device::GpuContext;
use crate::pass::{FrameInputs, FrameTargets, RenderPass, TargetFormats};

pub struct AtmospherePass {
    resources: Arc<AtmosphereResources>,
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    hdr_copy: Option<(wgpu::Texture, wgpu::TextureView)>,
}

impl AtmospherePass {
    pub fn new(
        device: &wgpu::Device,
        resources: Arc<AtmosphereResources>,
        formats: &TargetFormats,
    ) -> Self {
        let fragment = wgpu::ShaderStages::FRAGMENT;
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("atmosphere"),
            entries: &[
                bgl_entry(0, fragment, uniform_buffer()),
                bgl_entry(1, fragment, texture_2d(true)),
                bgl_entry(2, fragment, texture_2d(true)),
                bgl_entry(3, fragment, texture_2d(true)),
                bgl_entry(4, fragment, texture_3d()),
                bgl_entry(5, fragment, texture_3d()),
                bgl_entry(6, fragment, texture_2d(false)),
                bgl_entry(
                    7,
                    fragment,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
                bgl_entry(8, fragment, filtering_sampler()),
            ],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("atmosphere"),
            source: wgpu::ShaderSource::Wgsl(
                shaders::assemble(&resources.params, shaders::COMPOSITE).into(),
            ),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("atmosphere"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("atmosphere"),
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
                    format: formats.hdr,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        Self {
            resources,
            pipeline,
            layout,
            hdr_copy: None,
        }
    }
}

impl RenderPass for AtmospherePass {
    fn name(&self) -> &'static str {
        super::PASS_NAME
    }

    fn resize(&mut self, gpu: &GpuContext, size: [u32; 2], formats: &TargetFormats) {
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("hdr_copy"),
            size: wgpu::Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: formats.hdr,
            usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        self.hdr_copy = Some((texture, view));
    }

    fn record(
        &mut self,
        gpu: &GpuContext,
        _frame: &FrameInputs<'_>,
        targets: &FrameTargets<'_>,
        encoder: &mut wgpu::CommandEncoder,
    ) {
        if !self.resources.enabled.load(Ordering::Relaxed) {
            return;
        }
        let Some((copy, copy_view)) = &self.hdr_copy else {
            return;
        };
        encoder.copy_texture_to_texture(
            targets.hdr_texture.as_image_copy(),
            copy.as_image_copy(),
            wgpu::Extent3d {
                width: targets.size[0],
                height: targets.size[1],
                depth_or_array_layers: 1,
            },
        );
        let r = &self.resources;
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("atmosphere"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: r.frame_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&r.transmittance_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&r.multiscat_view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&r.skyview_view),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&r.aerial_inscatter_view),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::TextureView(&r.aerial_transmittance_view),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: wgpu::BindingResource::TextureView(copy_view),
                },
                wgpu::BindGroupEntry {
                    binding: 7,
                    resource: wgpu::BindingResource::TextureView(targets.depth_view),
                },
                wgpu::BindGroupEntry {
                    binding: 8,
                    resource: wgpu::BindingResource::Sampler(&r.sampler),
                },
            ],
        });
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
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
    }
}
