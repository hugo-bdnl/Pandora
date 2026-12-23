//! Sources ponctuelles photométriques (lots R2 et R3). Dossier du lot ; shaders dans `shaders/stars/`.
//!
//! R2 : le Soleil dès que son disque fait moins de 2 px de diamètre (`photometry::SUN_RESOLVED_DIAMETER_PX`), et les
//! étoiles que l'appelant fournit (`set_stars`, CA-62 b). Au-dessus de 2 px le Soleil est un disque résolu dessiné par
//! la passe `planets` : jamais les deux à la fois.
//!
//! Une source est un ÉCLAIREMENT (lux) : la même chaîne photométrique que les corps (`photometry`). R3 : le catalogue
//! (Gaia DR3 + Hipparcos) est téléversé UNE fois ; le sommet calcule par image le mouvement propre, la parallaxe de la
//! caméra et l'éclairement corrigé de la distance (`propagation` en est le miroir CPU). La couleur vient de la température
//! (`color`), normalisée à Y = 1 : elle ne change pas le flux. Le Soleil réduit a la sienne (5 772 K).

pub mod color;
pub mod propagation;

use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use glam::Mat4;
use pandora_coords::UniversePos;

use crate::device::{DEPTH_FORMAT, GpuContext};
use crate::frame::StarDraw;
use crate::pass::{
    FrameInputs, FrameTargets, PassResult, RenderPass, TargetFormats, with_validation_scope,
};
use crate::photometry;
use crate::profiling::{Zone, zone};
use crate::tonemap::PostSettings;

const SHADER: &str = include_str!("../../shaders/stars/stars.wgsl");
const INITIAL_CAPACITY: usize = 64;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SourceInstance {
    /// Direction unitaire à l'époque du catalogue (repère monde ; repère vue pour le Soleil réduit).
    dir_epoch: [f32; 3],
    /// Mouvement propre (rad par an julien).
    pm_rad_per_yr: [f32; 3],
    /// Distance du catalogue (pc) ; 1 pour le Soleil réduit.
    distance_pc: f32,
    /// Éclairement (lux) x pré-exposition, à `distance_pc`.
    lux_at_catalogue: f32,
    /// `rgb / max` en `unorm8x4` (`color::star_rgb8`).
    rgb: [u8; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Params {
    rot: [[f32; 4]; 4],
    tan_half: [f32; 2],
    viewport_px: [f32; 2],
    /// x : plus grand facteur d'affichage possible (exposition au plancher + compensation, `photometry::max_display_scale`) ;
    /// y : valeur d'affichage sous laquelle l'aile est invisible ; zw : réservés.
    exposure: [f32; 4],
    /// xyz : position de la caméra relative à l'origine du catalogue (pc) ; w : `(t - J2016,0)` en années juliennes.
    observer: [f32; 4],
}

/// Un jeu d'instances, son uniforme et sa liaison.
struct Batch {
    buffer: wgpu::Buffer,
    capacity: usize,
    count: usize,
    params: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
}

impl Batch {
    fn new(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, label: &str) -> Self {
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: std::mem::size_of::<Params>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: params.as_entire_binding(),
            }],
        });
        Self {
            buffer: Self::make_buffer(device, INITIAL_CAPACITY, label),
            capacity: INITIAL_CAPACITY,
            count: 0,
            params,
            bind_group,
        }
    }

    fn make_buffer(device: &wgpu::Device, capacity: usize, label: &str) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: (capacity * std::mem::size_of::<SourceInstance>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    fn upload(&mut self, gpu: &GpuContext, label: &str, instances: &[SourceInstance]) {
        if instances.len() > self.capacity {
            self.capacity = instances.len().next_power_of_two();
            self.buffer = Self::make_buffer(&gpu.device, self.capacity, label);
        }
        self.count = instances.len();
        if !instances.is_empty() {
            gpu.queue
                .write_buffer(&self.buffer, 0, bytemuck::cast_slice(instances));
        }
    }

    fn write_params(
        &self,
        queue: &wgpu::Queue,
        rot: Mat4,
        tan_half: [f32; 2],
        size_px: [u32; 2],
        bias_ev: f64,
        observer: [f32; 4],
    ) {
        let params = Params {
            rot: rot.to_cols_array_2d(),
            tan_half,
            viewport_px: [size_px[0] as f32, size_px[1] as f32],
            exposure: [
                photometry::max_display_scale(bias_ev) as f32,
                photometry::POINT_SOURCE_INVISIBLE_DISPLAY as f32,
                0.0,
                0.0,
            ],
            observer,
        };
        queue.write_buffer(&self.params, 0, bytemuck::bytes_of(&params));
    }
}

