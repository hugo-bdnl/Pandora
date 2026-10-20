//! Scénario `jitter` (CA-23, § 4.5) : cube de 1 m à 10²⁶ m de la Terre, caméra fixe par rapport au cube. Le cube et la
//! caméra sont exprimés relativement à une référence qui CHANGE à chaque frame (position de la Terre fournie par la
//! source de corps, qui traverse des cellules) et leur pose est recalculée à chaque frame par `UniversePos::add` /
//! `sub`. Le masque du cube (blanc sur noir) est rendu hors écran, relu, et son centroïde (px) écrit dans
//! `centroid.csv` : `frame,cx_px,cy_px,mask_px`.
//!
//! Cadrage : la caméra est à 2,0 m du centre du cube (soit 1,0 à 1,5 m de ses faces) avec un champ vertical de 60° :
//! le cube tient entièrement dans l'image. Un masque vide, ou qui touche le bord de l'image (rogné, donc tremblement
//! sous-estimé), est un échec explicite.

use std::fmt::Write as _;
use std::path::Path;

use glam::{DVec3, Quat, Vec3};
use pandora_coords::UniversePos;
use pandora_render::device::GpuContext;
use pandora_render::geometry::{
    GeometryRenderer, MeshKind, OFFSCREEN_FORMAT, OffscreenTarget, TestObject,
};

use super::{Scenario, ScenarioContext, ScenarioFrame};
use crate::body_source::SceneBodies;
use crate::camera::look_at;
use crate::cli::Options;

/// Décalage du cube par rapport à la référence (m).
pub const CUBE_OFFSET_M: f64 = 1.0e26;
/// Distance caméra - centre du cube (m).
pub const CAMERA_DISTANCE_M: f64 = 2.0;

/// Une ligne de `centroid.csv`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CentroidRow {
    pub frame: u64,
    pub cx_px: f64,
    pub cy_px: f64,
    pub mask_px: u64,
}

pub struct JitterScenario {
    earth_index: usize,
    renderer: GeometryRenderer,
    target: OffscreenTarget,
    rows: Vec<CentroidRow>,
}

/// Fabrique appelée par `scenario/mod.rs`.
pub fn create(
    options: &Options,
    gpu: &GpuContext,
    size: [u32; 2],
) -> Result<Box<dyn Scenario>, String> {
    Ok(Box::new(JitterScenario::new(
        &SceneBodies::load(&options.scene)?,
        gpu,
        size,
    )?))
}

/// Axe fixe (unitaire) du décalage de 10²⁶ m.
fn offset_axis() -> DVec3 {
    DVec3::new(0.6, -0.48, 0.64).normalize()
}

/// Position du cube : référence courante + 10²⁶ m sur l'axe fixe.
pub fn cube_position(reference: UniversePos) -> Result<UniversePos, String> {
    reference
        .try_add(offset_axis() * CUBE_OFFSET_M)
        .map_err(|e| format!("cube : {e}"))
}

/// Mesure du masque : centroïde (px, centres de pixels) et nombre de pixels ; erreur si vide ou rogné par le bord.
pub fn mask_measure(rgba: &[u8], width: u32, height: u32) -> Result<(f64, f64, u64), String> {
    let (mut sx, mut sy, mut count) = (0.0, 0.0, 0u64);
    let mut touches_border = false;
    for (i, pixel) in rgba.as_chunks::<4>().0.iter().enumerate() {
        if pixel[0] > 127 {
            let (x, y) = (i as u32 % width, i as u32 / width);
            touches_border |= x == 0 || y == 0 || x + 1 == width || y + 1 == height;
            sx += f64::from(x) + 0.5;
            sy += f64::from(y) + 0.5;
            count += 1;
        }
    }
    if count == 0 {
        return Err("masque du cube vide : le cube n'est pas visible".to_string());
    }
    if touches_border {
        return Err("masque du cube rogné par le bord de l'image : cadrage invalide".to_string());
    }
    Ok((sx / count as f64, sy / count as f64, count))
}

impl JitterScenario {
    pub fn new(scene: &SceneBodies, gpu: &GpuContext, size: [u32; 2]) -> Result<Self, String> {
        let earth_index = scene
            .index_of("earth")
            .ok_or("corps `earth` absent de la scène")?;
        Ok(Self {
            earth_index,
            renderer: GeometryRenderer::new(gpu, OFFSCREEN_FORMAT).map_err(|e| e.to_string())?,
            target: OffscreenTarget::new(&gpu.device, size),
            rows: Vec::new(),
        })
    }

    fn cube(position: UniversePos, color: [f32; 3], shaded: bool) -> TestObject {
        TestObject {
            mesh: MeshKind::Cube,
            position,
            rotation: Quat::from_rotation_y(0.4) * Quat::from_rotation_x(0.3),
            scale: Vec3::ONE,
            color,
            shaded,
        }
    }
}

