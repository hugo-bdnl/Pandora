//! Scénario `zfight` (CA-24) : deux quadrilatères parallèles distants de 1 m, vus à 10 m sous 30° (d'élévation par
//! rapport au plan), l'avant rouge, l'arrière bleu ; d'abord à l'origine (`origin`), puis à 10²⁶ m (`far`).
//! `zfight.csv` : `frame,phase,blue_px,red_px,footprint_px` = pixels bleus et rouges dans l'empreinte du quad rouge
//! (bord de 2 px exclu) et taille de cette empreinte. La couverture `red_px / footprint_px` doit atteindre
//! `MIN_RED_COVERAGE` (0,99), sinon la frame est un échec explicite (le zéro pixel bleu serait alors trompeur).
//!
//! L'empreinte du rouge est obtenue en rendant le quad rouge seul. La caméra est fixe dans chaque phase, l'empreinte
//! est donc calculée une fois par phase ; la pose et le rendu complet sont refaits à chaque frame. La bascule
//! `origin` -> `far` a lieu au milieu de la durée mesurée. Captures : `zfight-origin.png`, `zfight-far.png`.

use std::fmt::Write as _;
use std::path::Path;

use glam::{DVec3, Quat, Vec3};
use pandora_coords::UniversePos;
use pandora_render::device::GpuContext;
use pandora_render::geometry::{
    GeometryRenderer, MeshKind, OFFSCREEN_FORMAT, OffscreenTarget, TestObject,
};

use super::{Scenario, ScenarioContext, ScenarioFrame};
use crate::camera::look_at;
use crate::cli::Options;

const QUAD_SIZE_M: f32 = 6.0;
const GAP_M: f64 = 1.0;
const VIEW_DISTANCE_M: f64 = 10.0;
const ELEVATION_RAD: f64 = std::f64::consts::FRAC_PI_6;
const ERODE_PX: usize = 2;
const FAR_DISTANCE_M: f64 = 1.0e26;
/// Couverture rouge minimale exigée dans l'empreinte (§ 4.5).
pub const MIN_RED_COVERAGE: f64 = 0.99;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Origin,
    Far,
}

