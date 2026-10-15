//! Scénario `path` : caméra ancrée à la Terre, direction fixe ICRF, altitude `h(t) = 2 m × (5·10²⁵)^u(t)` avec
//! `u(t) = (1 − cos(2π t / 60 s)) / 2`, regard vers le centre de la Terre. La pose est recalculée à chaque frame depuis
//! `t` (aucune intégration, donc aucune dérive : CA-22).

use glam::{DVec3, Quat, Vec3};
use pandora_coords::UniversePos;
use pandora_render::geometry::{MeshKind, TestObject};

use super::{Scenario, ScenarioContext, ScenarioFrame};
use crate::body_source::FrozenSource;
use crate::camera::Camera;

/// Période du va-et-vient (s).
pub const PERIOD_S: f64 = 60.0;
/// Altitude minimale (m) et rapport d'altitude (10²⁶ / 2).
pub const MIN_ALTITUDE_M: f64 = 2.0;
pub const ALTITUDE_RATIO: f64 = 5.0e25;

pub struct PathScenario {
    earth: UniversePos,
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

impl PathScenario {
    pub fn new(source: FrozenSource) -> Result<Self, String> {
        let earth = source
            .body("earth")
            .ok_or("corps `earth` absent de la scène")?;
        Ok(Self {
            earth: UniversePos::from_meters(DVec3::from_array(earth.position_m)),
            earth_radius_m: earth.radius_m,
            direction: DVec3::new(0.8, 0.5, 0.33).normalize(),
        })
    }

    /// Position de la caméra à l'instant `t` : recalculée depuis la Terre, sans état.
    pub fn camera_position(&self, t_s: f64) -> UniversePos {
        self.earth
            .add(self.direction * (self.earth_radius_m + altitude_m(t_s)))
    }

    fn camera(&self, t_s: f64, aspect: f32) -> Camera {
        Camera::new(self.camera_position(t_s), -self.direction, DVec3::Z, aspect)
    }

    /// Repères visibles : un cube de 1 m et un cube de 100 km posés sur la surface, sous la caméra.
    fn landmarks(&self) -> Vec<TestObject> {
        let rotation = Quat::from_rotation_arc(Vec3::Z, self.direction.as_vec3());
        let on_surface = |height_m: f64| {
            self.earth
                .add(self.direction * (self.earth_radius_m + height_m))
        };
        vec![
            TestObject {
                mesh: MeshKind::Cube,
                position: on_surface(0.5),
                rotation,
                scale: Vec3::ONE,
                color: [0.9, 0.35, 0.2],
                shaded: true,
            },
            TestObject {
                mesh: MeshKind::Cube,
                position: on_surface(5.0e4),
                rotation,
                scale: Vec3::splat(1.0e5),
                color: [0.2, 0.55, 0.9],
                shaded: true,
            },
        ]
    }
}

impl Scenario for PathScenario {
    fn update(&mut self, ctx: &ScenarioContext<'_>) -> Result<ScenarioFrame, String> {
        let t = ctx.measure_t_s();
        let camera = self.camera(t, ctx.aspect());
        let altitude = altitude_m(t);
        Ok(ScenarioFrame {
            camera: camera.input(),
            objects: self.landmarks(),
            cam_altitude_m: altitude,
            cam_distance_m: self.earth_radius_m + altitude,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scenario() -> PathScenario {
        PathScenario::new(FrozenSource::load("r1").expect("scène r1")).expect("terre")
    }

    #[test]
    fn module_is_declared() {}

    #[test]
    fn altitude_goes_from_2_m_to_1e26_m_and_back() {
        assert!((altitude_m(0.0) - 2.0).abs() < 1.0e-9);
        assert!((altitude_m(30.0) / 1.0e26 - 1.0).abs() < 1.0e-9);
        assert!((altitude_m(60.0) - 2.0).abs() < 1.0e-9);
    }

    /// CA-22 (volet pose) : pose de `path` à t = 60 s contre t = 0 : <= 1 mm, calculée sans dérive.
    #[test]
    fn ca22_camera_pose_at_60_s_matches_t0_within_a_millimetre() {
        let s = scenario();
        let start = s.camera_position(0.0);
        let end = s.camera_position(60.0);
        let delta = UniversePos::sub(end, start).length();
        println!("CA-22 pose path : |pose(60 s) - pose(0)| = {delta:.3e} m");
        assert!(delta <= 1.0e-3, "dérive de pose : {delta} m");
        // Frame par frame à 60 fps : même résultat qu'un calcul direct.
        let stepped = (0..=3600)
            .map(|i| s.camera_position(f64::from(i) / 60.0))
            .next_back()
            .expect("pose");
        assert_eq!(UniversePos::sub(stepped, end), DVec3::ZERO);
    }

    #[test]
    fn camera_looks_at_the_earth_centre() {
        let s = scenario();
        let c = s.camera(12.3, 1.5);
        let to_earth = UniversePos::sub(s.earth, c.position).normalize();
        assert!((to_earth - c.forward).length() < 1.0e-9);
    }
}
