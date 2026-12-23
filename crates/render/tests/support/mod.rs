//! Outils communs des tests GPU du lot R2 : rendu du graphe complet hors écran, relecture du tampon HDR et de l'image
//! finale, flux intégré d'une image (somme de la luminance x angle solide des pixels).

#![allow(dead_code, clippy::disallowed_methods)]

pub mod eclipse;
pub mod eclipse_scene;
pub mod imgdiff;
pub mod pairs;
pub mod png_ref;
pub mod scene;
pub mod shadow_kernel;
pub mod t0;

use glam::DVec3;
use pandora_coords::{CameraView, UniversePos};
use pandora_render::device::{GpuContext, SWAPCHAIN_FORMAT, create_instance};
use pandora_render::frame_graph::{FrameGraph, ScreenCapture};
use pandora_render::pass::{CameraInput, FrameInputs};
use pandora_render::{RenderFrame, validation};

pub fn context() -> GpuContext {
    validation::install();
    GpuContext::new(create_instance(true), None).expect("adaptateur Vulkan requis")
}

/// Forme de Saturne (lot 2c : la forme passe par `BodyDraw::shape`, plus de table dans le rendu) : pck00011 `BODY699_RADII`
/// (60 268 / 54 364 km) et rayon des données (58 232 km, `bodies.json`) ; `radius_m` : rayon de la simulation.
pub fn saturn_shape(radius_m: f64) -> Option<pandora_render::shape::BodyShape> {
    pandora_render::shape::BodyShape::from_pck(60_268.0e3, 54_364.0e3, 58_232.0e3, radius_m)
}

pub fn pos(v: DVec3) -> UniversePos {
    UniversePos::try_from_meters(v).expect("position finie")
}

/// Conversion binary16 -> f32.
pub fn f16_to_f32(bits: u16) -> f32 {
    let sign = if bits & 0x8000 != 0 { -1.0 } else { 1.0 };
    let exp = i32::from((bits >> 10) & 0x1f);
    let frac = f32::from(bits & 0x3ff);
    match exp {
        0 => sign * frac * 2f32.powi(-24),
        31 => {
            if frac == 0.0 {
                sign * f32::INFINITY
            } else {
                f32::NAN
            }
        }
        _ => sign * (1.0 + frac / 1024.0) * 2f32.powi(exp - 15),
    }
}

pub struct Rendered {
    pub size: [u32; 2],
    /// Tampon HDR, RGBA, ligne par ligne.
    pub hdr: Vec<[f32; 4]>,
    /// Image finale RGBA8 (après tonemapping, avant l'interface).
    pub rgba: Vec<u8>,
}

impl Rendered {
    pub fn hdr_at(&self, x: u32, y: u32) -> [f32; 4] {
        self.hdr[(y * self.size[0] + x) as usize]
    }

    pub fn rgba_at(&self, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * self.size[0] + x) * 4) as usize;
        [
            self.rgba[i],
            self.rgba[i + 1],
            self.rgba[i + 2],
            self.rgba[i + 3],
        ]
    }

    /// Pixel (x, y) du maximum de luminance du tampon HDR.
    pub fn hdr_argmax(&self) -> (u32, u32, f32) {
        let mut best = (0, 0, f32::MIN);
        for y in 0..self.size[1] {
            for x in 0..self.size[0] {
                let p = self.hdr_at(x, y);
                let l = 0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2];
                if l > best.2 {
                    best = (x, y, l);
                }
            }
        }
        best
    }

    /// Éclairement (lux) intégré sur l'image : somme de la luminance x angle solide du pixel, divisée par la
    /// pré-exposition. `fov_y_rad` : champ vertical de la caméra.
    pub fn integrated_illuminance_lux(&self, fov_y_rad: f64) -> f64 {
        let (w, h) = (f64::from(self.size[0]), f64::from(self.size[1]));
        let tan_y = (fov_y_rad * 0.5).tan();
        let tan_x = tan_y * w / h;
        let mut total = 0.0;
        for y in 0..self.size[1] {
            let ty = (1.0 - 2.0 * (f64::from(y) + 0.5) / h) * tan_y;
            for x in 0..self.size[0] {
                let p = self.hdr_at(x, y);
                let l = f64::from(0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2]);
                if l == 0.0 {
                    continue;
                }
                let tx = (2.0 * (f64::from(x) + 0.5) / w - 1.0) * tan_x;
                let omega =
                    (2.0 * tan_x / w) * (2.0 * tan_y / h) / (1.0 + tx * tx + ty * ty).powf(1.5);
                total += l * omega;
            }
        }
        total / pandora_render::photometry::HDR_PRE_EXPOSURE
    }
}

/// Un graphe complet et sa cible hors écran.
pub struct Harness {
    pub gpu: GpuContext,
    pub graph: FrameGraph,
    pub size: [u32; 2],
    target: wgpu::Texture,
    view: wgpu::TextureView,
    screen: ScreenCapture,
    frame_index: u64,
}