impl Scenario for JitterScenario {
    fn update(&mut self, ctx: &ScenarioContext<'_>) -> Result<ScenarioFrame, String> {
        if self.target.size() != ctx.size {
            // Redimensionnement : cible hors écran recréée à la taille courante.
            self.target = OffscreenTarget::new(&ctx.gpu.device, ctx.size);
        }
        // Référence qui change à chaque frame : la Terre à l'instant présenté.
        let earth_m = ctx
            .positions_m
            .get(self.earth_index)
            .ok_or("position de la Terre absente")?;
        let reference = UniversePos::try_from_meters(DVec3::from_array(*earth_m))
            .map_err(|e| format!("terre : {e}"))?;
        let cube = cube_position(reference)?;
        let direction = DVec3::new(0.7, 0.35, 0.62).normalize();
        let eye = cube
            .try_add(direction * CAMERA_DISTANCE_M)
            .map_err(|e| format!("caméra : {e}"))?;
        let camera = look_at(eye, cube, DVec3::Y, ctx.aspect());
        let input = camera.input();

        let mask = self
            .target
            .render_and_read(
                ctx.gpu,
                &mut self.renderer,
                &input,
                &[Self::cube(cube, [1.0, 1.0, 1.0], false)],
                wgpu::Color::BLACK,
            )
            .map_err(|e| e.to_string())?;
        let [width, height] = self.target.size();
        let (cx_px, cy_px, mask_px) = mask_measure(&mask, width, height)
            .map_err(|e| format!("frame {} : {e}", ctx.frame_index))?;
        self.rows.push(CentroidRow {
            frame: ctx.frame_index,
            cx_px,
            cy_px,
            mask_px,
        });

        let mut frame = ScenarioFrame::new(input, vec![Self::cube(cube, [0.85, 0.8, 0.3], true)]);
        frame.cam_distance_m = CAMERA_DISTANCE_M;
        Ok(frame)
    }

    fn finish(&mut self, out_dir: &Path) -> Result<(), String> {
        let mut csv = String::from("frame,cx_px,cy_px,mask_px\n");
        for r in &self.rows {
            let _ = writeln!(csv, "{},{},{},{}", r.frame, r.cx_px, r.cy_px, r.mask_px);
        }
        let path = out_dir.join("centroid.csv");
        std::fs::write(&path, csv).map_err(|e| format!("écriture de {} : {e}", path.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_is_declared() {}

    #[test]
    fn centroid_of_a_known_mask() {
        // Image 6x4 : pixels (2,1) et (4,2) allumés (loin du bord).
        let mut rgba = vec![0u8; 6 * 4 * 4];
        rgba[(6 + 2) * 4] = 255;
        rgba[(2 * 6 + 4) * 4] = 255;
        let (cx, cy, n) = mask_measure(&rgba, 6, 4).expect("masque non vide");
        assert_eq!((cx, cy, n), (3.5, 2.0, 2));
    }

    #[test]
    fn empty_and_clipped_masks_fail() {
        assert!(mask_measure(&[0; 6 * 4 * 4], 6, 4).is_err());
        let mut rgba = vec![0u8; 6 * 4 * 4];
        rgba[0] = 255; // pixel (0,0) : touche le bord
        assert!(mask_measure(&rgba, 6, 4).is_err());
    }

    #[test]
    fn the_cube_lies_at_1e26_m_from_a_moving_reference() {
        let source = SceneBodies::load("r1").expect("scène r1");
        let earth = source.index_of("earth").expect("terre");
        let at = |t: f64| {
            let r = UniversePos::from_meters(DVec3::from_array(
                source.kinematic_position_for_tests(earth, t),
            ));
            (r, cube_position(r).expect("cube"))
        };
        let (r0, c0) = at(source.epoch_tdb_s());
        let (r1, c1) = at(source.epoch_tdb_s() + 3.0e7);
        assert_ne!(r0, r1);
        for (r, c) in [(r0, c0), (r1, c1)] {
            let d = UniversePos::sub(c, r).length();
            assert!((d / 1.0e26 - 1.0).abs() < 1.0e-12);
        }
    }

    #[test]
    fn camera_pose_keeps_a_constant_offset_from_the_cube() {
        let cube = cube_position(UniversePos::from_meters(DVec3::new(
            1.0e11, 2.0e10, -3.0e10,
        )))
        .expect("cube");
        let eye = cube.add(DVec3::new(0.7, 0.35, 0.62).normalize() * CAMERA_DISTANCE_M);
        let relative = UniversePos::sub(eye, cube).length();
        assert!((relative - CAMERA_DISTANCE_M).abs() < 1.0e-3);
    }
}
