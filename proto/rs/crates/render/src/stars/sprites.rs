//! Couche de sprites ponctuels partagée par `stars` (HYG) et `galaxy` (points factices) : un tampon d'instances
//! (cellule entière + décalage, flux, couleur), un tampon uniforme par frame, un pipeline additif sans écriture de
//! profondeur. Le shader est `shaders/stars/sprites.wgsl`.

use bytemuck::{Pod, Zeroable};
use pandora_coords::{CELL_SIZE_M, UniversePos};
use wgpu::util::DeviceExt;

use crate::device::GpuContext;
use crate::pass::{
    FrameInputs, FrameTargets, PassError, PassResult, RenderPass, TargetFormats,
    with_validation_scope,
};

const SHADER: &str = include_str!("../../shaders/stars/sprites.wgsl");

/// Les cellules de la caméra sont bornées à +-2^30 pour la soustraction entière du shader (i32, exacte) ; le reste
/// passe en f32 (erreur relative 6e-8 de la seule partie lointaine).
const NEAR_CELL_LIMIT: i64 = 1 << 30;
/// Les cellules des instances doivent tenir dans un i32 avec de la marge pour la différence avec `NEAR_CELL_LIMIT`.
const MAX_INSTANCE_CELL: i64 = 1 << 29;

/// Une instance : 32 octets.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct SpriteInstance {
    pub cell: [i32; 3],
    pub offset_m: [f32; 3],
    /// Flux intégré (somme des pixels, unités de la scène), avant visibilité globale.
    pub flux: f32,
    /// Chrominance RGB linéaire normalisée au maximum (unorm8, composante max = 255), le flux portant le facteur de
    /// normalisation : `flux * luminance(color / 255)` = flux demandé si `rgb` est de luminance 1. Alpha inutilisé.
    pub color: [u8; 4],
}

impl SpriteInstance {
    /// Convertit une position universelle. Erreur si la cellule sort de la plage supportée ou si une valeur n'est
    /// pas finie.
    pub fn new(position: UniversePos, flux: f64, rgb: [f32; 3]) -> PassResult<Self> {
        let position = position
            .try_normalize()
            .map_err(|e| PassError(format!("position de sprite : {e}")))?;
        if position.cell.iter().any(|c| c.abs() > MAX_INSTANCE_CELL) {
            return Err(PassError(format!(
                "position de sprite hors plage : cellule {:?}",
                position.cell
            )));
        }
        if !flux.is_finite() || flux < 0.0 || rgb.iter().any(|c| !c.is_finite()) {
            return Err(PassError("flux ou couleur de sprite invalide".to_string()));
        }
        // `rgb` est de luminance 1 mais peut dépasser 1 par composante (B-V = -0,3 : B = 1,76) : l'unorm8 ne
        // représente que [0 ; 1], donc on normalise au maximum et on reporte ce facteur sur le flux.
        let max = rgb.iter().copied().fold(0.0_f32, f32::max);
        let (chroma, scale) = if max > 0.0 {
            (rgb.map(|c| c.max(0.0) / max), max)
        } else {
            ([1.0; 3], 1.0)
        };
        let unorm = |c: f32| (c * 255.0).round() as u8;
        Ok(Self {
            cell: position.cell.map(|c| c as i32),
            offset_m: position.offset_m.map(|o| o as f32),
            flux: flux as f32 * scale,
            color: [unorm(chroma[0]), unorm(chroma[1]), unorm(chroma[2]), 255],
        })
    }
}

/// Profil du sprite (Moffat) et bornes du quad.
#[derive(Debug, Clone, Copy)]
pub struct Psf {
    pub alpha_px: f32,
    pub beta: f32,
    pub min_radius_px: f32,
    pub max_radius_px: f32,
    /// Luminance HDR à laquelle le profil est tronqué (sous le premier niveau visible de l'écran 8 bits).
    pub cutoff: f32,
}

