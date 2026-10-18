//! Passe `atmosphere_lut` : écrit le tampon de frame (caméra, Soleil) puis recalcule les LUT dépendant de la caméra
//! (sky-view et perspective aérienne). Les LUT statiques sont calculées à la création (`luts.rs`).

use std::sync::Arc;
use std::sync::atomic::Ordering;

use super::frame::frame_uniform;
use super::luts::{
    AtmosphereResources, bgl_entry, compute_pipeline, filtering_sampler, storage, texture_2d,
    uniform_buffer,
};
use super::shaders;
use crate::device::GpuContext;
use crate::pass::{FrameInputs, FrameTargets, RenderPass, TargetFormats};

pub struct AtmosphereLutPass {
    resources: Arc<AtmosphereResources>,
    skyview_pipeline: wgpu::ComputePipeline,
    skyview_group: wgpu::BindGroup,
    aerial_pipeline: wgpu::ComputePipeline,
    aerial_group: wgpu::BindGroup,
    size: [u32; 2],
}

impl AtmosphereLutPass {
    pub fn new(device: &wgpu::Device, resources: Arc<AtmosphereResources>) -> Self {
        let compute = wgpu::ShaderStages::COMPUTE;
        let storage_2d = storage(wgpu::TextureViewDimension::D2);
        let storage_3d = storage(wgpu::TextureViewDimension::D3);

        let sky_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("skyview"),
            entries: &[
                bgl_entry(0, compute, uniform_buffer()),
                bgl_entry(1, compute, texture_2d(true)),
                bgl_entry(2, compute, texture_2d(true)),
                bgl_entry(3, compute, filtering_sampler()),
                bgl_entry(4, compute, storage_2d),
            ],
        });
        let skyview_pipeline = compute_pipeline(
            device,
            "skyview",
            &shaders::assemble(&resources.params, shaders::SKYVIEW),
            &sky_layout,
        );
        let skyview_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("skyview"),
            layout: &sky_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: resources.frame_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&resources.transmittance_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&resources.multiscat_view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&resources.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&resources.skyview_view),
                },
            ],
        });

        let aerial_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("aerial"),
            entries: &[
                bgl_entry(0, compute, uniform_buffer()),
                bgl_entry(1, compute, texture_2d(true)),
                bgl_entry(2, compute, texture_2d(true)),
                bgl_entry(3, compute, filtering_sampler()),
                bgl_entry(4, compute, storage_3d),
                bgl_entry(5, compute, storage_3d),
            ],
        });
        let aerial_pipeline = compute_pipeline(
            device,
            "aerial",
            &shaders::assemble(&resources.params, shaders::AERIAL),
            &aerial_layout,
        );
        let aerial_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("aerial"),
            layout: &aerial_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: resources.frame_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&resources.transmittance_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&resources.multiscat_view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&resources.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&resources.aerial_inscatter_view),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::TextureView(
                        &resources.aerial_transmittance_view,
                    ),
                },
            ],
        });
        Self {
            resources,
            skyview_pipeline,
            skyview_group,
            aerial_pipeline,
            aerial_group,
            size: [1, 1],
        }
    }
}

impl RenderPass for AtmosphereLutPass {
    fn name(&self) -> &'static str {
        super::LUT_PASS_NAME
    }

    fn resize(&mut self, _gpu: &GpuContext, size: [u32; 2], _formats: &TargetFormats) {
        self.size = size;
    }

    fn prepare(&mut self, gpu: &GpuContext, frame: &FrameInputs<'_>) {
        let uniform = frame_uniform(frame, self.size);
        self.resources
            .enabled
            .store(uniform.atmosphere_enabled(), Ordering::Relaxed);
        gpu.queue.write_buffer(
            &self.resources.frame_buffer,
            0,
            bytemuck::bytes_of(&uniform),
        );
    }

    fn record(
        &mut self,
        _gpu: &GpuContext,
        _frame: &FrameInputs<'_>,
        _targets: &FrameTargets<'_>,
        encoder: &mut wgpu::CommandEncoder,
    ) {
        if !self.resources.enabled.load(Ordering::Relaxed) {
            return;
        }
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("atmosphere_lut"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&self.skyview_pipeline);
        pass.set_bind_group(0, &self.skyview_group, &[]);
        pass.dispatch_workgroups(24, 14, 1);
        pass.set_pipeline(&self.aerial_pipeline);
        pass.set_bind_group(0, &self.aerial_group, &[]);
        pass.dispatch_workgroups(8, 8, 8);
    }
}
