//! Scénario `drawcalls` (CA-14, CA-28) : 10⁴ cubes dessinés par 10⁴ appels de dessin individuels ; temps CPU de
//! soumission par frame (`cpu_submit_ms` de `frames.csv`, définition commune de CA-28 : de la préparation des
//! instances au retour de `queue.submit`, présentation exclue, construction de l'UI exclue). Scène sans corps ni
//! physique. Les cubes sont des `BodyDraw` de matériau `test:cube`, tous dessinés par la passe `planets` de R0.

use std::path::Path;

use pandora_app::{Driver, DriverContext, DriverFrame, DriverInfo, FrameState};
use pandora_coords::glam::{DQuat, DVec3};
use pandora_coords::{CameraView, DEFAULT_FOV_Y_RAD, UniversePos};
use pandora_render::BodyDraw;
use pandora_render::geometry::{MeshKind, test_material};

use crate::Options;

/// Cubes par côté de la grille.
pub const GRID_SIDE: usize = 100;
/// Nombre de cubes (= nombre d'appels de dessin).
pub const CUBE_COUNT: usize = GRID_SIDE * GRID_SIDE;
/// Pas de la grille (m) : spec 002 § 4.3, identique au prototype.
const PITCH_M: f64 = 0.5;
/// Arête d'un cube (m) ; `BodyDraw::radius_m` est la demi-arête pour un cube.
const CUBE_EDGE_M: f64 = 0.4;
/// Distance du plan de la grille à la caméra (m).
const PLANE_DISTANCE_M: f64 = 60.0;

pub struct DrawcallsDriver {
    cubes: Vec<BodyDraw>,
    camera: CameraView,
    warmup_s: f64,
    duration_s: f64,
}

/// Grille `GRID_SIDE x GRID_SIDE` de cubes de 0,4 m au pas de 0,5 m (50 m de côté) dans le plan z = -60 m, vue de
/// face (caméra à l'origine regardant -Z) : tous les cubes tiennent dans le champ vertical de 60°. Même géométrie,
/// même orientation et même dégradé de couleur que le prototype (`proto-departage-final`, `scenario/drawcalls.rs`).
fn build_cubes() -> Result<Vec<BodyDraw>, String> {
    let rotation = DQuat::from_rotation_y(0.4) * DQuat::from_rotation_x(0.3);
    let half = (GRID_SIDE as f64 - 1.0) / 2.0;
    let mut cubes = Vec::with_capacity(CUBE_COUNT);
    for row in 0..GRID_SIDE {
        for column in 0..GRID_SIDE {
            let index = row * GRID_SIDE + column;
            let hue = index as f64 / CUBE_COUNT as f64;
            let channel = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
            let position = UniversePos::try_from_meters(DVec3::new(
                (column as f64 - half) * PITCH_M,
                (row as f64 - half) * PITCH_M,
                -PLANE_DISTANCE_M,
            ))
            .map_err(|e| format!("cube {row},{column} : {e}"))?;
            cubes.push(BodyDraw {
                key: 3_000_000 + index as u64,
                position,
                radius_m: CUBE_EDGE_M / 2.0,
                orientation: rotation,
                material: test_material(
                    MeshKind::Cube,
                    [
                        channel(0.2 + 0.7 * hue),
                        channel(0.8 - 0.5 * hue),
                        channel(0.4),
                    ],
                    false,
                ),
                shape: None,
                emission: None,
                tint: None,
            });
        }
    }
    Ok(cubes)
}

impl DrawcallsDriver {
    pub fn new(options: &Options) -> Result<Self, String> {
        Ok(Self {
            cubes: build_cubes()?,
            camera: CameraView::looking_along(
                UniversePos::ORIGIN,
                DVec3::NEG_Z,
                DVec3::Y,
                DEFAULT_FOV_Y_RAD,
            ),
            warmup_s: options.warmup_s,
            duration_s: options.duration_s,
        })
    }
}

impl Driver for DrawcallsDriver {
    fn info(&self) -> DriverInfo {
        DriverInfo {
            scenario: "drawcalls".to_owned(),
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

    fn update(&mut self, _ctx: &DriverContext) -> Result<DriverFrame, String> {
        Ok(DriverFrame {
            camera: self.camera,
            extra_bodies: self.cubes.clone(),
            done: false,
            cam_altitude_m: PLANE_DISTANCE_M,
            clamped: false,
            capture: None,
        })
    }

    fn finish(&mut self, _out_dir: &Path) -> Result<(), String> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    fn options() -> Options {
        Options::parse_from(["pandora-lab", "--scenario", "drawcalls", "--out", "o"])
    }

    #[test]
    fn the_scene_has_ten_thousand_distinct_cubes_and_no_bodies() {
        let mut d = DrawcallsDriver::new(&options()).expect("grille");
        let ctx = DriverContext {
            frame_index: 0,
            wall_s: 0.0,
            viewport_px: [1920, 1080],
        };
        assert!(d.frame_state(&ctx).expect("état").objects.is_empty());
        let frame = d.update(&ctx).expect("frame");
        assert_eq!(frame.extra_bodies.len(), CUBE_COUNT);
        let mut keys: Vec<u64> = frame.extra_bodies.iter().map(|b| b.key).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), CUBE_COUNT);
        let mut cells: Vec<[u64; 2]> = frame
            .extra_bodies
            .iter()
            .map(|b| {
                [
                    b.position.offset_m.x.to_bits(),
                    b.position.offset_m.y.to_bits(),
                ]
            })
            .collect();
        cells.sort_unstable();
        cells.dedup();
        assert_eq!(cells.len(), CUBE_COUNT, "deux cubes superposés");
    }

    /// Spec 002 § 4.3 : cubes de 0,4 m au pas de 0,5 m (50 m de côté) dans un plan à 60 m, vus de face.
    #[test]
    fn the_grid_matches_the_prototype_geometry() {
        let cubes = build_cubes().expect("grille");
        assert!(cubes.iter().all(|c| c.radius_m == 0.2));
        assert!(cubes.iter().all(|c| c.position.offset_m.z == -60.0));
        let x = |c: &BodyDraw| c.position.offset_m.x;
        let y = |c: &BodyDraw| c.position.offset_m.y;
        assert_eq!((x(&cubes[0]), y(&cubes[0])), (-24.75, -24.75));
        assert_eq!((x(&cubes[1]), y(&cubes[1])), (-24.25, -24.75));
        assert_eq!(
            (x(&cubes[CUBE_COUNT - 1]), y(&cubes[CUBE_COUNT - 1])),
            (24.75, 24.75)
        );
        // Demi-hauteur de la grille + cube sur la distance < tan(30°) : tout est dans le champ vertical de 60°.
        let half_height = (GRID_SIDE as f64 - 1.0) / 2.0 * PITCH_M + CUBE_EDGE_M;
        assert!(half_height / PLANE_DISTANCE_M < 30.0_f64.to_radians().tan());
    }
}