/// Uniforme de frame (voir `Frame` dans le shader) : 160 octets.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct SpriteUniform {
    view_proj: [[f32; 4]; 4],
    cam_cell_near: [i32; 4],
    cam_cell_far: [f32; 4],
    cam_offset: [f32; 4],
    viewport: [f32; 4],
    psf: [f32; 4],
    limits: [f32; 4],
}

/// Facteur 1/d^2 maximal (une étoile à moins de ~1/10 de sa distance au Soleil n'éclate pas au-delà).
const MAX_INVERSE_SQUARE: f32 = 100.0;

/// Construit l'uniforme de frame. `visibility` : facteur global de flux (voile du ciel de jour, fondu de distance).
pub fn sprite_uniform(
    frame: &FrameInputs<'_>,
    size: [u32; 2],
    visibility: f32,
    inverse_square: bool,
    psf: &Psf,
) -> SpriteUniform {
    let camera = &frame.camera.position;
    let near = camera
        .cell
        .map(|c| c.clamp(-NEAR_CELL_LIMIT, NEAR_CELL_LIMIT));
    let far: [i64; 3] = std::array::from_fn(|i| camera.cell[i] - near[i]);
    SpriteUniform {
        view_proj: frame.camera.view_proj.to_cols_array_2d(),
        cam_cell_near: [near[0] as i32, near[1] as i32, near[2] as i32, 0],
        cam_cell_far: [far[0] as f32, far[1] as f32, far[2] as f32, 0.0],
        cam_offset: [
            camera.offset_m[0] as f32,
            camera.offset_m[1] as f32,
            camera.offset_m[2] as f32,
            0.0,
        ],
        viewport: [
            2.0 / size[0].max(1) as f32,
            2.0 / size[1].max(1) as f32,
            visibility,
            f32::from(u8::from(inverse_square)),
        ],
        psf: [psf.alpha_px, psf.beta, psf.min_radius_px, psf.max_radius_px],
        limits: [psf.cutoff, MAX_INVERSE_SQUARE, 0.0, 0.0],
    }
}

/// Position relative à la caméra telle que le shader la calcule (référence CPU pour les tests).
pub fn camera_relative_like_shader(
    cell: [i32; 3],
    offset_m: [f32; 3],
    camera: &UniversePos,
) -> [f32; 3] {
    let near = camera
        .cell
        .map(|c| c.clamp(-NEAR_CELL_LIMIT, NEAR_CELL_LIMIT));
    std::array::from_fn(|i| {
        let near_i32 = near[i] as i32;
        let far = (camera.cell[i] - near[i]) as f32;
        let delta = cell[i].wrapping_sub(near_i32) as f32 - far;
        delta * CELL_SIZE_M as f32 + (offset_m[i] - camera.offset_m[i] as f32)
    })
}

/// Niveau de détail maximal : la foulée du tampon d'instances est `32 << level` octets, bornée par
/// `max_vertex_buffer_array_stride` (2048 octets au minimum garanti) : niveau 6 = 1 instance sur 64.
pub const MAX_LOD_LEVEL: u32 = 6;

/// Un lot de sprites dessinés par un pipeline additif. Niveau de détail `l` : un sprite sur `2^l` (foulée du tampon
/// d'instances), l'appelant multipliant le flux par `2^l` pour conserver l'énergie.
pub struct SpriteLayer {
    pipelines: Vec<wgpu::RenderPipeline>,
    bind_group: wgpu::BindGroup,
    uniform: wgpu::Buffer,
    instances: wgpu::Buffer,
    count: u32,
    psf: Psf,
    inverse_square: bool,
}

/// Paramètres de construction d'une couche.
pub struct LayerDesc<'a> {
    pub label: &'a str,
    pub instances: &'a [SpriteInstance],
    pub psf: Psf,
    /// Flux en (d_soleil / d_caméra)^2 (étoiles) ou constant (galaxie factice).
    pub inverse_square: bool,
    /// Nombre de niveaux de détail disponibles (1 = tous les sprites toujours ; au plus `MAX_LOD_LEVEL + 1`).
    pub lod_levels: u32,
}

