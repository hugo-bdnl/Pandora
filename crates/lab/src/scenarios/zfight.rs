//! Scénario `zfight` (CA-67, spec 002 § 4.3 et § 4.5) : deux quadrilatères parallèles distants de 1 m, vus à 10 m sous
//! 30° d'élévation par rapport au plan, l'avant rouge, l'arrière bleu ; d'abord à l'origine (`origin`), puis à 10²⁶ m
//! (`far`). `zfight.csv` : `frame,phase,blue_px,red_px,footprint_px` = pixels bleus et rouges dans l'empreinte du quad
//! rouge (bord de 2 px exclu) et taille de cette empreinte. La couverture `red_px / footprint_px` doit atteindre
//! `MIN_RED_COVERAGE` (0,99), sinon la frame est un échec explicite (le zéro pixel bleu serait alors trompeur).
//!
//! L'empreinte du rouge est obtenue en rendant le quad rouge seul. La caméra est fixe dans chaque phase, l'empreinte
//! est donc calculée une fois par phase ; la pose et le rendu complet sont refaits à chaque frame. La bascule
//! `origin` -> `far` a lieu à `warmup_s + duration_s / 2`. Captures : `zfight-origin.png`, `zfight-far.png`.
//! Les quadrilatères sont des `BodyDraw` de matériau `test:quad` (côté 6 m, couleur unie).

use std::fmt::Write as _;
use std::path::Path;

use pandora_app::{Driver, DriverContext, DriverFrame, DriverInfo, FrameState};
use pandora_coords::glam::{DQuat, DVec3};
use pandora_coords::{CameraView, DEFAULT_FOV_Y_RAD, UniversePos};
use pandora_render::BodyDraw;
use pandora_render::device::{GpuContext, create_instance};
use pandora_render::geometry::{
    Clear, GeometryRenderer, MeshKind, OFFSCREEN_FORMAT, OffscreenTarget, test_material,
};
use pandora_render::pass::CameraInput;
use pandora_render::validation;

use crate::Options;

const QUAD_HALF_SIZE_M: f64 = 3.0;
const GAP_M: f64 = 1.0;
const VIEW_DISTANCE_M: f64 = 10.0;
const ELEVATION_RAD: f64 = std::f64::consts::FRAC_PI_6;
const ERODE_PX: usize = 2;
const FAR_DISTANCE_M: f64 = 1.0e26;
/// Couverture rouge minimale exigée dans l'empreinte (§ 4.5).
pub const MIN_RED_COVERAGE: f64 = 0.99;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Origin,
    Far,
}

