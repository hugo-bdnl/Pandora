//! Scénario `shots` (spec § 4.3) : physique en pause à T0 (époque de la scène), captures PNG dans `--out-dir`.
//! Lot G3 : captures 1 à 3 ; les captures 4 à 6 (étoiles, galaxie) relèvent de G4 / G5.
//!
//! 1. `shot-1-sol.png` : 2 m au-dessus du sol, au point de la Terre où le Soleil est à 20° au-dessus de l'horizon
//!    (le plus au nord de l'arc de grand cercle, c'est-à-dire sur le méridien du point subsolaire), regard vers
//!    l'azimut du Soleil, tangage +5° ;
//! 2. `shot-2-limbe.png` : 400 km d'altitude, regard à 90° de l'azimut du Soleil, limbe au-dessus du centre ;
//! 3. `shot-3-terre-lune.png` : 10^8 m du centre de la Terre, sur la normale au plan Soleil-Terre-Lune, visée à la
//!    bissectrice des directions de la Terre et de la Lune, la Lune à droite de l'image (axe Terre-Lune horizontal).

use std::path::Path;

use glam::{DMat3, DVec3};
use pandora_coords::UniversePos;
use pandora_render::device::GpuContext;

use super::{Scenario, ScenarioContext, ScenarioFrame, solar_bodies};
use crate::body_source::LinearSource;
use crate::camera::Camera;
use crate::cli::Options;
use crate::orientation::body_orientation;

/// Images affichées avant chaque capture (les LUT et la chaîne de présentation se stabilisent).
const SETTLE_FRAMES: u64 = 4;
/// Élévation du Soleil au point de la capture 1 (rad).
const SHOT1_SUN_ELEVATION_DEG: f64 = 20.0;
const SHOT1_ALTITUDE_M: f64 = 2.0;
const SHOT1_PITCH_DEG: f64 = 5.0;
const SHOT2_ALTITUDE_M: f64 = 400.0e3;
/// Hauteur du limbe au-dessus du centre de l'image (degrés).
const SHOT2_LIMB_ABOVE_CENTRE_DEG: f64 = 8.0;
const SHOT3_DISTANCE_M: f64 = 1.0e8;

/// Pose d'une capture (repère ICRF, positions absolues en mètres).
#[derive(Debug, Clone, PartialEq)]
pub struct ShotPose {
    pub file: &'static str,
    pub position: DVec3,
    pub forward: DVec3,
    pub up: DVec3,
}

/// Géométrie de la scène à T0 nécessaire aux poses.
#[derive(Debug, Clone, Copy)]
pub struct ShotGeometry {
    pub earth: DVec3,
    pub sun: DVec3,
    pub moon: DVec3,
    /// Pôle nord de rotation de la Terre (unitaire, ICRF).
    pub pole: DVec3,
    pub earth_radius_m: f64,
}

