//! Scénario `jitter` (CA-23) : cube de 1 m à 10²⁶ m de l'origine, caméra fixe à 1 m. À chaque frame, la pose est
//! reconstruite depuis zéro, le masque du cube est rendu hors écran (blanc sur noir), relu, et son centroïde (px)
//! écrit dans `centroid.csv` : `frame,cx_px,cy_px`.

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

/// Distance du cube à l'origine de l'univers (m).
pub const CUBE_DISTANCE_M: f64 = 1.0e26;
/// Distance caméra - centre du cube (m).
pub const CAMERA_DISTANCE_M: f64 = 1.0;

pub struct JitterScenario {
    renderer: GeometryRenderer,
    target: OffscreenTarget,
    centroids: Vec<(u64, f64, f64)>,
}

/// Position du cube, reconstruite depuis des coordonnées métriques (aucune mémoire d'une frame à l'autre).
pub fn cube_position() -> UniversePos {
    UniversePos::from_meters(DVec3::new(
        CUBE_DISTANCE_M,
        -0.4 * CUBE_DISTANCE_M,
        0.25 * CUBE_DISTANCE_M,
    ))
}

/// Centroïde (px, centres de pixels) des pixels dont le canal rouge dépasse 127 ; `None` si masque vide.
pub fn mask_centroid(rgba: &[u8], width: u32) -> Option<(f64, f64)> {
    let (mut sx, mut sy, mut count) = (0.0, 0.0, 0u64);
    for (i, pixel) in rgba.as_chunks::<4>().0.iter().enumerate() {
        if pixel[0] > 127 {
            sx += f64::from(i as u32 % width) + 0.5;
            sy += f64::from(i as u32 / width) + 0.5;
            count += 1;
        }
    }
    (count > 0).then(|| (sx / count as f64, sy / count as f64))
}

impl JitterScenario {
    pub fn new(gpu: &GpuContext, size: [u32; 2]) -> Result<Self, String> {
        Ok(Self {
            renderer: GeometryRenderer::new(gpu, OFFSCREEN_FORMAT).map_err(|e| e.to_string())?,
            target: OffscreenTarget::new(&gpu.device, size),
            centroids: Vec::new(),
        })
    }

    fn cube(color: [f32; 3], shaded: bool) -> TestObject {
        TestObject {
            mesh: MeshKind::Cube,
            position: cube_position(),
            rotation: Quat::from_rotation_y(0.4) * Quat::from_rotation_x(0.3),
            scale: Vec3::ONE,
            color,
            shaded,
        }
    }
}

impl Scenario for JitterScenario {
    fn update(&mut self, ctx: &ScenarioContext<'_>) -> Result<ScenarioFrame, String> {
        let cube = cube_position();
        let direction = DVec3::new(0.7, 0.35, 0.62).normalize();
        let camera = look_at(
            cube.add(direction * CAMERA_DISTANCE_M),
            cube,
            DVec3::Y,
            ctx.aspect(),
        );
        let input = camera.input();

        let mask = self
            .target
            .render_and_read(
                ctx.gpu,
                &mut self.renderer,
                &input,
                &[Self::cube([1.0, 1.0, 1.0], false)],
                wgpu::Color::BLACK,
            )
            .map_err(|e| e.to_string())?;
        let (cx, cy) = mask_centroid(&mask, self.target.size()[0])
            .ok_or("masque du cube vide : le cube n'est pas visible")?;
        self.centroids.push((ctx.frame_index, cx, cy));

        Ok(ScenarioFrame {
            camera: input,
            objects: vec![Self::cube([0.85, 0.8, 0.3], true)],
            cam_altitude_m: 0.0,
            cam_distance_m: CAMERA_DISTANCE_M,
        })
    }

    fn finish(&mut self, out_dir: &Path) -> Result<(), String> {
        let mut csv = String::from("frame,cx_px,cy_px\n");
        for (frame, cx, cy) in &self.centroids {
            let _ = writeln!(csv, "{frame},{cx},{cy}");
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
        // Image 4x2 : pixels (1,0) et (3,1) allumés.
        let mut rgba = vec![0u8; 4 * 2 * 4];
        rgba[4] = 255;
        rgba[(4 + 3) * 4] = 255;
        let (cx, cy) = mask_centroid(&rgba, 4).expect("masque non vide");
        assert_eq!((cx, cy), (2.5, 1.0));
        assert!(mask_centroid(&[0; 16], 2).is_none());
    }

    #[test]
    fn camera_pose_is_rebuilt_identically_every_frame() {
        let pose = || {
            let cube = cube_position();
            cube.add(DVec3::new(0.7, 0.35, 0.62).normalize() * CAMERA_DISTANCE_M)
        };
        assert_eq!(pose(), pose());
        let relative = UniversePos::sub(pose(), cube_position()).length();
        assert!((relative - CAMERA_DISTANCE_M).abs() < 1.0e-3);
    }
}
