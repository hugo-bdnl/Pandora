//! Chargement des textures de planètes (PNG 8 bits de `proto/shared/assets/textures`) : décodage en parallèle,
//! téléversement, chaîne de mips par passes de rendu (filtrage en boîte, en espace linéaire pour les textures sRGB).

use std::path::{Path, PathBuf};

use crate::device::GpuContext;
use crate::pass::{PassError, PassResult};

/// Interprétation des octets de la texture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorSpace {
    /// Couleur : lue en linéaire par le matériel (`Rgba8UnormSrgb`).
    Srgb,
    /// Données (normales, masques) : `Rgba8Unorm`.
    Data,
}

impl ColorSpace {
    pub fn format(self) -> wgpu::TextureFormat {
        match self {
            Self::Srgb => wgpu::TextureFormat::Rgba8UnormSrgb,
            Self::Data => wgpu::TextureFormat::Rgba8Unorm,
        }
    }
}

/// Image décodée en RGBA8.
pub struct DecodedImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Texture GPU et luminance moyenne (linéaire, pondérée par la surface de la sphère).
pub struct PlanetTexture {
    pub texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    pub mean_luminance: f64,
}

/// Décode un PNG en RGBA8.
pub fn decode_png(path: &Path) -> PassResult<DecodedImage> {
    let image = image::open(path)
        .map_err(|e| PassError(format!("texture {} illisible : {e}", path.display())))?
        .to_rgba8();
    Ok(DecodedImage {
        width: image.width(),
        height: image.height(),
        rgba: image.into_raw(),
    })
}

/// Décode plusieurs PNG en parallèle (un fil par fichier).
pub fn decode_all(paths: &[PathBuf]) -> PassResult<Vec<DecodedImage>> {
    std::thread::scope(|scope| {
        let handles: Vec<_> = paths
            .iter()
            .map(|p| scope.spawn(move || decode_png(p)))
            .collect();
        handles
            .into_iter()
            .map(|h| {
                h.join().unwrap_or_else(|_| {
                    Err(PassError("décodage de texture : fil en panique".into()))
                })
            })
            .collect()
    })
}

fn srgb_to_linear(byte: u8) -> f64 {
    let c = f64::from(byte) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Luminance linéaire moyenne (Rec. 709) d'une image équirectangulaire sRGB, pondérée par cos(latitude) (surface
/// de la sphère), alpha ignoré.
pub fn mean_luminance_srgb(image: &DecodedImage) -> f64 {
    let table: Vec<f64> = (0..=255u8).map(srgb_to_linear).collect();
    let mut sum = 0.0;
    let mut weight_sum = 0.0;
    for y in 0..image.height {
        let lat = (0.5 - (f64::from(y) + 0.5) / f64::from(image.height)) * std::f64::consts::PI;
        let weight = lat.cos();
        let row = &image.rgba[(y * image.width * 4) as usize..((y + 1) * image.width * 4) as usize];
        let row_sum: f64 = row
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| {
                0.2126 * table[usize::from(p[0])]
                    + 0.7152 * table[usize::from(p[1])]
                    + 0.0722 * table[usize::from(p[2])]
            })
            .sum();
        sum += weight * row_sum;
        weight_sum += weight * f64::from(image.width);
    }
    sum / weight_sum
}

const MIP_SHADER: &str = include_str!("../../shaders/planet/mip.wgsl");

/// Générateur de mips (un pipeline par format).
pub struct MipGenerator {
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    srgb: wgpu::RenderPipeline,
    data: wgpu::RenderPipeline,
}

