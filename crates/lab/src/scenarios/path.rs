//! Scénario `path` : caméra ancrée à la Terre, direction fixe ICRF, altitude `h(t) = 2 m × (5·10²⁵)^u(t)` avec
//! `u(t) = (1 − cos(2π t / 60 s)) / 2`, regard vers le centre de la Terre. La pose est recalculée à chaque frame depuis
//! la position COURANTE de la Terre et `t` (aucune intégration, donc aucune dérive). Porté du prototype ; les deux
//! repères au sol (cube de 1 m, cube de 100 km) sont des `BodyDraw` de matériau `test:cube`.

use std::path::Path;

use pandora_app::{Driver, DriverContext, DriverFrame, DriverInfo, FrameState};
use pandora_coords::glam::{DQuat, DVec3};
use pandora_coords::{CameraView, DEFAULT_FOV_Y_RAD, UniversePos};
use pandora_render::BodyDraw;
use pandora_render::geometry::{MeshKind, test_material};
use pandora_render::profiling::{Zone, zone};

use super::measure_t_s;
use crate::Options;
use crate::bodies::{JULIAN_YEAR_S, Scene};

/// Période du va-et-vient (s).
pub const PERIOD_S: f64 = 60.0;
/// Altitude minimale (m) et rapport d'altitude (10²⁶ / 2).
pub const MIN_ALTITUDE_M: f64 = 2.0;
pub const ALTITUDE_RATIO: f64 = 5.0e25;

/// `u(t)` du cahier des charges.
pub fn u_of_t(t_s: f64) -> f64 {
    (1.0 - (std::f64::consts::TAU * t_s / PERIOD_S).cos()) / 2.0
}

/// Altitude `h(t)` en mètres.
pub fn altitude_m(t_s: f64) -> f64 {
    MIN_ALTITUDE_M * ALTITUDE_RATIO.powf(u_of_t(t_s))
}

pub struct PathDriver {
    scene: Scene,
    earth: usize,
    earth_radius_m: f64,
    /// Direction fixe ICRF (unitaire) du centre de la Terre vers la caméra.
    direction: DVec3,
    warmup_s: f64,
    duration_s: f64,
    warp_years_per_s: f64,
    capture_s: Option<f64>,
    captured: bool,
}

impl PathDriver {
    pub fn new(options: &Options) -> Result<Self, String> {
        let scene = Scene::named(&options.scene)?;
        let earth = scene
            .index_of("earth")
            .ok_or("corps `earth` absent de la scène")?;
        let earth_radius_m = scene.bodies()[earth].radius_m;
        Ok(Self {
            scene,
            earth,
            earth_radius_m,
            direction: DVec3::new(0.8, 0.5, 0.33).normalize(),
            warmup_s: options.warmup_s,
            duration_s: options.duration_s,
            warp_years_per_s: options.warp_years_per_s(),
            capture_s: options.capture_s,
            captured: false,
        })
    }

    fn t_tdb_s(&self, wall_s: f64) -> f64 {
        self.scene.epoch_tdb_s() + self.warp_years_per_s * JULIAN_YEAR_S * wall_s
    }

    /// Position de la Terre à `t_tdb_s`.
    fn earth_at(&self, t_tdb_s: f64) -> Result<UniversePos, String> {
        let m = self
            .scene
            .position_m(self.earth, t_tdb_s - self.scene.epoch_tdb_s());
        UniversePos::try_from_meters(m).map_err(|e| format!("terre : {e}"))
    }

    /// Position de la caméra : recalculée depuis la Terre courante et `t`, sans état.
    fn camera_position(&self, earth: UniversePos, t_s: f64) -> Result<UniversePos, String> {
        earth
            .try_add(self.direction * (self.earth_radius_m + altitude_m(t_s)))
            .map_err(|e| format!("caméra : {e}"))
    }

    /// Corps supplémentaires de la frame : les repères au sol, puis (scène `e12`) les corps aplatis à l'instant de la frame.
    fn extra_bodies(&self, earth: UniversePos, t_tdb_s: f64) -> Result<Vec<BodyDraw>, String> {
        let mut bodies = self.landmarks(earth)?;
        bodies.extend(self.scene.shaped_draws(t_tdb_s)?);
        Ok(bodies)
    }