impl SpriteLayer {
    pub fn new(
        gpu: &GpuContext,
        formats: &TargetFormats,
        desc: &LayerDesc<'_>,
    ) -> PassResult<Self> {
        let count = u32::try_from(desc.instances.len())
            .map_err(|_| PassError(format!("{} : trop d'instances", desc.label)))?;
        if desc.lod_levels == 0 || desc.lod_levels > MAX_LOD_LEVEL + 1 {
            return Err(PassError(format!(
                "{} : niveaux de détail invalides",
                desc.label
            )));
        }
        with_validation_scope(&gpu.device, || Self::build(gpu, formats, desc, count))
    }

    fn build(gpu: &GpuContext, formats: &TargetFormats, desc: &LayerDesc<'_>, count: u32) -> Self {
        let device = &gpu.device;
        let label = desc.label;
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some(label),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(label),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(label),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let additive = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let keep_alpha = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Zero,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let instance_attributes = wgpu::vertex_attr_array![
            0 => Sint32x3,
            1 => Float32x3,
            2 => Float32,
            3 => Unorm8x4,
        ];
        let make_pipeline = |level: u32| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_main"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: (std::mem::size_of::<SpriteInstance>() as u64) << level,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &instance_attributes,
                    })],
                },
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleStrip,
                    cull_mode: None,
                    ..Default::default()
                },
                // Profondeur en lecture seule : les sprites sont quasi à l'infini (z = 1e-35, reverse-Z) et ne
                // passent que là où rien n'a été écrit : derrière les planètes et les objets de test.
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: formats.depth,
                    depth_write_enabled: Some(false),
                    depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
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
                            color: additive,
                            alpha: keep_alpha,
                        }),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let pipelines = (0..desc.lod_levels).map(make_pipeline).collect();
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: std::mem::size_of::<SpriteUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let instance_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(label),
            contents: bytemuck::cast_slice(desc.instances),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            }],
        });
        Self {
            pipelines,
            bind_group,
            uniform,
            instances: instance_buffer,
            count,
            psf: desc.psf,
            inverse_square: desc.inverse_square,
        }
    }

    pub fn count(&self) -> u32 {
        self.count
    }

    /// Nombre de sprites dessinés au niveau `level` (un sur `2^level`, le premier compris).
    pub fn drawn_at(&self, level: u32) -> u32 {
        self.count.div_ceil(1 << level.min(MAX_LOD_LEVEL))
    }

    /// Écrit l'uniforme de la frame. `flux_scale` multiplie le flux de chaque sprite (visibilité et compensation du
    /// niveau de détail).
    pub fn update(
        &self,
        gpu: &GpuContext,
        frame: &FrameInputs<'_>,
        size: [u32; 2],
        flux_scale: f32,
    ) {
        let uniform = sprite_uniform(frame, size, flux_scale, self.inverse_square, &self.psf);
        gpu.queue
            .write_buffer(&self.uniform, 0, bytemuck::bytes_of(&uniform));
    }

    /// Dessine les sprites du niveau `level` dans la cible HDR (flux additif), profondeur en lecture seule.
    pub fn record(
        &self,
        label: &str,
        targets: &FrameTargets<'_>,
        encoder: &mut wgpu::CommandEncoder,
        level: u32,
        drawn: u32,
    ) {
        let level = level.min(self.pipelines.len() as u32 - 1);
        let drawn = drawn.min(self.drawn_at(level));
        if drawn == 0 {
            return;
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(label),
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
        pass.set_pipeline(&self.pipelines[level as usize]);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.set_vertex_buffer(0, self.instances.slice(..));
        pass.draw(0..4, 0..drawn);
    }
}

