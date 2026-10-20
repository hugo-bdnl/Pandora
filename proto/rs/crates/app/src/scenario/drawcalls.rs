//! Scénario `drawcalls` (CA-28, spec § 4.3) : 10⁴ cubes dessinés par 10⁴ appels de dessin individuels (le
//! `GeometryRenderer` émet un `set_bind_group` + un `draw_indexed` par objet). La mesure est le temps CPU de
//! soumission par frame, colonne `cpu_submit_ms` de `frames.csv` : préparation des 10⁴ instances, enregistrement des
//! 10⁴ appels et soumission. Caméra fixe, aucun corps, aucune physique : le fil physique ne perturbe pas la mesure.
//!
//! Disposition : grille de 100 x 100 cubes de 0,4 m au pas de 0,5 m (50 m de côté) dans un plan à 60 m de la caméra,
//! caméra à l'origine regardant -Z : tous les cubes tiennent dans le champ vertical de 60°.

use glam::{DVec3, Quat, Vec3};
use pandora_coords::UniversePos;
use pandora_render::device::GpuContext;
use pandora_render::geometry::{MeshKind, TestObject};

use super::{Scenario, ScenarioContext, ScenarioFrame};
use crate::camera::Camera;
use crate::cli::Options;

/// Cubes par côté de la grille.
pub const GRID_SIDE: usize = 100;
/// Nombre total de cubes (= nombre d'appels de dessin).
pub const CUBE_COUNT: usize = GRID_SIDE * GRID_SIDE;
const PITCH_M: f64 = 0.5;
const CUBE_SIZE_M: f32 = 0.4;
const PLANE_DISTANCE_M: f64 = 60.0;

pub struct DrawcallsScenario {
    objects: Vec<TestObject>,
}

/// Fabrique appelée par `scenario/mod.rs`.
pub fn create(
    _options: &Options,
    _gpu: &GpuContext,
    _size: [u32; 2],
) -> Result<Box<dyn Scenario>, String> {
    Ok(Box::new(DrawcallsScenario::new()?))
}

impl DrawcallsScenario {
    pub fn new() -> Result<Self, String> {
        let rotation = Quat::from_rotation_y(0.4) * Quat::from_rotation_x(0.3);
        let half = (GRID_SIDE as f64 - 1.0) / 2.0;
        let mut objects = Vec::with_capacity(CUBE_COUNT);
        for row in 0..GRID_SIDE {
            for column in 0..GRID_SIDE {
                let offset = DVec3::new(
                    (column as f64 - half) * PITCH_M,
                    (row as f64 - half) * PITCH_M,
                    -PLANE_DISTANCE_M,
                );
                let hue = (row * GRID_SIDE + column) as f32 / CUBE_COUNT as f32;
                objects.push(TestObject {
                    mesh: MeshKind::Cube,
                    position: UniversePos::try_from_meters(offset)
                        .map_err(|e| format!("cube {row},{column} : {e}"))?,
                    rotation,
                    scale: Vec3::splat(CUBE_SIZE_M),
                    color: [0.2 + 0.7 * hue, 0.8 - 0.5 * hue, 0.4],
                    shaded: true,
                });
            }
        }
        Ok(Self { objects })
    }

    pub fn objects(&self) -> &[TestObject] {
        &self.objects
    }
}

impl Scenario for DrawcallsScenario {
    fn update(&mut self, ctx: &ScenarioContext<'_>) -> Result<ScenarioFrame, String> {
        let camera = Camera::new(UniversePos::ORIGIN, DVec3::NEG_Z, DVec3::Y, ctx.aspect());
        let mut frame = ScenarioFrame::new(camera.input(), self.objects.clone());
        frame.cam_distance_m = PLANE_DISTANCE_M;
        Ok(frame)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_are_ten_thousand_distinct_cubes() {
        let s = DrawcallsScenario::new().expect("grille");
        assert_eq!(s.objects().len(), 10_000);
        let mut cells: Vec<_> = s
            .objects()
            .iter()
            .map(|o| {
                (
                    o.position.offset_m[0].to_bits(),
                    o.position.offset_m[1].to_bits(),
                )
            })
            .collect();
        cells.sort_unstable();
        cells.dedup();
        assert_eq!(cells.len(), 10_000, "deux cubes superposés");
        assert!(s.objects().iter().all(|o| o.mesh == MeshKind::Cube));
    }

    #[test]
    fn the_whole_grid_is_inside_the_vertical_field() {
        // Demi-hauteur de la grille / distance < tan(30°).
        let half_height = (GRID_SIDE as f64 - 1.0) / 2.0 * PITCH_M + f64::from(CUBE_SIZE_M);
        assert!(half_height / PLANE_DISTANCE_M < 30.0_f64.to_radians().tan());
    }
}