impl Phase {
    pub fn name(self) -> &'static str {
        match self {
            Self::Origin => "origin",
            Self::Far => "far",
        }
    }

    pub fn base(self) -> UniversePos {
        match self {
            Self::Origin => UniversePos::ORIGIN,
            Self::Far => UniversePos::try_from_meters(DVec3::new(
                FAR_DISTANCE_M,
                0.3 * FAR_DISTANCE_M,
                -0.6 * FAR_DISTANCE_M,
            ))
            .unwrap_or(UniversePos::ORIGIN),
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

fn quad(base: UniversePos, z_m: f64, rgb: [u8; 3]) -> Result<BodyDraw, String> {
    Ok(BodyDraw {
        key: 2_000_000 + u64::from(rgb[0]),
        position: base
            .try_add(DVec3::new(0.0, 0.0, z_m))
            .map_err(|e| format!("quad : {e}"))?,
        radius_m: QUAD_HALF_SIZE_M,
        orientation: DQuat::IDENTITY,
        material: test_material(MeshKind::Quad, rgb, true),
        shape: None,
        emission: None,
        tint: None,
    })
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

/// Nombre de pixels de `image` (RGBA8) dans `footprint` qui satisfont `pred`.
fn count_in(image: &[u8], footprint: &[bool], pred: fn(&[u8; 4]) -> bool) -> u64 {
    image
        .as_chunks::<4>()
        .0
        .iter()
        .zip(footprint)
        .filter(|(pixel, inside)| **inside && pred(pixel))
        .count() as u64
}

pub struct ZfightDriver {
    gpu: GpuContext,
    renderer: GeometryRenderer,
    target: OffscreenTarget,
    warmup_s: f64,
    duration_s: f64,
    switch_at_s: f64,
    footprint: Option<(Phase, Vec<bool>)>,
    rows: Vec<ZRow>,
    last_image: [Option<Vec<u8>>; 2],
}

impl ZfightDriver {
    pub fn new(options: &Options) -> Result<Self, String> {
        Self::with_size(
            options.warmup_s,
            options.duration_s,
            options.validation,
            [1920, 1080],
        )
    }

    fn with_size(
        warmup_s: f64,
        duration_s: f64,
        validation_on: bool,
        size: [u32; 2],
    ) -> Result<Self, String> {
        if validation_on {
            validation::install();
        }
        let gpu =
            GpuContext::new(create_instance(validation_on), None).map_err(|e| e.to_string())?;
        let renderer = GeometryRenderer::new(&gpu, OFFSCREEN_FORMAT).map_err(|e| e.to_string())?;
        let target = OffscreenTarget::new(&gpu.device, size);
        Ok(Self {
            gpu,
            renderer,
            target,
            warmup_s,
            duration_s,
            switch_at_s: warmup_s + duration_s / 2.0,
            footprint: None,
            rows: Vec::new(),
            last_image: [None, None],
        })
    }

    fn phase_at(&self, wall_s: f64) -> Phase {
        if wall_s < self.switch_at_s {
            Phase::Origin
        } else {
            Phase::Far
        }
    }

    fn camera(phase: Phase) -> CameraView {
        let base = phase.base();
        let toward = DVec3::new(0.0, ELEVATION_RAD.cos(), -ELEVATION_RAD.sin());
        let position = base.try_add(-toward * VIEW_DISTANCE_M).unwrap_or(base);
        CameraView::looking_along(position, toward, DVec3::Z, DEFAULT_FOV_Y_RAD)
    }

    /// Une frame de mesure : empreinte (une fois par phase), rendu complet, comptage.
    pub fn measure_frame(
        &mut self,
        frame_index: u64,
        phase: Phase,
        size: [u32; 2],
    ) -> Result<(), String> {
        if self.target.size() != size {
            self.target = OffscreenTarget::new(&self.gpu.device, size);
            self.footprint = None;
        }
        let [w, h] = size.map(|v| v as usize);
        let base = phase.base();
        let camera = CameraInput::from_view(&Self::camera(phase), size[0] as f32 / size[1] as f32);
        if self.footprint.as_ref().is_none_or(|(p, _)| *p != phase) {
            let red_only = self
                .target
                .render_and_read(
                    &self.gpu,
                    &mut self.renderer,
                    &camera,
                    &[quad(base, 0.0, [255, 0, 0])?],
                    Clear::BLACK,
                )
                .map_err(|e| e.to_string())?;
            let mask: Vec<bool> = red_only.as_chunks::<4>().0.iter().map(is_red).collect();
            self.footprint = Some((phase, erode(&mask, w, h, ERODE_PX)));
        }
        let objects = [
            quad(base, -GAP_M, [0, 0, 255])?,
            quad(base, 0.0, [255, 0, 0])?,
        ];
        let image = self
            .target
            .render_and_read(
                &self.gpu,
                &mut self.renderer,
                &camera,
                &objects,
                Clear::BLACK,
            )
            .map_err(|e| e.to_string())?;
        let (_, footprint) = self.footprint.as_ref().ok_or("empreinte absente")?;
        let footprint_px = footprint.iter().filter(|b| **b).count() as u64;
        if footprint_px == 0 {
            return Err(format!(
                "frame {frame_index} : empreinte du quad rouge vide"
            ));
        }
        let (blue_px, red_px) = (
            count_in(&image, footprint, is_blue),
            count_in(&image, footprint, is_red),
        );
        let coverage = red_px as f64 / footprint_px as f64;
        if coverage < MIN_RED_COVERAGE {
            return Err(format!(
                "frame {frame_index} ({}) : couverture rouge {coverage:.4} < {MIN_RED_COVERAGE} (rouge {red_px} / empreinte {footprint_px}, bleu {blue_px})",
                phase.name()
            ));
        }
        if self.rows.last().is_some_and(|r| r.frame == frame_index) {
            self.rows.pop();
        }
        self.rows.push(ZRow {
            frame: frame_index,
            phase,
            blue_px,
            red_px,
            footprint_px,
        });
        self.last_image[usize::from(phase == Phase::Far)] = Some(image);
        Ok(())
    }

    fn blue_total(&self, phase: Phase) -> u64 {
        self.rows
            .iter()
            .filter(|r| r.phase == phase)
            .map(|r| r.blue_px)
            .sum()
    }
}

impl Driver for ZfightDriver {
    fn info(&self) -> DriverInfo {
        DriverInfo {
            scenario: "zfight".to_owned(),
            warmup_s: self.warmup_s,
            duration_s: self.duration_s,
        }
    }

    fn fixed_time_tdb_s(&self) -> Option<f64> {
        Some(0.0)
    }

    fn frame_state(&mut self, _ctx: &DriverContext) -> Result<FrameState, String> {
        Ok(FrameState {
            t_tdb_s: 0.0,
            objects: Vec::new(),
            test_mass_positions: Vec::new(),
            fidelity_by_region: Vec::new(),
        })
    }

    fn update(&mut self, ctx: &DriverContext) -> Result<DriverFrame, String> {
        let phase = self.phase_at(ctx.wall_s);
        self.measure_frame(ctx.frame_index, phase, ctx.viewport_px)?;
        let base = phase.base();
        Ok(DriverFrame {
            camera: Self::camera(phase),
            extra_bodies: vec![
                quad(base, -GAP_M, [0, 0, 255])?,
                quad(base, 0.0, [255, 0, 0])?,
            ],
            done: false,
            cam_altitude_m: VIEW_DISTANCE_M,
            clamped: false,
            capture: None,
        })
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
        for phase in [Phase::Origin, Phase::Far] {
            println!(
                "PANDORA_ZFIGHT phase={} blue_px_total={}",
                phase.name(),
                self.blue_total(phase)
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
                pandora_app::png::write_rgba(&path, w, h, pixels)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn erosion_removes_a_border_of_the_requested_width() {
        let (w, h) = (10, 10);
        let eroded = erode(&vec![true; w * h], w, h, 2);
        assert_eq!(eroded.iter().filter(|b| **b).count(), 6 * 6);
        assert!(eroded[2 * w + 2] && !eroded[w + 1]);
    }

    #[test]
    fn blue_pixels_are_counted_only_inside_the_footprint() {
        let image = [0, 0, 255, 255, 255, 0, 0, 255, 0, 0, 255, 255];
        assert_eq!(count_in(&image, &[true, true, false], is_blue), 1);
        assert!(is_red(&[255, 0, 0, 255]) && !is_blue(&[255, 0, 0, 255]));
    }

    #[test]
    fn far_phase_is_far_from_the_origin() {
        assert!(Phase::Far.base().cell[0].abs() > 1_000_000_000);
        assert_eq!(Phase::Origin.base(), UniversePos::ORIGIN);
    }

    /// CA-67 : 0 pixel bleu dans l'empreinte du rouge, à l'origine ET à 10²⁶ m, avec une couverture rouge >= 0,99
    /// (sinon `measure_frame` échoue : le zéro ne serait pas probant).
    #[test]
    fn no_blue_pixel_at_the_origin_nor_at_1e26_m() {
        let mut d = ZfightDriver::with_size(0.0, 1.0, false, [640, 360]).expect("GPU requis");
        for (i, phase) in [Phase::Origin, Phase::Far].into_iter().enumerate() {
            for frame in 0..8 {
                d.measure_frame(i as u64 * 8 + frame, phase, [640, 360])
                    .expect("mesure valide");
            }
            let row = d
                .rows
                .iter()
                .rev()
                .find(|r| r.phase == phase)
                .expect("ligne");
            println!(
                "CA-67 zfight {} : bleu {} px, rouge {} px, empreinte {} px",
                phase.name(),
                d.blue_total(phase),
                row.red_px,
                row.footprint_px
            );
            assert_eq!(
                d.blue_total(phase),
                0,
                "pixels bleus en phase {}",
                phase.name()
            );
            assert!(row.footprint_px > 1000);
        }
    }

    /// Contrôle négatif : si le quad bleu est AU MÊME plan que le rouge (écart nul), le critère n'est pas satisfait.
    /// Ici : écart nul à 10²⁶ m en f32 non relatif impossible ; on vérifie plutôt que le compteur voit du bleu quand
    /// le quad bleu est DEVANT le rouge (le critère détecte bien ce qu'il doit détecter).
    #[test]
    fn the_blue_counter_detects_a_blue_quad_in_front() {
        let mut d = ZfightDriver::with_size(0.0, 1.0, false, [640, 360]).expect("GPU requis");
        let size = [640, 360];
        d.measure_frame(0, Phase::Origin, size).expect("empreinte");
        let (_, footprint) = d.footprint.clone().expect("empreinte");
        let camera = CameraInput::from_view(&ZfightDriver::camera(Phase::Origin), 640.0 / 360.0);
        let base = Phase::Origin.base();
        let objects = [
            quad(base, 0.0, [255, 0, 0]).expect("quad"),
            quad(base, 0.5, [0, 0, 255]).expect("quad"),
        ];
        let image = d
            .target
            .render_and_read(&d.gpu, &mut d.renderer, &camera, &objects, Clear::BLACK)
            .expect("rendu");
        assert!(count_in(&image, &footprint, is_blue) > 1000);
    }
}