    /// Repères visibles : un cube de 1 m et un cube de 100 km posés sur la surface, sous la caméra.
    fn landmarks(&self, earth: UniversePos) -> Result<Vec<BodyDraw>, String> {
        let rotation = DQuat::from_rotation_arc(DVec3::Z, self.direction);
        let landmark = |key: u64, height_m: f64, half_edge_m: f64, rgb: [u8; 3]| {
            let position = earth
                .try_add(self.direction * (self.earth_radius_m + height_m))
                .map_err(|e| format!("repère : {e}"))?;
            Ok::<_, String>(BodyDraw {
                key,
                position,
                radius_m: half_edge_m,
                orientation: rotation,
                material: test_material(MeshKind::Cube, rgb, false),
                shape: None,
            })
        };
        Ok(vec![
            landmark(1_000_001, 0.5, 0.5, [230, 89, 51])?,
            landmark(1_000_002, 5.0e4, 5.0e4, [51, 140, 230])?,
        ])
    }
}

impl Driver for PathDriver {
    fn info(&self) -> DriverInfo {
        DriverInfo {
            scenario: "path".to_owned(),
            warmup_s: self.warmup_s,
            duration_s: self.duration_s,
        }
    }

    fn fixed_time_tdb_s(&self) -> Option<f64> {
        None
    }

    fn frame_state(&mut self, ctx: &DriverContext) -> Result<FrameState, String> {
        // Zone « notre code » (CA-11) : échantillonnage du runner et construction du `FrameState`.
        let _zone = zone(Zone::Ours);
        self.scene.frame_state(self.t_tdb_s(ctx.wall_s))
    }

    fn update(&mut self, ctx: &DriverContext) -> Result<DriverFrame, String> {
        let _zone = zone(Zone::Ours);
        let t = measure_t_s(ctx.wall_s, self.warmup_s);
        let earth = self.earth_at(self.t_tdb_s(ctx.wall_s))?;
        let position = self.camera_position(earth, t)?;
        let camera =
            CameraView::looking_along(position, -self.direction, DVec3::Z, DEFAULT_FOV_Y_RAD);
        // Altitude réelle de la pose (pas la formule) : distance à la Terre moins son rayon.
        let distance_m = UniversePos::delta_m(earth, position).length();
        let capture = match self.capture_s {
            Some(at) if !self.captured && t >= at => {
                self.captured = true;
                Some("path-capture.png".to_owned())
            }
            _ => None,
        };
        Ok(DriverFrame {
            camera,
            extra_bodies: self.extra_bodies(earth, self.t_tdb_s(ctx.wall_s))?,
            done: false,
            cam_altitude_m: distance_m - self.earth_radius_m,
            clamped: self.scene.take_clamped(),
            capture,
        })
    }