/// Les trois poses du lot G3.
pub fn shot_poses(g: &ShotGeometry) -> Vec<ShotPose> {
    let sun_dir = (g.sun - g.earth).normalize();
    let moon_vec = g.moon - g.earth;
    let moon_dir = moon_vec.normalize();

    // Point de la capture 1 : à 70° d'arc du point subsolaire, vers le nord (le long du méridien).
    let elevation = SHOT1_SUN_ELEVATION_DEG.to_radians();
    let north = (g.pole - sun_dir * g.pole.dot(sun_dir)).normalize();
    let normal1 = sun_dir * elevation.sin() + north * elevation.cos();
    let sun_horizontal = (sun_dir - normal1 * sun_dir.dot(normal1)).normalize();
    let pitch = SHOT1_PITCH_DEG.to_radians();
    let shot1 = ShotPose {
        file: "shot-1-sol.png",
        position: g.earth + normal1 * (g.earth_radius_m + SHOT1_ALTITUDE_M),
        forward: sun_horizontal * pitch.cos() + normal1 * pitch.sin(),
        up: normal1,
    };

    // Capture 2 : même point, 400 km, regard à 90° de l'azimut du Soleil, limbe au-dessus du centre.
    let radius_cam = g.earth_radius_m + SHOT2_ALTITUDE_M;
    let dip = (g.earth_radius_m / radius_cam).acos();
    let side = normal1.cross(sun_horizontal).normalize();
    let tilt = -(dip - SHOT2_LIMB_ABOVE_CENTRE_DEG.to_radians());
    let shot2 = ShotPose {
        file: "shot-2-limbe.png",
        position: g.earth + normal1 * radius_cam,
        forward: side * tilt.cos() + normal1 * tilt.sin(),
        up: normal1,
    };

    // Capture 3 : sur la normale au plan Soleil-Terre-Lune.
    let axis = sun_dir.cross(moon_dir).normalize();
    let position3 = g.earth + axis * SHOT3_DISTANCE_M;
    let to_earth = (g.earth - position3).normalize();
    let to_moon = (g.moon - position3).normalize();
    let forward3 = (to_earth + to_moon).normalize();
    let right3 = (moon_dir - forward3 * moon_dir.dot(forward3)).normalize();
    let shot3 = ShotPose {
        file: "shot-3-terre-lune.png",
        position: position3,
        forward: forward3,
        up: right3.cross(forward3),
    };
    let mk = |file: &'static str, position: DVec3, target: DVec3, up: DVec3| ShotPose {
        file,
        position,
        forward: (target - position).normalize(),
        up,
    };
    let rot = DMat3::from_quat(body_orientation("earth", 820497600.0));
    let surf = |lat: f64, lon: f64| {
        let (la, lo) = (lat.to_radians(), lon.to_radians());
        rot * DVec3::new(la.cos() * lo.cos(), la.sin(), -la.cos() * lo.sin())
    };
    let z = g.pole;
    let mut v = vec![shot1, shot2, shot3];
    v.push(mk("dev-a-earth-day.png", g.earth + sun_dir * 3.0e7, g.earth, z));
    v.push(mk("dev-b-earth-night.png", g.earth - sun_dir * 3.0e7, g.earth, z));
    v.push(mk("dev-c-moon.png", g.moon - moon_dir * 6.0e6 + sun_dir * 2.0e6, g.moon, z));
    v.push(mk("dev-d-sun.png", g.sun + (g.earth - g.sun).normalize() * 1.0e10, g.sun, z));
    let cres = (sun_dir.cross(z)).normalize();
    v.push(mk("dev-f-earth-crescent.png", g.earth + (cres * 0.97 - sun_dir * 0.24).normalize() * 2.5e7, g.earth, z));
    let n_sahara = surf(25.0, 10.0);
    let tangent = (z - n_sahara * z.dot(n_sahara)).normalize();
    v.push(ShotPose { file: "dev-h-land.png", position: g.earth + n_sahara * (g.earth_radius_m + 2.0), forward: (tangent * 0.9 - n_sahara * 0.25).normalize(), up: n_sahara });
    let n_alp = surf(46.0, 8.0);
    let tangent2 = (z - n_alp * z.dot(n_alp)).normalize();
    v.push(ShotPose { file: "dev-i-alps-high.png", position: g.earth + n_alp * (g.earth_radius_m + 30000.0), forward: (tangent2 * 0.8 - n_alp * 0.3).normalize(), up: n_alp });
    v.push(mk("dev-j-earth-far.png", g.earth + (cres * 0.6 + sun_dir * 0.8).normalize() * 4.0e8, g.earth, z));
    v
}

/// Ce que fait une frame : quelle pose, capture ou non, fin du run ou non.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Step {
    pub shot: usize,
    pub capture: bool,
    pub done: bool,
}

/// Planning : chaque pose est tenue `SETTLE_FRAMES + 1` frames et capturée à la dernière ; la capture de la dernière
/// pose termine le run.
pub fn schedule(frame_index: u64, shots: usize) -> Step {
    let per_shot = SETTLE_FRAMES + 1;
    let shot = (frame_index / per_shot) as usize;
    let last = shots.saturating_sub(1);
    let capture = shot < shots && frame_index % per_shot == SETTLE_FRAMES;
    Step {
        shot: shot.min(last),
        capture,
        done: capture && shot == last,
    }
}

pub struct ShotsScenario {
    source: LinearSource,
    earth_radius_m: f64,
    poses: Vec<ShotPose>,
}

/// Fabrique appelée par `scenario/mod.rs`.
pub fn create(
    options: &Options,
    _gpu: &GpuContext,
    _size: [u32; 2],
) -> Result<Box<dyn Scenario>, String> {
    Ok(Box::new(ShotsScenario::new(LinearSource::load(
        &options.scene,
    )?)?))
}

impl ShotsScenario {
    pub fn new(source: LinearSource) -> Result<Self, String> {
        let t = source.epoch_tdb_s();
        let position = |id: &str| -> Result<DVec3, String> {
            let index = source
                .index_of(id)
                .ok_or_else(|| format!("corps `{id}` absent de la scène"))?;
            Ok(DVec3::from_array(source.position_of(index, t)))
        };
        let earth_radius_m = source
            .body("earth")
            .ok_or("corps `earth` absent de la scène")?
            .radius_m;
        let pole = DMat3::from_quat(body_orientation("earth", t)).y_axis;
        let geometry = ShotGeometry {
            earth: position("earth")?,
            sun: position("sun")?,
            moon: position("moon")?,
            pole,
            earth_radius_m,
        };
        Ok(Self {
            poses: shot_poses(&geometry),
            source,
            earth_radius_m,
        })
    }

    pub fn poses(&self) -> &[ShotPose] {
        &self.poses
    }
}

impl Scenario for ShotsScenario {
    fn fixed_time_tdb_s(&self) -> Option<f64> {
        Some(self.source.epoch_tdb_s())
    }

