//! Textures et pipelines de calcul des LUT d'atmosphère (Hillaire 2020).
//!
//! Statiques (calculées une fois à la création, ne dépendent que des paramètres de l'atmosphère) : transmittance
//! (256 x 64), diffusion multiple (32 x 32), éclairement du ciel au sol (64 x 1). Dynamiques (recalculées à chaque
//! frame par la passe `atmosphere_lut`, elles dépendent de la caméra et du Soleil) : sky-view (192 x 108) et
//! perspective aérienne (32 x 32 x 32, diffusion et transmittance RGB).

use std::sync::atomic::AtomicBool;

use super::frame::FrameUniform;
use super::params::{AERIAL_SLICES, AtmosphereParams};
use super::shaders;

pub const LUT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
pub const TRANSMITTANCE_SIZE: [u32; 2] = [256, 64];
pub const MULTISCAT_SIZE: [u32; 2] = [32, 32];
pub const IRRADIANCE_SIZE: u32 = 64;
pub const SKYVIEW_SIZE: [u32; 2] = [192, 108];

/// Ressources partagées entre `atmosphere_lut`, `planets` et `atmosphere`.
pub struct AtmosphereResources {
    pub params: AtmosphereParams,
    pub frame_buffer: wgpu::Buffer,
    pub transmittance_view: wgpu::TextureView,
    pub multiscat_view: wgpu::TextureView,
    pub irradiance_view: wgpu::TextureView,
    pub skyview_view: wgpu::TextureView,
    pub aerial_inscatter_view: wgpu::TextureView,
    pub aerial_transmittance_view: wgpu::TextureView,
    pub sampler: wgpu::Sampler,
    /// Écrit par `atmosphere_lut::prepare`, lu par les deux autres passes.
    pub enabled: AtomicBool,
    // Les textures doivent vivre autant que leurs vues.
    _textures: Vec<wgpu::Texture>,
}

pub fn bgl_entry(
    binding: u32,
    visibility: wgpu::ShaderStages,
    ty: wgpu::BindingType,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty,
        count: None,
    }
}

pub fn texture_2d(filterable: bool) -> wgpu::BindingType {
    wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable },
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: false,
    }
}

pub fn texture_3d() -> wgpu::BindingType {
    wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: true },
        view_dimension: wgpu::TextureViewDimension::D3,
        multisampled: false,
    }
}

pub fn storage(dimension: wgpu::TextureViewDimension) -> wgpu::BindingType {
    wgpu::BindingType::StorageTexture {
        access: wgpu::StorageTextureAccess::WriteOnly,
        format: LUT_FORMAT,
        view_dimension: dimension,
    }
}

pub fn uniform_buffer() -> wgpu::BindingType {
    wgpu::BindingType::Buffer {
        ty: wgpu::BufferBindingType::Uniform,
        has_dynamic_offset: false,
        min_binding_size: None,
    }
}

pub fn filtering_sampler() -> wgpu::BindingType {
    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)
}

fn make_texture(
    device: &wgpu::Device,
    label: &str,
    size: wgpu::Extent3d,
    dimension: wgpu::TextureDimension,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension,
        format: LUT_FORMAT,
        usage: wgpu::TextureUsages::STORAGE_BINDING
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}

fn extent_2d(size: [u32; 2]) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width: size[0],
        height: size[1],
        depth_or_array_layers: 1,
    }
}

pub fn compute_pipeline(
    device: &wgpu::Device,
    label: &str,
    source: &str,
    layout: &wgpu::BindGroupLayout,
) -> wgpu::ComputePipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: &[Some(layout)],
        immediate_size: 0,
    });
    device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some(label),
        layout: Some(&pipeline_layout),
        module: &module,
        entry_point: Some("main"),
        compilation_options: wgpu::PipelineCompilationOptions::default(),
        cache: None,
    })
}

impl AtmosphereResources {
    /// Texture de la LUT de transmittance (relecture par les tests).
    pub fn transmittance_texture(&self) -> &wgpu::Texture {
        &self._textures[0]
    }