pub struct StarsPass {
    pipeline: wgpu::RenderPipeline,
    /// Étoiles du catalogue (directions en repère monde, rotation = matrice de vue).
    stars: Batch,
    /// Sources recalculées à chaque frame en repère vue : le Soleil réduit (blanc de référence), rotation = identité.
    dynamic: Batch,
    dynamic_scratch: Vec<SourceInstance>,
    /// Étoiles réduites colorées : leurs pixels sont marqués émetteurs (exposition, teinte conservée à saturation).
    emitters: Batch,
    emitter_scratch: Vec<SourceInstance>,
    emitter_pipeline: wgpu::RenderPipeline,
    size_px: [u32; 2],
    /// Point d'où le catalogue est vu (barycentre du système solaire), origine des `distance_pc`.
    origin: UniversePos,
    passes_opened: u64,
    settings: Arc<PostSettings>,
}

impl StarsPass {
    pub fn new(
        gpu: &GpuContext,
        formats: &TargetFormats,
        settings: Arc<PostSettings>,
    ) -> PassResult<Self> {
        with_validation_scope(&gpu.device, || Self::build(gpu, formats, settings))
    }

    fn build(gpu: &GpuContext, formats: &TargetFormats, settings: Arc<PostSettings>) -> Self {
        let device = &gpu.device;
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("stars"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(std::mem::size_of::<Params>() as u64),
                },
                count: None,
            }],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("stars"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("stars"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let additive = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let make_pipeline = |entry: &str, alpha: wgpu::BlendComponent| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("stars"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_main"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<SourceInstance>() as u64,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &wgpu::vertex_attr_array![
                            0 => Float32x3,
                            1 => Float32x3,
                            2 => Float32,
                            3 => Float32,
                            4 => Unorm8x4
                        ],
                    })],
                },
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleStrip,
                    cull_mode: None,
                    ..Default::default()
                },
                // Source à l'infini (profondeur 0) : visible seulement là où aucun corps n'a écrit de profondeur.
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(false),
                    depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(entry),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: formats.hdr,
                        blend: Some(wgpu::BlendState {
                            color: additive,
                            alpha,
                        }),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        // Le Soleil et le catalogue laissent l'alpha intact ; une étoile colorée y écrit la marque d'émetteur (maximum).
        let keep = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Zero,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let mark = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Max,
        };
        let pipeline = make_pipeline("fs_main", keep);
        let emitter_pipeline = make_pipeline("fs_emitter", mark);
        Self {
            pipeline,
            stars: Batch::new(device, &layout, "stars-catalogue"),
            dynamic: Batch::new(device, &layout, "stars-dynamic"),
            dynamic_scratch: Vec::new(),
            emitters: Batch::new(device, &layout, "stars-emitters"),
            emitter_scratch: Vec::new(),
            emitter_pipeline,
            size_px: [1, 1],
            origin: UniversePos::ORIGIN,
            passes_opened: 0,
            settings,
        }
    }

    /// Remplace les étoiles. Appelé au chargement seulement : le tampon reste sur le GPU, la date et la caméra passent
    /// par l'uniforme de chaque image (`prepare`). `origin` : point d'où le catalogue est vu.
    pub fn set_stars(&mut self, gpu: &GpuContext, origin: UniversePos, stars: &[StarDraw]) {
        self.origin = origin;
        let instances: Vec<SourceInstance> = stars
            .iter()
            .map(|s| SourceInstance {
                dir_epoch: s.direction_epoch_icrf,
                pm_rad_per_yr: s.proper_motion_rad_per_yr,
                distance_pc: s.distance_pc,
                lux_at_catalogue: (photometry::illuminance_lux(f64::from(s.v_mag))
                    * photometry::HDR_PRE_EXPOSURE) as f32,
                rgb: color::star_rgb8(Some(s.color_temperature_k)),
            })
            .collect();
        self.stars.upload(gpu, "stars-catalogue", &instances);
    }

    /// Étoiles chargées.
    pub fn star_count(&self) -> usize {
        self.stars.count
    }

    /// Passes de rendu ouvertes depuis la création.
    pub fn render_passes_opened(&self) -> u64 {
        self.passes_opened
    }

    /// Uniforme d'observateur de la frame : position de la caméra relative à l'origine du catalogue (pc, calculée en f64
    /// puis réduite en f32 : au plus 0,5 pc au rayon maximal de la caméra, EF-09b) et date en années juliennes.
    fn observer(&self, frame: &FrameInputs<'_>) -> [f32; 4] {
        let obs_pc =
            UniversePos::delta_m(self.origin, frame.camera.position) / photometry::PARSEC_M;
        let dt_yr =
            (frame.frame.t_tdb_s - propagation::STAR_EPOCH_TDB_S) / propagation::JULIAN_YEAR_S;
        [
            obs_pc.x as f32,
            obs_pc.y as f32,
            obs_pc.z as f32,
            dt_yr as f32,
        ]
    }

    /// Étoiles de moins de 2 px (ADR-0031 point 7) : une source dans le repère vue par corps émissif non résolu, de même
    /// flux que son disque. `reference` reçoit les Soleils de référence, `coloured` les autres.
    fn emitter_sources(
        &self,
        frame: &FrameInputs<'_>,
        reference: &mut Vec<SourceInstance>,
        coloured: &mut Vec<SourceInstance>,
    ) {
        let f = frame.frame;
        let to_view = f.camera.orientation.conjugate();
        for body in f.bodies {
            let Some(emission) = &body.emission else {
                continue;
            };
            // Même expression que la passe `planets` (`collect_visible`) : le vecteur est tourné dans le repère vue AVANT
            // d'en prendre la norme, pour que la décision disque / source ponctuelle soit identique au dernier bit.
            let in_view_m =
                to_view * pandora_coords::UniversePos::delta_m(f.camera.position, body.position);
            let distance = in_view_m.length();
            if distance <= 0.0 {
                continue;
            }
            let radius = crate::frame::displayed_radius_m(body.radius_m, f.radius_scale, distance);
            if photometry::sun_is_resolved(radius, distance, f.camera.fov_y_rad, self.size_px[1]) {
                continue;
            }
            let lux = emission.luminance_cd_m2 * photometry::disc_solid_angle(radius, distance);
            let instance = SourceInstance {
                dir_epoch: (in_view_m / distance).as_vec3().to_array(),
                pm_rad_per_yr: [0.0; 3],
                distance_pc: 1.0,
                lux_at_catalogue: (lux * photometry::HDR_PRE_EXPOSURE) as f32,
                rgb: emission.point_rgb8(),
            };
            if emission.reference_white {
                reference.push(instance);
            } else {
                coloured.push(instance);
            }
        }
    }
}