    fn update(&mut self, ctx: &ScenarioContext<'_>) -> Result<ScenarioFrame, String> {
        let t = self.source.epoch_tdb_s();
        let step = schedule(ctx.frame_index, self.poses.len());
        let pose = &self.poses[step.shot];
        let position = UniversePos::try_from_meters(pose.position)
            .map_err(|e| format!("capture {} : {e}", pose.file))?;
        let camera = Camera::new(position, pose.forward, pose.up, ctx.aspect());
        let earth_index = self.source.index_of("earth").ok_or("`earth` absente")?;
        let earth_centre = DVec3::from_array(self.source.position_of(earth_index, t));
        let distance = (pose.position - earth_centre).length();
        let mut frame = ScenarioFrame::new(camera.input(), Vec::new());
        frame.bodies = solar_bodies(&self.source, t)?;
        frame.cam_distance_m = distance;
        frame.cam_altitude_m = distance - self.earth_radius_m;
        if step.capture {
            frame.capture = Some(pose.file.to_string());
        }
        frame.done = step.done;
        Ok(frame)
    }

    fn finish(&mut self, _out_dir: &Path) -> Result<(), String> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scenario() -> ShotsScenario {
        ShotsScenario::new(LinearSource::load("r1").expect("scène r1")).expect("scénario")
    }

    fn geometry(s: &ShotsScenario) -> ShotGeometry {
        let t = s.source.epoch_tdb_s();
        let p = |id: &str| {
            DVec3::from_array(s.source.position_of(s.source.index_of(id).expect(id), t))
        };
        ShotGeometry {
            earth: p("earth"),
            sun: p("sun"),
            moon: p("moon"),
            pole: DMat3::from_quat(body_orientation("earth", t)).y_axis,
            earth_radius_m: s.earth_radius_m,
        }
    }

    #[test]
    fn module_is_declared() {}

    #[test]
    fn shot_1_is_two_metres_up_with_the_sun_at_twenty_degrees() {
        let s = scenario();
        let g = geometry(&s);
        let pose = &s.poses()[0];
        let normal = (pose.position - g.earth).normalize();
        let altitude = (pose.position - g.earth).length() - g.earth_radius_m;
        assert!((altitude - 2.0).abs() < 1.0e-4, "{altitude}");
        let sun_dir = (g.sun - g.earth).normalize();
        let elevation = sun_dir.dot(normal).asin().to_degrees();
        assert!((elevation - 20.0).abs() < 1.0e-6, "{elevation}");
        // Tangage +5° au-dessus de l'horizon local, azimut du Soleil.
        let pitch = pose.forward.dot(normal).asin().to_degrees();
        assert!((pitch - 5.0).abs() < 1.0e-6, "{pitch}");
        let horizontal = (pose.forward - normal * pose.forward.dot(normal)).normalize();
        let sun_h = (sun_dir - normal * sun_dir.dot(normal)).normalize();
        assert!((horizontal - sun_h).length() < 1.0e-9);
    }

    #[test]
    fn shot_2_is_at_400_km_and_the_limb_is_in_the_upper_half() {
        let s = scenario();
        let g = geometry(&s);
        let pose = &s.poses()[1];
        let altitude = (pose.position - g.earth).length() - g.earth_radius_m;
        assert!((altitude - 400.0e3).abs() < 1.0e-3, "{altitude}");
        // Angle entre la visée et la direction du limbe (tangent à la sphère) : 8° sous la visée... le limbe est
        // donc 8° au-dessus du centre.
        let radius = g.earth_radius_m + 400.0e3;
        let dip = (g.earth_radius_m / radius).acos();
        let normal = (pose.position - g.earth).normalize();
        let below_horizon = -pose.forward.dot(normal).asin();
        assert!((below_horizon - (dip - 8.0_f64.to_radians())).abs() < 1.0e-9);
    }

    #[test]
    fn shot_3_sees_the_earth_and_the_moon_inside_the_field() {
        let s = scenario();
        let g = geometry(&s);
        let pose = &s.poses()[2];
        assert!(((pose.position - g.earth).length() - 1.0e8).abs() < 1.0e-3);
        let sun_dir = (g.sun - g.earth).normalize();
        let moon_dir = (g.moon - g.earth).normalize();
        let axis = (pose.position - g.earth).normalize();
        assert!(axis.dot(sun_dir).abs() < 1.0e-9 && axis.dot(moon_dir).abs() < 1.0e-9);
        for target in [g.earth, g.moon] {
            let angle = (target - pose.position).normalize().dot(pose.forward).acos();
            assert!(angle.to_degrees() < 40.0, "{}", angle.to_degrees());
        }
    }

    #[test]
    fn captures_happen_after_the_settling_frames_and_the_last_one_ends_the_run() {
        let captured: Vec<u64> = (0..40).filter(|&f| schedule(f, 3).capture).collect();
        assert_eq!(captured, vec![SETTLE_FRAMES, 2 * SETTLE_FRAMES + 1, 3 * SETTLE_FRAMES + 2]);
        let done: Vec<u64> = (0..40).filter(|&f| schedule(f, 3).done).collect();
        assert_eq!(done, vec![3 * SETTLE_FRAMES + 2]);
        assert_eq!(schedule(0, 3).shot, 0);
        assert_eq!(schedule(SETTLE_FRAMES + 1, 3).shot, 1);
        // Après la fin, la dernière pose est conservée.
        assert_eq!(schedule(1000, 3).shot, 2);
    }
}
