//! Scénario `path` : caméra ancrée à la Terre, direction fixe ICRF, altitude `h(t) = 2 m × (5·10²⁵)^u(t)` avec
//! `u(t) = (1 − cos(2π t / 60 s)) / 2`, regard vers le centre de la Terre. La pose est recalculée à chaque frame depuis
//! la position COURANTE de la Terre et `t` (aucune intégration, donc aucune dérive : CA-22).

use glam::{DVec3, Quat, Vec3};
use pandora_coords::UniversePos;
use pandora_render::device::GpuContext;
use pandora_render::geometry::{MeshKind, TestObject};

use super::{Scenario, ScenarioContext, ScenarioFrame, solar_bodies};
use crate::body_source::SceneBodies;
use crate::camera::Camera;
use crate::cli::Options;

/// Période du va-et-vient (s).
pub const PERIOD_S: f64 = 60.0;
/// Altitude minimale (m) et rapport d'altitude (10²⁶ / 2).
pub const MIN_ALTITUDE_M: f64 = 2.0;
pub const ALTITUDE_RATIO: f64 = 5.0e25;

pub struct PathScenario {
    scene: SceneBodies,
    earth_index: usize,
    earth_radius_m: f64,
    /// Direction fixe ICRF (unitaire) du centre de la Terre vers la caméra.
    direction: DVec3,
}

/// `u(t)` du cahier des charges.
pub fn u_of_t(t_s: f64) -> f64 {
    (1.0 - (std::f64::consts::TAU * t_s / PERIOD_S).cos()) / 2.0
}

/// Altitude `h(t)` en mètres.
pub fn altitude_m(t_s: f64) -> f64 {
    MIN_ALTITUDE_M * ALTITUDE_RATIO.powf(u_of_t(t_s))
}

/// Fabrique appelée par `scenario/mod.rs`.
pub fn create(
    options: &Options,
    _gpu: &GpuContext,
    _size: [u32; 2],
) -> Result<Box<dyn Scenario>, String> {
    Ok(Box::new(PathScenario::new(SceneBodies::load(
        &options.scene,
    )?)?))
}

impl PathScenario {
    pub fn new(scene: SceneBodies) -> Result<Self, String> {
        let earth_index = scene
            .index_of("earth")
            .ok_or("corps `earth` absent de la scène")?;
        let earth_radius_m = scene.bodies()[earth_index].radius_m;
        Ok(Self {
            scene,
            earth_index,
            earth_radius_m,
            direction: DVec3::new(0.8, 0.5, 0.33).normalize(),
        })
    }

    /// Position de la Terre parmi les positions courantes fournies par la source.
    pub fn earth_at(&self, positions_m: &[[f64; 3]]) -> Result<UniversePos, String> {
        let position = positions_m
            .get(self.earth_index)
            .ok_or("position de la Terre absente")?;
        UniversePos::try_from_meters(DVec3::from_array(*position))
            .map_err(|e| format!("terre : {e}"))
    }

    /// Position de la caméra : recalculée depuis la Terre courante et `t`, sans état.
    pub fn camera_position(&self, earth: UniversePos, t_s: f64) -> Result<UniversePos, String> {
        earth
            .try_add(self.direction * (self.earth_radius_m + altitude_m(t_s)))
            .map_err(|e| format!("caméra : {e}"))
    }

    /// Repères visibles : un cube de 1 m et un cube de 100 km posés sur la surface, sous la caméra.
    fn landmarks(&self, earth: UniversePos) -> Result<Vec<TestObject>, String> {
        let rotation = Quat::from_rotation_arc(Vec3::Z, self.direction.as_vec3());
        let on_surface = |height_m: f64| {
            earth
                .try_add(self.direction * (self.earth_radius_m + height_m))
                .map_err(|e| format!("repère : {e}"))
        };
        Ok(vec![
            TestObject {
                mesh: MeshKind::Cube,
                position: on_surface(0.5)?,
                rotation,
                scale: Vec3::ONE,
                color: [0.9, 0.35, 0.2],
                shaded: true,
            },
            TestObject {
                mesh: MeshKind::Cube,
                position: on_surface(5.0e4)?,
                rotation,
                scale: Vec3::splat(1.0e5),
                color: [0.2, 0.55, 0.9],
                shaded: true,
            },
        ])
    }
}