impl MipGenerator {
    pub fn new(device: &wgpu::Device) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("mip"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("mip"),
            source: wgpu::ShaderSource::Wgsl(MIP_SHADER.into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("mip"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let make = |format: wgpu::TextureFormat| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("mip"),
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
                        format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("mip"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self {
            layout,
            sampler,
            srgb: make(ColorSpace::Srgb.format()),
            data: make(ColorSpace::Data.format()),
        }
    }

    /// Remplit les niveaux 1.. de `texture` à partir du niveau 0.
    pub fn generate(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        texture: &wgpu::Texture,
        space: ColorSpace,
        levels: u32,
    ) {
        let pipeline = match space {
            ColorSpace::Srgb => &self.srgb,
            ColorSpace::Data => &self.data,
        };
        let level_view = |level: u32| {
            texture.create_view(&wgpu::TextureViewDescriptor {
                label: Some("mip_level"),
                base_mip_level: level,
                mip_level_count: Some(1),
                ..Default::default()
            })
        };
        for level in 1..levels {
            let source = level_view(level - 1);
            let target = level_view(level);
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("mip"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&source),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                ],
            });
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("mip"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}

/// Nombre de niveaux d'une chaîne complète de mips.
pub fn mip_levels(width: u32, height: u32) -> u32 {
    32 - width.max(height).max(1).leading_zeros()
}

/// Téléverse `image` et génère ses mips (commandes ajoutées à `encoder`).
pub fn upload(
    gpu: &GpuContext,
    mips: &MipGenerator,
    encoder: &mut wgpu::CommandEncoder,
    label: &str,
    image: &DecodedImage,
    space: ColorSpace,
) -> PlanetTexture {
    let levels = mip_levels(image.width, image.height);
    let extent = wgpu::Extent3d {
        width: image.width,
        height: image.height,
        depth_or_array_layers: 1,
    };
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: extent,
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: space.format(),
        usage: wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_DST
            | wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    gpu.queue.write_texture(
        texture.as_image_copy(),
        &image.rgba,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4 * image.width),
            rows_per_image: Some(image.height),
        },
        extent,
    );
    mips.generate(&gpu.device, encoder, &texture, space, levels);
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let mean_luminance = match space {
        ColorSpace::Srgb => mean_luminance_srgb(image),
        ColorSpace::Data => 0.0,
    };
    PlanetTexture {
        texture,
        view,
        mean_luminance,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_is_declared() {}

    #[test]
    fn mip_chain_length() {
        assert_eq!(mip_levels(4096, 2048), 13);
        assert_eq!(mip_levels(2048, 1024), 12);
        assert_eq!(mip_levels(1, 1), 1);
    }

    /// Luminance moyenne (pondérée par la surface) de `sun_2k.png` pour les points de la sphère dont le cosinus d'angle
    /// au point sous-observateur (longitude 0, latitude 0) est dans `[lo, hi)`.
    fn sun_mean_in_mu_band(image: &DecodedImage, lo: f64, hi: f64) -> f64 {
        let table: Vec<f64> = (0..=255u8).map(srgb_to_linear).collect();
        let (mut sum, mut weight_sum) = (0.0, 0.0);
        for y in 0..image.height {
            let lat = (0.5 - (f64::from(y) + 0.5) / f64::from(image.height)) * std::f64::consts::PI;
            for x in 0..image.width {
                let lon = ((f64::from(x) + 0.5) / f64::from(image.width) - 0.5)
                    * 2.0
                    * std::f64::consts::PI;
                let mu = lat.cos() * lon.cos();
                if mu >= lo && mu < hi {
                    let i = ((y * image.width + x) * 4) as usize;
                    let l = 0.2126 * table[usize::from(image.rgba[i])]
                        + 0.7152 * table[usize::from(image.rgba[i + 1])]
                        + 0.0722 * table[usize::from(image.rgba[i + 2])];
                    sum += lat.cos() * l;
                    weight_sum += lat.cos();
                }
            }
        }
        sum / weight_sum
    }

    #[test]
    fn sun_texture_has_no_baked_limb_darkening() {
        // Un assombrissement centre-bord déjà présent donnerait, vu du méridien central, une luminance décroissant avec
        // mu = cos(angle au centre) : avec u = 0,6, le rapport centre (mu > 0,9) sur bord (0,1 < mu < 0,3) vaudrait
        // (1 - u + u 0,95) / (1 - u + u 0,2) = 1,87. Mesuré : 1,06, non monotone (voir les bandes intermédiaires).
        let dir = crate::assets::shared_assets_dir()
            .expect("assets")
            .join("textures");
        let image = decode_png(&dir.join("sun_2k.png")).expect("sun_2k.png");
        let centre = sun_mean_in_mu_band(&image, 0.9, 1.01);
        let edge = sun_mean_in_mu_band(&image, 0.1, 0.3);
        let ratio = centre / edge;
        assert!(
            ratio < 1.25,
            "rapport centre/bord {ratio} : assombrissement déjà présent ?"
        );
        let bands: Vec<f64> = [(0.7, 0.9), (0.5, 0.7), (0.3, 0.5)]
            .iter()
            .map(|&(lo, hi)| sun_mean_in_mu_band(&image, lo, hi))
            .collect();
        assert!(
            !(centre > bands[0] && bands[0] > bands[1] && bands[1] > bands[2] && bands[2] > edge),
            "luminance monotone décroissante vers le bord : {centre} {bands:?} {edge}"
        );
    }

    #[test]
    fn mean_luminance_of_uniform_images() {
        let image = DecodedImage {
            width: 4,
            height: 4,
            rgba: vec![255; 4 * 4 * 4],
        };
        assert!((mean_luminance_srgb(&image) - 1.0).abs() < 1.0e-9);
        let grey = DecodedImage {
            width: 4,
            height: 4,
            rgba: [128, 128, 128, 255].repeat(16),
        };
        // 128 / 255 en sRGB vaut ~0,2158 en linéaire.
        assert!((mean_luminance_srgb(&grey) - 0.2158).abs() < 1.0e-3);
    }
}