impl Phase {
    fn name(self) -> &'static str {
        match self {
            Self::Origin => "origin",
            Self::Far => "far",
        }
    }

    fn base(self) -> UniversePos {
        match self {
            Self::Origin => UniversePos::ORIGIN,
            Self::Far => UniversePos::from_meters(DVec3::new(
                FAR_DISTANCE_M,
                0.3 * FAR_DISTANCE_M,
                -0.6 * FAR_DISTANCE_M,
            )),
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct ZRow {
    frame: u64,
    phase: Phase,
    blue_px: u64,
    red_px: u64,
    footprint_px: u64,
}

/// Fabrique appelée par `scenario/mod.rs`.
pub fn create(
    options: &Options,
    gpu: &GpuContext,
    size: [u32; 2],
) -> Result<Box<dyn Scenario>, String> {
    Ok(Box::new(ZfightScenario::new(gpu, size, options)?))
}

pub struct ZfightScenario {
    renderer: GeometryRenderer,
    target: OffscreenTarget,
    switch_at_s: f64,
    footprint: Option<(Phase, Vec<bool>)>,
    rows: Vec<ZRow>,
    last_image: [Option<Vec<u8>>; 2],
}

fn quad(base: UniversePos, z_m: f64, color: [f32; 3]) -> TestObject {
    TestObject {
        mesh: MeshKind::Quad,
        position: base.add(DVec3::new(0.0, 0.0, z_m)),
        rotation: Quat::IDENTITY,
        scale: Vec3::new(QUAD_SIZE_M, QUAD_SIZE_M, 1.0),
        color,
        shaded: false,
    }
}

/// Pixel franchement bleu / rouge (couleurs pures non ombrées, sans anticrénelage).
fn is_blue(p: &[u8; 4]) -> bool {
    p[2] > 127 && p[0] < 64 && p[1] < 64
}

fn is_red(p: &[u8; 4]) -> bool {
    p[0] > 127 && p[1] < 64 && p[2] < 64
}

/// Érode un masque booléen de `radius` pixels (carré), séparable.
pub fn erode(mask: &[bool], width: usize, height: usize, radius: usize) -> Vec<bool> {
    let pass = |src: &[bool], horizontal: bool| {
        let mut out = vec![false; src.len()];
        for y in 0..height {
            for x in 0..width {
                let inside = if horizontal {
                    x >= radius
                        && x + radius < width
                        && (x - radius..=x + radius).all(|i| src[y * width + i])
                } else {
                    y >= radius
                        && y + radius < height
                        && (y - radius..=y + radius).all(|j| src[j * width + x])
                };
                out[y * width + x] = inside;
            }
        }
        out
    };
    pass(&pass(mask, true), false)
}

/// Nombre de pixels rouges de `image` (RGBA8) dans `footprint`.
pub fn count_red_in(image: &[u8], footprint: &[bool]) -> u64 {
    image
        .as_chunks::<4>()
        .0
        .iter()
        .zip(footprint)
        .filter(|(pixel, inside)| **inside && is_red(pixel))
        .count() as u64
}

/// Nombre de pixels bleus de `image` (RGBA8) dans `footprint`.
pub fn count_blue_in(image: &[u8], footprint: &[bool]) -> u64 {
    image
        .as_chunks::<4>()
        .0
        .iter()
        .zip(footprint)
        .filter(|(pixel, inside)| **inside && is_blue(pixel))
        .count() as u64
}

impl ZfightScenario {
    pub fn new(gpu: &GpuContext, size: [u32; 2], options: &Options) -> Result<Self, String> {
        Ok(Self {
            renderer: GeometryRenderer::new(gpu, OFFSCREEN_FORMAT).map_err(|e| e.to_string())?,
            target: OffscreenTarget::new(&gpu.device, size),
            switch_at_s: options.warmup_s + options.duration_s / 2.0,
            footprint: None,
            rows: Vec::new(),
            last_image: [None, None],
        })
    }

    fn camera_input(phase: Phase, aspect: f32) -> pandora_render::pass::CameraInput {
        let base = phase.base();
        let toward = DVec3::new(0.0, ELEVATION_RAD.cos(), -ELEVATION_RAD.sin());
        let position = base.add(-toward * VIEW_DISTANCE_M);
        look_at(position, base, DVec3::Z, aspect).input()
    }
}

impl Scenario for ZfightScenario {
    fn update(&mut self, ctx: &ScenarioContext<'_>) -> Result<ScenarioFrame, String> {
        let phase = if ctx.wall_s < self.switch_at_s {
            Phase::Origin
        } else {
            Phase::Far
        };
        let base = phase.base();
        let camera = Self::camera_input(phase, ctx.aspect());
        if self.target.size() != ctx.size {
            // Redimensionnement : cible recréée, empreinte invalidée.
            self.target = OffscreenTarget::new(&ctx.gpu.device, ctx.size);
            self.footprint = None;
        }
        let [w, h] = self.target.size().map(|v| v as usize);

        if self.footprint.as_ref().is_none_or(|(p, _)| *p != phase) {
            let red_only = self
                .target
                .render_and_read(
                    ctx.gpu,
                    &mut self.renderer,
                    &camera,
                    &[quad(base, 0.0, [1.0, 0.0, 0.0])],
                    wgpu::Color::BLACK,
                )
                .map_err(|e| e.to_string())?;
            let mask: Vec<bool> = red_only.as_chunks::<4>().0.iter().map(is_red).collect();
            self.footprint = Some((phase, erode(&mask, w, h, ERODE_PX)));
        }

        let objects = [
            quad(base, -GAP_M, [0.0, 0.0, 1.0]),
            quad(base, 0.0, [1.0, 0.0, 0.0]),
        ];
        let image = self
            .target
            .render_and_read(
                ctx.gpu,
                &mut self.renderer,
                &camera,
                &objects,
                wgpu::Color::BLACK,
            )
            .map_err(|e| e.to_string())?;
        let (_, footprint) = self.footprint.as_ref().ok_or("empreinte absente")?;
        let footprint_px = footprint.iter().filter(|b| **b).count() as u64;
        if footprint_px == 0 {
            return Err(format!(
                "frame {} : empreinte du quad rouge vide",
                ctx.frame_index
            ));
        }
        let blue_px = count_blue_in(&image, footprint);
        let red_px = count_red_in(&image, footprint);
        let coverage = red_px as f64 / footprint_px as f64;
        if coverage < MIN_RED_COVERAGE {
            return Err(format!(
                "frame {} ({}) : couverture rouge {coverage:.4} < {MIN_RED_COVERAGE} (rouge {red_px} / empreinte {footprint_px}, bleu {blue_px})",
                ctx.frame_index,
                phase.name()
            ));
        }
        self.rows.push(ZRow {
            frame: ctx.frame_index,
            phase,
            blue_px,
            red_px,
            footprint_px,
        });
        self.last_image[usize::from(phase == Phase::Far)] = Some(image);

        let mut frame = ScenarioFrame::new(camera, objects.to_vec());
        frame.cam_distance_m = VIEW_DISTANCE_M;
        Ok(frame)
    }

    fn finish(&mut self, out_dir: &Path) -> Result<(), String> {
        let mut csv = String::from("frame,phase,blue_px,red_px,footprint_px\n");
        for r in &self.rows {
            let _ = writeln!(
                csv,
                "{},{},{},{},{}",
                r.frame,
                r.phase.name(),
                r.blue_px,
                r.red_px,
                r.footprint_px
            );
        }
        let csv_path = out_dir.join("zfight.csv");
        std::fs::write(&csv_path, csv)
            .map_err(|e| format!("écriture de {} : {e}", csv_path.display()))?;
        let [w, h] = self.target.size();
        for (phase, image) in [Phase::Origin, Phase::Far]
            .into_iter()
            .zip(&self.last_image)
        {
            if let Some(pixels) = image {
                let path = out_dir.join(format!("zfight-{}.png", phase.name()));
                image::save_buffer(&path, pixels, w, h, image::ExtendedColorType::Rgba8)
                    .map_err(|e| format!("écriture de {} : {e}", path.display()))?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_is_declared() {}

    #[test]
    fn erosion_removes_a_border_of_the_requested_width() {
        let (w, h) = (10, 10);
        let mask = vec![true; w * h];
        let eroded = erode(&mask, w, h, 2);
        let kept = eroded.iter().filter(|b| **b).count();
        assert_eq!(kept, 6 * 6);
        assert!(eroded[2 * w + 2] && !eroded[w + 1]);
    }

    #[test]
    fn blue_pixels_are_counted_only_inside_the_footprint() {
        let image = [0, 0, 255, 255, 255, 0, 0, 255, 0, 0, 255, 255];
        assert_eq!(count_blue_in(&image, &[true, true, false]), 1);
        assert!(is_red(&[255, 0, 0, 255]) && !is_blue(&[255, 0, 0, 255]));
    }

    #[test]
    fn far_phase_is_far_from_the_origin() {
        assert!(Phase::Far.base().cell[0].abs() > 1_000_000_000);
        assert_eq!(Phase::Origin.base(), UniversePos::ORIGIN);
    }
}
