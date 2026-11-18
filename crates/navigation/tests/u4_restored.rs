//! U4b, tests b4 et b5 : caméra restaurée depuis une vue enregistrée (A-33, EF-31b).
#![allow(clippy::disallowed_methods)] // D3 concerne la physique ; ces tests construisent des poses et des mesures

mod support;

use glam::{DQuat, DVec3};
use pandora_coords::{CameraView, UniversePos};
use pandora_navigation::{CameraMode, CameraRig};
use support::*;

const DT_S: f64 = 1.0 / 60.0;
const POSITION_TOLERANCE_M: f64 = 1.0e-3;
const ORIENTATION_TOLERANCE_RAD: f64 = 1.0e-12;

fn saved_view_near_earth(sky: &Sky) -> (CameraView, Vec<pandora_navigation::NavTarget>) {
    let targets = sky.targets(0.0);
    let earth = target_of(&targets, EARTH);
    let rig = camera_near(&earth, DVec3::new(0.7, 0.2, 0.5), earth.radius_m * 4.0);
    (rig.view(), targets)
}

fn assert_same_pose(a: &CameraView, b: &CameraView) {
    let shift = UniversePos::delta_m(a.position, b.position).length();
    assert!(shift < POSITION_TOLERANCE_M, "pose décalée de {shift} m");
    let angle = a.orientation.angle_between(b.orientation);
    assert!(
        angle < ORIENTATION_TOLERANCE_RAD,
        "orientation : {angle} rad"
    );
}

#[test]
fn a_restored_rig_keeps_the_saved_pose_and_orbits_the_target() {
    let sky = Sky::solar_system();
    let (view, targets) = saved_view_near_earth(&sky);
    let rig = CameraRig::restored(view, Some(EARTH));
    assert_same_pose(&rig.view(), &view);
    assert_eq!(rig.mode(), CameraMode::Orbit { target: EARTH });
    // La première image résout l'orbite sans déplacer la caméra.
    let (next, _) = rig.update(&neutral_input(), &targets, &[], DT_S);
    assert_same_pose(&next.view(), &view);
    assert_eq!(next.mode(), CameraMode::Orbit { target: EARTH });
}

#[test]
fn a_restored_rig_without_a_known_target_is_free_at_the_pose() {
    let sky = Sky::solar_system();
    let (view, targets) = saved_view_near_earth(&sky);
    let rig = CameraRig::restored(view, None);
    assert_eq!(rig.mode(), CameraMode::Free);
    assert_same_pose(&rig.view(), &view);
    let (next, _) = rig.update(&neutral_input(), &targets, &[], DT_S);
    assert_eq!(next.mode(), CameraMode::Free);
    assert_same_pose(&next.view(), &view);
}

#[test]
fn a_restored_rig_sanitises_a_non_finite_view() {
    let sky = Sky::solar_system();
    let (view, _) = saved_view_near_earth(&sky);
    let bad = CameraView {
        orientation: DQuat::from_xyzw(f64::NAN, 0.0, 0.0, 1.0),
        fov_y_rad: f64::INFINITY,
        exposure_bias_ev: f64::NAN,
        ..view
    };
    let rig = CameraRig::restored(bad, None);
    let fixed = rig.view();
    assert!(fixed.orientation.is_finite());
    assert!(fixed.fov_y_rad.is_finite() && fixed.fov_y_rad > 0.0);
    assert!(fixed.exposure_bias_ev.is_finite());
    assert_eq!(rig.mode(), CameraMode::Free);
}