impl Harness {
    pub fn new(size: [u32; 2], assets: Option<&std::path::Path>) -> Self {
        Self::with_atmosphere(size, assets, pandora_render::atmosphere::EARTH)
    }

    /// Comme `new`, avec une atmosphère de paramètres donnés (B6 : contrôle à albédo du sol nul).
    pub fn with_atmosphere(
        size: [u32; 2],
        assets: Option<&std::path::Path>,
        def: pandora_render::atmosphere::AtmosphereDef,
    ) -> Self {
        let gpu = context();
        let graph = FrameGraph::with_atmosphere(&gpu, size, assets, def).expect("graphe");
        let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("offscreen"),
            size: wgpu::Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: SWAPCHAIN_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        let screen = ScreenCapture::new(&gpu.device, size);
        Self {
            gpu,
            graph,
            size,
            target,
            view,
            screen,
            frame_index: 0,
        }
    }

    /// Fixe l'indice de la prochaine image. Il ne sert qu'à la phase du tramage : un graphe neuf reproduit ainsi au bit près
    /// une capture faite au même rang d'une série.
    pub fn start_at_frame(&mut self, frame_index: u64) {
        self.frame_index = frame_index;
    }

    /// Rend `frame` avec le graphe complet (temps mural constant : l'exposition saute à sa valeur) et relit le tampon HDR
    /// et l'image finale.
    pub fn render(&mut self, frame: &RenderFrame<'_>) -> Rendered {
        let aspect = self.size[0] as f32 / self.size[1] as f32;
        let inputs = FrameInputs {
            frame_index: self.frame_index,
            wall_time_s: 0.0,
            camera: CameraInput::from_view(&frame.camera, aspect),
            frame,
        };
        self.frame_index += 1;
        let recorded = self.graph.record(
            &self.gpu,
            &inputs,
            &self.view,
            Some((&self.target, &self.screen)),
            &mut |_slot| {},
        );
        let _ = self.graph.submit(&self.gpu, recorded);
        let rgba = self.screen.read_rgba(&self.gpu).expect("relecture");
        let hdr = self.read_hdr();
        Rendered {
            size: self.size,
            hdr,
            rgba,
        }
    }

    /// Rend une frame sans aucune relecture (chemin de frame du produit) et retourne les résultats GPU devenus
    /// disponibles. Le temps mural est celui de l'appelant.
    pub fn submit_only(
        &mut self,
        frame: &RenderFrame<'_>,
        wall_time_s: f64,
    ) -> pandora_render::frame_graph::FrameReport {
        let aspect = self.size[0] as f32 / self.size[1] as f32;
        let inputs = FrameInputs {
            frame_index: self.frame_index,
            wall_time_s,
            camera: CameraInput::from_view(&frame.camera, aspect),
            frame,
        };
        self.frame_index += 1;
        let recorded = self
            .graph
            .record(&self.gpu, &inputs, &self.view, None, &mut |_slot| {});
        self.graph.submit(&self.gpu, recorded)
    }

    fn read_hdr(&self) -> Vec<[f32; 4]> {
        let [w, h] = self.size;
        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let format = self.graph.hdr_texture().format();
        let bytes_per_px: u32 = match format {
            wgpu::TextureFormat::Rgba16Float => 8,
            wgpu::TextureFormat::Rgba32Float => 16,
            other => panic!("format HDR inattendu : {other:?}"),
        };
        let padded = (w * bytes_per_px).div_ceil(align) * align;
        let buffer = self.gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("hdr-readback"),
            size: u64::from(padded) * u64::from(h),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        encoder.copy_texture_to_buffer(
            self.graph.hdr_texture().as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded),
                    rows_per_image: Some(h),
                },
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        self.gpu.queue.submit([encoder.finish()]);
        let (tx, rx) = std::sync::mpsc::channel();
        buffer.slice(..).map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        self.gpu
            .device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("attente");
        rx.recv().expect("canal").expect("mappage");
        let mapped = buffer.slice(..).get_mapped_range().expect("plage");
        let mut out = Vec::with_capacity((w * h) as usize);
        for y in 0..h as usize {
            let start = y * padded as usize;
            let row = &mapped[start..start + (w * bytes_per_px) as usize];
            for px in row.chunks_exact(bytes_per_px as usize) {
                out.push(if bytes_per_px == 8 {
                    let c = |i: usize| f16_to_f32(u16::from_le_bytes([px[2 * i], px[2 * i + 1]]));
                    [c(0), c(1), c(2), c(3)]
                } else {
                    let c = |i: usize| {
                        f32::from_le_bytes([px[4 * i], px[4 * i + 1], px[4 * i + 2], px[4 * i + 3]])
                    };
                    [c(0), c(1), c(2), c(3)]
                });
            }
        }
        drop(mapped);
        buffer.unmap();
        out
    }
}

/// Caméra en `from`, regard vers `target`, haut +Y, champ vertical `fov_y_rad`.
pub fn camera(from: DVec3, target: DVec3, fov_y_rad: f64) -> CameraView {
    CameraView::looking_along(pos(from), target - from, DVec3::Y, fov_y_rad)
}