/// Décision de la frame pour une couche : visibilité globale (facteur de flux dans [0 ; 1], 0 = ne rien dessiner),
/// niveau de détail (un sprite sur `2^level`) et plafond du nombre de sprites dessinés (`u32::MAX` = aucun). Le flux de
/// chaque sprite est multiplié par `total / dessinés` : l'énergie est conservée. Le plafond ne doit servir que lorsque
/// la couche tient dans un pixel (les sprites dessinés sont alors les premiers du sous-ensemble, sans biais visible).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpritePolicy {
    pub visibility: f32,
    pub level: u32,
    pub max_sprites: u32,
}

impl SpritePolicy {
    /// Tous les sprites, sans niveau de détail.
    pub fn full(visibility: f32) -> Self {
        Self {
            visibility,
            level: 0,
            max_sprites: u32::MAX,
        }
    }
}

/// Loi de visibilité et de détail d'une couche, évaluée une fois par frame.
pub type PolicyFn = fn(&FrameInputs<'_>, [u32; 2]) -> SpritePolicy;

/// Passe du graphe : une couche de sprites et sa politique de frame.
pub struct SpritePass {
    name: &'static str,
    layer: SpriteLayer,
    policy_fn: PolicyFn,
    policy: SpritePolicy,
    drawn: u32,
    size: [u32; 2],
}

impl SpritePass {
    pub fn new(name: &'static str, layer: SpriteLayer, policy_fn: PolicyFn) -> Self {
        Self {
            name,
            layer,
            policy_fn,
            policy: SpritePolicy::full(0.0),
            drawn: 0,
            size: [1, 1],
        }
    }
}

impl RenderPass for SpritePass {
    fn name(&self) -> &'static str {
        self.name
    }

    fn resize(&mut self, _gpu: &GpuContext, size: [u32; 2], _formats: &TargetFormats) {
        self.size = size;
    }

    fn prepare(&mut self, gpu: &GpuContext, frame: &FrameInputs<'_>) {
        self.policy = (self.policy_fn)(frame, self.size);
        let level = self.policy.level.min(MAX_LOD_LEVEL);
        self.drawn = self.layer.drawn_at(level).min(self.policy.max_sprites);
        let compensation = self.layer.count() as f32 / self.drawn.max(1) as f32;
        self.layer
            .update(gpu, frame, self.size, self.policy.visibility * compensation);
    }

    fn record(
        &mut self,
        _gpu: &GpuContext,
        _frame: &FrameInputs<'_>,
        targets: &FrameTargets<'_>,
        encoder: &mut wgpu::CommandEncoder,
    ) {
        // Invisible : aucune passe de rendu (pas de coût GPU, pas de sommets traités).
        if self.policy.visibility > 0.0 {
            self.layer
                .record(self.name, targets, encoder, self.policy.level, self.drawn);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::DVec3;

    #[test]
    fn module_is_declared() {}

    #[test]
    fn instance_is_32_bytes_and_uniform_is_160() {
        assert_eq!(std::mem::size_of::<SpriteInstance>(), 32);
        assert_eq!(std::mem::size_of::<SpriteUniform>(), 160);
    }

    #[test]
    fn instance_rejects_cells_outside_the_i32_range_and_non_finite_values() {
        let far = UniversePos {
            cell: [1 << 40, 0, 0],
            offset_m: [0.0; 3],
        };
        assert!(SpriteInstance::new(far, 1.0, [1.0; 3]).is_err());
        assert!(SpriteInstance::new(UniversePos::ORIGIN, f64::NAN, [1.0; 3]).is_err());
        assert!(SpriteInstance::new(UniversePos::ORIGIN, 1.0, [f32::NAN, 0.0, 0.0]).is_err());
        assert!(SpriteInstance::new(UniversePos::ORIGIN, 1.0, [1.0; 3]).is_ok());
    }

    /// Luminance portée par une instance : `flux * luminance(color)` = flux demandé, même pour des couleurs dont une
    /// composante dépasse 1 (étoiles très bleues ou très rouges).
    #[test]
    fn instance_luminous_flux_is_preserved_by_the_color_encoding() {
        use super::super::color::{luminance, star_rgb};
        for bv in [-0.4, -0.3, 0.0, 0.65, 1.0, 1.5, 2.5] {
            let rgb = star_rgb(bv);
            let inst = SpriteInstance::new(UniversePos::ORIGIN, 10.0, rgb).expect("instance");
            let decoded = [0, 1, 2].map(|i| f32::from(inst.color[i]) / 255.0);
            assert!(decoded.iter().copied().fold(0.0, f32::max) > 0.999);
            let lum = inst.flux * luminance(decoded);
            assert!((lum - 10.0).abs() < 0.1, "B-V {bv} : {lum}");
            // La chrominance (rapports) est conservée à la précision de l'unorm8.
            let max = rgb.iter().copied().fold(0.0, f32::max);
            for i in 0..3 {
                assert!(
                    (decoded[i] - rgb[i] / max).abs() < 0.003,
                    "B-V {bv} canal {i}"
                );
            }
        }
    }

    #[test]
    fn instance_keeps_the_position_within_f32_offset_precision() {
        let p = UniversePos::from_meters(DVec3::new(3.0e16, -1.2e17, 5.5e15));
        let inst = SpriteInstance::new(p, 1.0, [1.0; 3]).expect("instance");
        let back = UniversePos {
            cell: inst.cell.map(i64::from),
            offset_m: inst.offset_m.map(f64::from),
        };
        // Offset en f32 : au plus 2^39 * 2^-24 = 32 768 m par axe.
        let error = UniversePos::sub(back, p).abs().max_element();
        assert!(error <= 32_768.0, "{error}");
    }

    /// Le calcul relatif du shader (soustraction entière + f32) reste exact à toute distance de la caméra.
    #[test]
    fn camera_relative_matches_the_f64_subtraction_near_and_far() {
        let object = UniversePos::from_meters(DVec3::new(4.0e20, -3.0e20, 1.0e19));
        let inst = SpriteInstance::new(object, 1.0, [1.0; 3]).expect("instance");
        let stored = UniversePos {
            cell: inst.cell.map(i64::from),
            offset_m: inst.offset_m.map(f64::from),
        };
        for camera_m in [
            DVec3::new(1.5e11, 0.0, 0.0),
            DVec3::new(1.0e21, 2.0e20, 0.0),
            DVec3::new(1.0e26, -3.0e25, 2.0e25),
        ] {
            let camera = UniversePos::from_meters(camera_m);
            let exact = UniversePos::sub(stored, camera);
            let got = camera_relative_like_shader(inst.cell, inst.offset_m, &camera);
            let error = (DVec3::new(got[0].into(), got[1].into(), got[2].into()) - exact).length();
            // Erreur angulaire (rad) : bien sous 1e-5 px (1e-3 rad par pixel).
            let angle = error / exact.length();
            assert!(angle < 1.0e-7, "caméra {camera_m:?} : {angle}");
        }
    }

    #[test]
    fn camera_cells_are_split_without_loss() {
        for cell in [
            0_i64,
            5,
            -(1 << 30),
            1 << 30,
            (1 << 30) + 7,
            9_000_000_000_000,
        ] {
            let near = cell.clamp(-NEAR_CELL_LIMIT, NEAR_CELL_LIMIT);
            assert!((-NEAR_CELL_LIMIT..=NEAR_CELL_LIMIT).contains(&near));
            assert_eq!(near + (cell - near), cell);
        }
        // Une instance bornée à 2^29 reste à moins de 2^31 de la cellule proche : la différence i32 ne déborde pas.
        assert!(MAX_INSTANCE_CELL + NEAR_CELL_LIMIT < i64::from(i32::MAX));
    }
}