    /// Crée les textures et calcule les LUT statiques (une soumission).
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, params: AtmosphereParams) -> Self {
        let tex = |label, size, dimension| make_texture(device, label, size, dimension);
        let transmittance = tex(
            "transmittance_lut",
            extent_2d(TRANSMITTANCE_SIZE),
            wgpu::TextureDimension::D2,
        );
        let multiscat = tex(
            "multiscat_lut",
            extent_2d(MULTISCAT_SIZE),
            wgpu::TextureDimension::D2,
        );
        let irradiance = tex(
            "irradiance_lut",
            extent_2d([IRRADIANCE_SIZE, 1]),
            wgpu::TextureDimension::D2,
        );
        let skyview = tex(
            "skyview_lut",
            extent_2d(SKYVIEW_SIZE),
            wgpu::TextureDimension::D2,
        );
        let aerial_extent = wgpu::Extent3d {
            width: AERIAL_SLICES,
            height: AERIAL_SLICES,
            depth_or_array_layers: AERIAL_SLICES,
        };
        let aerial_inscatter = tex(
            "aerial_inscatter",
            aerial_extent,
            wgpu::TextureDimension::D3,
        );
        let aerial_transmittance = tex(
            "aerial_transmittance",
            aerial_extent,
            wgpu::TextureDimension::D3,
        );
        let view = |t: &wgpu::Texture| t.create_view(&wgpu::TextureViewDescriptor::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("atmosphere_lut"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });
        let frame_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("atmosphere_frame"),
            size: std::mem::size_of::<FrameUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let resources = Self {
            params,
            frame_buffer,
            transmittance_view: view(&transmittance),
            multiscat_view: view(&multiscat),
            irradiance_view: view(&irradiance),
            skyview_view: view(&skyview),
            aerial_inscatter_view: view(&aerial_inscatter),
            aerial_transmittance_view: view(&aerial_transmittance),
            sampler,
            enabled: AtomicBool::new(false),
            _textures: vec![
                transmittance,
                multiscat,
                irradiance,
                skyview,
                aerial_inscatter,
                aerial_transmittance,
            ],
        };
        resources.generate_static(device, queue);
        resources
    }

    /// Transmittance, puis diffusion multiple, puis éclairement du ciel (chacun lit les précédents).
    fn generate_static(&self, device: &wgpu::Device, queue: &wgpu::Queue) {
        let compute = wgpu::ShaderStages::COMPUTE;
        let storage_2d = storage(wgpu::TextureViewDimension::D2);

        let layout_t = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("transmittance_gen"),
            entries: &[bgl_entry(0, compute, storage_2d)],
        });
        let pipeline_t = compute_pipeline(
            device,
            "transmittance_gen",
            &shaders::assemble(&self.params, shaders::TRANSMITTANCE),
            &layout_t,
        );
        let group_t = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("transmittance_gen"),
            layout: &layout_t,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&self.transmittance_view),
            }],
        });

        let layout_m = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("multiscat_gen"),
            entries: &[
                bgl_entry(0, compute, texture_2d(true)),
                bgl_entry(1, compute, filtering_sampler()),
                bgl_entry(2, compute, storage_2d),
            ],
        });
        let pipeline_m = compute_pipeline(
            device,
            "multiscat_gen",
            &shaders::assemble(&self.params, shaders::MULTISCAT),
            &layout_m,
        );
        let group_m = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("multiscat_gen"),
            layout: &layout_m,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&self.transmittance_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&self.multiscat_view),
                },
            ],
        });

        let layout_i = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("irradiance_gen"),
            entries: &[
                bgl_entry(0, compute, texture_2d(true)),
                bgl_entry(1, compute, texture_2d(true)),
                bgl_entry(2, compute, filtering_sampler()),
                bgl_entry(3, compute, storage_2d),
            ],
        });
        let pipeline_i = compute_pipeline(
            device,
            "irradiance_gen",
            &shaders::assemble(&self.params, shaders::IRRADIANCE),
            &layout_i,
        );
        let group_i = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("irradiance_gen"),
            layout: &layout_i,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&self.transmittance_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&self.multiscat_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&self.irradiance_view),
                },
            ],
        });

        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("atmosphere_static_luts"),
        });
        for (label, pipeline, group, groups) in [
            ("transmittance", &pipeline_t, &group_t, [32, 8, 1]),
            ("multiscat", &pipeline_m, &group_m, [4, 4, 1]),
            ("irradiance", &pipeline_i, &group_i, [1, 1, 1]),
        ] {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some(label),
                timestamp_writes: None,
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.dispatch_workgroups(groups[0], groups[1], groups[2]);
        }
        queue.submit([encoder.finish()]);
    }
}
