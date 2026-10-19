//! Passe `planets` : sphères tracées par rayon (Terre, Lune, Soleil, autres corps), éclairées par le Soleil, avec
//! transmittance et éclairement du ciel de l'atmosphère au sol de la Terre. Écrit la cible HDR et la profondeur.

use std::collections::HashSet;
use std::sync::Arc;

use super::bodies::{BodyData, MAX_BODIES, TextureNorms, build_body_data};
use super::textures::PlanetTexture;
use crate::atmosphere::luts::{
    AtmosphereResources, bgl_entry, filtering_sampler, texture_2d, uniform_buffer,
};
use crate::atmosphere::shaders;
use crate::depth::DEPTH_COMPARE;
use crate::device::GpuContext;
use crate::pass::{FrameInputs, FrameTargets, RenderPass, TargetFormats};

/// Textures des corps.
pub struct BodyTextures {
    pub earth_day: PlanetTexture,
    pub earth_night: PlanetTexture,
    pub earth_normal: PlanetTexture,
    pub earth_specular: PlanetTexture,
    pub moon: PlanetTexture,
    pub sun: PlanetTexture,
}

pub struct PlanetsPass {
    resources: Arc<AtmosphereResources>,
    textures: BodyTextures,
    norms: TextureNorms,
    pipeline: wgpu::RenderPipeline,
    inflated_pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
    bodies_buffer: wgpu::Buffer,
    inflated: Vec<bool>,
    size: [u32; 2],
    warned: HashSet<String>,
}

impl PlanetsPass {
    pub fn new(
        gpu: &GpuContext,
        resources: Arc<AtmosphereResources>,
        textures: BodyTextures,
        norms: TextureNorms,
        formats: &TargetFormats,
    ) -> Self {
        let device = &gpu.device;
        let fragment = wgpu::ShaderStages::FRAGMENT;
        let both = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("planets"),
            entries: &[
                bgl_entry(0, both, uniform_buffer()),
                bgl_entry(1, both, uniform_buffer()),
                bgl_entry(2, fragment, texture_2d(true)),
                bgl_entry(3, fragment, texture_2d(true)),
                bgl_entry(4, fragment, filtering_sampler()),
                bgl_entry(5, fragment, filtering_sampler()),
                bgl_entry(6, fragment, texture_2d(true)),
                bgl_entry(7, fragment, texture_2d(true)),
                bgl_entry(8, fragment, texture_2d(true)),
                bgl_entry(9, fragment, texture_2d(true)),
                bgl_entry(10, fragment, texture_2d(true)),
                bgl_entry(11, fragment, texture_2d(true)),
            ],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("planets"),
            source: wgpu::ShaderSource::Wgsl(
                shaders::assemble(&resources.params, shaders::PLANETS).into(),
            ),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("planets"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        // Corps résolus : alpha prémultiplié (la couverture de bord masque le fond), profondeur écrite.
        let premultiplied = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
            operation: wgpu::BlendOperation::Add,
        };
        // Disques gonflés (sub-pixel) : flux ADDITIF, alpha inchangé, sans écriture de profondeur. Un mélange alpha ou
        // une écriture de profondeur ferait perdre au disque qu'il recouvre (Soleil derrière la Terre) son flux : le
        // corps réel couvre une fraction infime du pixel, il ne l'occulte pas.
        let additive_color = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let keep_alpha = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Zero,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let make_pipeline = |label: &str, blend: wgpu::BlendState, depth_write: bool| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_main"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: formats.depth,
                    depth_write_enabled: Some(depth_write),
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
                        blend: Some(blend),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let pipeline = make_pipeline(
            "planets",
            wgpu::BlendState {
                color: premultiplied,
                alpha: premultiplied,
            },
            true,
        );
        let inflated_pipeline = make_pipeline(
            "planets_inflated",
            wgpu::BlendState {
                color: additive_color,
                alpha: keep_alpha,
            },
            false,
        );
        let bodies_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("planet_bodies"),
            size: (MAX_BODIES * std::mem::size_of::<BodyData>()) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let texture_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("planet_textures"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 16,
            ..Default::default()
        });
        let entry = |binding, resource| wgpu::BindGroupEntry { binding, resource };
        fn view(t: &PlanetTexture) -> wgpu::BindingResource<'_> {
            wgpu::BindingResource::TextureView(&t.view)
        }
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("planets"),
            layout: &layout,
            entries: &[
                entry(0, resources.frame_buffer.as_entire_binding()),
                entry(1, bodies_buffer.as_entire_binding()),
                entry(
                    2,
                    wgpu::BindingResource::TextureView(&resources.transmittance_view),
                ),
                entry(
                    3,
                    wgpu::BindingResource::TextureView(&resources.irradiance_view),
                ),
                entry(4, wgpu::BindingResource::Sampler(&resources.sampler)),
                entry(5, wgpu::BindingResource::Sampler(&texture_sampler)),
                entry(6, view(&textures.earth_day)),
                entry(7, view(&textures.earth_night)),
                entry(8, view(&textures.earth_normal)),
                entry(9, view(&textures.earth_specular)),
                entry(10, view(&textures.moon)),
                entry(11, view(&textures.sun)),
            ],
        });
        Self {
            resources,
            textures,
            norms,
            pipeline,
            inflated_pipeline,
            bind_group,
            bodies_buffer,
            inflated: Vec::new(),
            size: [1, 1],
            warned: HashSet::new(),
        }
    }

    /// Textures (pour les tests et la mesure de mémoire).
    pub fn textures(&self) -> &BodyTextures {
        &self.textures
    }
}

impl RenderPass for PlanetsPass {
    fn name(&self) -> &'static str {
        super::PASS_NAME
    }

    fn resize(&mut self, _gpu: &GpuContext, size: [u32; 2], _formats: &TargetFormats) {
        self.size = size;
    }

    fn prepare(&mut self, gpu: &GpuContext, frame: &FrameInputs<'_>) {
        let (data, unknown) = build_body_data(frame, self.size, self.norms);
        for id in unknown {
            if self.warned.insert(id.clone()) {
                log::warn!("corps `{id}` sans aspect défini : non dessiné");
            }
        }
        self.inflated = data.iter().map(BodyData::is_inflated).collect();
        if !data.is_empty() {
            gpu.queue
                .write_buffer(&self.bodies_buffer, 0, bytemuck::cast_slice(&data));
        }
        let _ = &self.resources;
    }

    fn record(
        &mut self,
        _gpu: &GpuContext,
        _frame: &FrameInputs<'_>,
        targets: &FrameTargets<'_>,
        encoder: &mut wgpu::CommandEncoder,
    ) {
        if self.inflated.is_empty() {
            return;
        }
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
        pass.set_bind_group(0, &self.bind_group, &[]);
        for (index, &inflated) in (0u32..).zip(&self.inflated) {
            pass.set_pipeline(if inflated {
                &self.inflated_pipeline
            } else {
                &self.pipeline
            });
            pass.draw(0..3, index..index + 1);
        }
    }
}