    /// Écrit `scene.json` : la scène réellement rendue (preuve lue par `tools/q4c`, CA-152). Les ombres, elles, sont prouvées par
    /// `shadows.enabled` de `run.json` (valeur lue sur le rendu).
    fn finish(&mut self, out_dir: &Path) -> Result<(), String> {
        let text = serde_json::to_string_pretty(&self.scene.summary_json())
            .map_err(|e| format!("scene.json : {e}"))?;
        std::fs::write(out_dir.join("scene.json"), text + "\n")
            .map_err(|e| format!("scene.json : {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    fn driver() -> PathDriver {
        PathDriver::new(&Options::parse_from([
            "pandora-lab",
            "--scenario",
            "path",
            "--out",
            "o",
        ]))
        .expect("scène r1")
    }

    /// Pose relative à la Terre courante à la frame `i` (60 fps, 1 an simulé par seconde, chauffe nulle).
    fn relative_pose(d: &PathDriver, i: u32) -> DVec3 {
        let wall = f64::from(i) / 60.0;
        let earth = d.earth_at(d.t_tdb_s(wall)).expect("terre");
        let cam = d.camera_position(earth, wall).expect("caméra");
        UniversePos::delta_m(earth, cam)
    }

    #[test]
    fn altitude_goes_from_2_m_to_1e26_m_and_back() {
        assert!((altitude_m(0.0) - 2.0).abs() < 1.0e-9);
        assert!((altitude_m(30.0) / 1.0e26 - 1.0).abs() < 1.0e-9);
        assert!((altitude_m(60.0) - 2.0).abs() < 1.0e-9);
    }

    /// Sur les 3 601 frames d'une minute à 60 fps, la pose relative à la Terre COURANTE (qui traverse des cellules)
    /// vaut à chaque frame `R + h(t)` : tolérance 1 mm tant que la précision f64 le permet (relative 10^-12 au-delà) ;
    /// la pose de la dernière frame égale celle de la première à 1 mm (ENF-21, CA-50).
    #[test]
    fn camera_pose_is_accurate_on_every_frame_and_does_not_drift() {
        let d = driver();
        for i in 0..=3600u32 {
            let expected = d.earth_radius_m + altitude_m(f64::from(i) / 60.0);
            let got = relative_pose(&d, i).length();
            let tolerance = (1.0e-12 * expected).max(1.0e-3);
            assert!(
                (got - expected).abs() <= tolerance,
                "frame {i} : {got} contre {expected}"
            );
        }
        let drift = (relative_pose(&d, 3600) - relative_pose(&d, 0)).length();
        assert!(drift <= 1.0e-3, "dérive de pose : {drift} m");
    }

    #[test]
    fn the_earth_really_moves_between_frames() {
        let d = driver();
        let e0 = d.earth_at(d.t_tdb_s(0.0)).expect("terre");
        let e1 = d.earth_at(d.t_tdb_s(0.25)).expect("terre");
        assert!(UniversePos::delta_m(e0, e1).length() > 1.0e11);
    }

    #[test]
    fn the_camera_looks_at_the_earth_centre_and_reports_the_true_altitude() {
        let mut d = driver();
        let ctx = DriverContext {
            frame_index: 0,
            wall_s: 12.3,
            viewport_px: [1920, 1080],
        };
        let frame = d.update(&ctx).expect("frame");
        let earth = d.earth_at(d.t_tdb_s(12.3)).expect("terre");
        let to_earth = UniversePos::delta_m(frame.camera.position, earth).normalize();
        assert!((to_earth - frame.camera.forward()).length() < 1.0e-9);
        assert_eq!(frame.extra_bodies.len(), 2);
        let expected = altitude_m(measure_t_s(12.3, d.warmup_s));
        // Précision de la position de la Terre en f64 à 1,5·10¹¹ m : 0,03 mm ; tolérance de l'ENF-21 : 1 mm.
        assert!(
            (frame.cam_altitude_m - expected).abs() < 1.0e-3,
            "{} contre {expected}",
            frame.cam_altitude_m
        );
    }

    /// `--scene e12` garde le trajet de caméra de `path` (même Terre, même altitude) et rend les 26 corps : 12 lunes, 7 corps
    /// aplatis passés en corps supplémentaires (formes), les 2 repères au sol.
    #[test]
    fn the_e12_path_keeps_the_camera_path_and_draws_the_e12_content() {
        let mut e12 = PathDriver::new(&Options::parse_from([
            "pandora-lab",
            "--scenario",
            "path",
            "--scene",
            "e12",
            "--out",
            "o",
        ]))
        .expect("scène e12");
        let mut r1 = driver();
        assert_eq!(e12.scene.bodies().len(), 26);
        assert_eq!(e12.scene.moon_count(), 12);
        let ctx = DriverContext {
            frame_index: 0,
            wall_s: 12.3,
            viewport_px: [1920, 1080],
        };
        let (a, b) = (e12.update(&ctx).expect("e12"), r1.update(&ctx).expect("r1"));
        assert!((a.cam_altitude_m - b.cam_altitude_m).abs() < 1.0e-3);
        assert_eq!(a.extra_bodies.len(), 2 + 7);
        assert_eq!(b.extra_bodies.len(), 2);
        let state = e12.frame_state(&ctx).expect("état");
        assert_eq!(state.objects.len() + 7, 26);
        let dir = std::env::temp_dir().join(format!("pandora-lab-scene-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dossier");
        e12.finish(&dir).expect("scene.json");
        let written: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(dir.join("scene.json")).expect("lu"))
                .expect("json");
        assert_eq!(
            (written["scene"].as_str(), written["bodies"].as_u64()),
            (Some("e12"), Some(26))
        );
        assert_eq!(
            (written["moons"].as_u64(), written["flattened"].as_u64()),
            (Some(12), Some(7))
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn the_capture_is_requested_once_at_the_requested_time() {
        let mut d = driver();
        d.capture_s = Some(5.0);
        d.warmup_s = 0.0;
        let at = |d: &mut PathDriver, wall_s: f64| {
            d.update(&DriverContext {
                frame_index: 0,
                wall_s,
                viewport_px: [1, 1],
            })
            .expect("frame")
            .capture
        };
        assert_eq!(at(&mut d, 4.9), None);
        assert_eq!(at(&mut d, 5.0).as_deref(), Some("path-capture.png"));
        assert_eq!(at(&mut d, 5.1), None);
    }
}