impl RenderPass for StarsPass {
    fn name(&self) -> &'static str {
        "stars"
    }

    fn will_record(&self) -> bool {
        self.stars.count + self.dynamic.count + self.emitters.count > 0
    }

    fn set_stars(
        &mut self,
        gpu: &GpuContext,
        origin: pandora_coords::UniversePos,
        stars: &[StarDraw],
    ) {
        StarsPass::set_stars(self, gpu, origin, stars);
    }

    fn resize(&mut self, _gpu: &GpuContext, size: [u32; 2], _formats: &TargetFormats) {
        self.size_px = size;
    }

    fn prepare(&mut self, gpu: &GpuContext, frame: &FrameInputs<'_>) {
        let _ours = zone(Zone::Ours);
        let tan_y = (frame.camera.fov_y_rad * 0.5).tan();
        let aspect = self.size_px[0] as f32 / self.size_px[1].max(1) as f32;
        let tan_half = [tan_y * aspect, tan_y];
        let mut scratch = std::mem::take(&mut self.dynamic_scratch);
        let mut coloured = std::mem::take(&mut self.emitter_scratch);
        scratch.clear();
        coloured.clear();
        self.emitter_sources(frame, &mut scratch, &mut coloured);
        {
            let _wgpu = zone(Zone::Wgpu);
            self.dynamic.upload(gpu, "stars-dynamic", &scratch);
            let bias_ev = photometry::effective_bias_ev(
                f64::from(frame.camera.exposure_bias_ev),
                f64::from(self.settings.exposure_bias_ev()),
            );
            self.emitters.upload(gpu, "stars-emitters", &coloured);
            self.emitters.write_params(
                &gpu.queue,
                Mat4::IDENTITY,
                tan_half,
                self.size_px,
                bias_ev,
                [0.0; 4],
            );
            // Le Soleil réduit est déjà dans le repère vue : pas de parallaxe ni de mouvement propre.
            self.dynamic.write_params(
                &gpu.queue,
                Mat4::IDENTITY,
                tan_half,
                self.size_px,
                bias_ev,
                [0.0; 4],
            );
            let observer = self.observer(frame);
            self.stars.write_params(
                &gpu.queue,
                frame.camera.view,
                tan_half,
                self.size_px,
                bias_ev,
                observer,
            );
        }
        self.dynamic_scratch = scratch;
        self.emitter_scratch = coloured;
    }

    fn record(
        &mut self,
        _gpu: &GpuContext,
        _frame: &FrameInputs<'_>,
        targets: &FrameTargets<'_>,
        encoder: &mut wgpu::CommandEncoder,
    ) {
        if !self.will_record() {
            return;
        }
        self.passes_opened += 1;
        let _wgpu = zone(Zone::Wgpu);
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("stars"),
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
                depth_ops: None,
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        for (pipeline, batch) in [
            (&self.pipeline, &self.stars),
            (&self.pipeline, &self.dynamic),
            (&self.emitter_pipeline, &self.emitters),
        ] {
            if batch.count == 0 {
                continue;
            }
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &batch.bind_group, &[]);
            pass.set_vertex_buffer(0, batch.buffer.slice(..));
            pass.draw(0..4, 0..batch.count as u32);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gpu_structures_have_the_layout_the_shader_expects() {
        assert_eq!(std::mem::size_of::<Params>(), 64 + 16 + 16 + 16);
        assert_eq!(std::mem::size_of::<SourceInstance>(), 36);
    }

    #[test]
    fn the_stars_shader_is_valid_wgsl() {
        let module = naga::front::wgsl::parse_str(SHADER).expect("WGSL valide");
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .expect("module valide");
    }
}