impl Scenario for PathScenario {
    fn update(&mut self, ctx: &ScenarioContext<'_>) -> Result<ScenarioFrame, String> {
        let t = ctx.measure_t_s();
        let earth = self.earth_at(ctx.positions_m)?;
        let position = self.camera_position(earth, t)?;
        let camera = Camera::new(position, -self.direction, DVec3::Z, ctx.aspect());
        // Altitude réelle de la pose (pas la formule) : distance à la Terre moins son rayon.
        let distance = UniversePos::sub(position, earth).length();
        let mut frame = ScenarioFrame::new(camera.input(), self.landmarks(earth)?);
        frame.bodies = solar_bodies(&self.scene, ctx.positions_m, ctx.t_tdb_s)?;
        frame.cam_altitude_m = distance - self.earth_radius_m;
        frame.cam_distance_m = distance;
        Ok(frame)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim_clock::JULIAN_YEAR_S;

    fn scenario() -> PathScenario {
        PathScenario::new(SceneBodies::load("r1").expect("scène r1")).expect("terre")
    }

    /// Positions cinématiques (tests de géométrie seulement) : la Terre traverse plusieurs cellules.
    fn kinematic(s: &PathScenario, t_tdb: f64) -> Vec<[f64; 3]> {
        (0..s.scene.bodies().len())
            .map(|i| s.scene.kinematic_position_for_tests(i, t_tdb))
            .collect()
    }

    /// Pose relative à la Terre courante à la frame `i` (60 fps, 1 an simulé par seconde).
    fn relative_pose(s: &PathScenario, i: u32) -> DVec3 {
        let t = f64::from(i) / 60.0;
        let t_tdb = s.scene.epoch_tdb_s() + t * JULIAN_YEAR_S;
        let earth = s.earth_at(&kinematic(s, t_tdb)).expect("terre");
        let cam = s.camera_position(earth, t).expect("caméra");
        UniversePos::sub(cam, earth)
    }

    #[test]
    fn module_is_declared() {}

    #[test]
    fn altitude_goes_from_2_m_to_1e26_m_and_back() {
        assert!((altitude_m(0.0) - 2.0).abs() < 1.0e-9);
        assert!((altitude_m(30.0) / 1.0e26 - 1.0).abs() < 1.0e-9);
        assert!((altitude_m(60.0) - 2.0).abs() < 1.0e-9);
    }

    /// CA-22 (volet pose) : sur les 3 601 frames d'une minute à 60 fps, la pose relative à la Terre COURANTE (qui se
    /// déplace de plusieurs cellules) vaut à chaque frame `R + h(t)` : tolérance 1 mm tant que la précision f64 le
    /// permet (relative 10^-12 au-delà) ; et la pose de la dernière frame égale celle de la première à 1 mm.
    #[test]
    fn ca22_camera_pose_is_accurate_on_every_frame() {
        let s = scenario();
        let mut worst = 0.0_f64;
        for i in 0..=3600u32 {
            let t = f64::from(i) / 60.0;
            let expected = s.earth_radius_m + altitude_m(t);
            let got = relative_pose(&s, i).length();
            let tolerance = (1.0e-12 * expected).max(1.0e-3);
            worst = worst.max((got - expected).abs() / tolerance);
            assert!(
                (got - expected).abs() <= tolerance,
                "frame {i} : {got} contre {expected}"
            );
        }
        println!("CA-22 pose path : pire écart / tolérance sur 3601 frames = {worst:.3}");
        let drift = (relative_pose(&s, 3600) - relative_pose(&s, 0)).length();
        println!("CA-22 pose path : |pose(60 s) - pose(0)| = {drift:.3e} m");
        assert!(drift <= 1.0e-3, "dérive de pose : {drift} m");
    }

    #[test]
    fn earth_really_moves_between_frames() {
        let s = scenario();
        let e0 = s
            .earth_at(&kinematic(&s, s.scene.epoch_tdb_s()))
            .expect("terre");
        let e1 = s
            .earth_at(&kinematic(&s, s.scene.epoch_tdb_s() + JULIAN_YEAR_S))
            .expect("terre");
        assert!(UniversePos::sub(e1, e0).length() > 1.0e11);
        assert_ne!(e0.cell, e1.cell);
    }

    #[test]
    fn camera_looks_at_the_earth_centre() {
        let s = scenario();
        let earth = s
            .earth_at(&kinematic(&s, s.scene.epoch_tdb_s()))
            .expect("terre");
        let position = s.camera_position(earth, 12.3).expect("caméra");
        let camera = Camera::new(position, -s.direction, DVec3::Z, 1.5);
        let to_earth = UniversePos::sub(earth, position).normalize();
        assert!((to_earth - camera.forward).length() < 1.0e-9);
    }
}
