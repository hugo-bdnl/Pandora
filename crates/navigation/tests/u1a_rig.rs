//! U1a : machine des modes, validation des entrées à la frontière (tests t8 et t9 du plan U1, § 4).
#![allow(clippy::disallowed_methods)] // D3 concerne la physique ; ces tests construisent des poses et des mesures

mod support;

use glam::DVec3;
use pandora_coords::{CameraView, UniversePos};
use pandora_model::ObjectId;
use pandora_navigation::{CameraMode, CameraModeRequest, CameraRig, KeyState, NavInput, NavTarget};
use support::*;

const DT_S: f64 = 1.0 / 60.0;
/// Borne de `dt` à la frontière (secondes murales).
const MAX_DT_S: f64 = 0.1;

fn orbiting_earth(sky: &Sky) -> (CameraRig, Vec<NavTarget>) {
    let targets = sky.targets(0.0);
    let earth = target_of(&targets, EARTH);
    let rig = camera_near(&earth, DVec3::new(0.7, 0.2, 0.5), earth.radius_m * 4.0)
        .with_mode(CameraModeRequest::Orbit);
    (rig.update(&neutral_input(), &targets, &[], DT_S).0, targets)
}

fn assert_finite(view: &CameraView) {
    assert!(view.position.offset_m.is_finite(), "position {view:?}");
    assert!(view.orientation.is_finite());
    assert!(
        (view.orientation.length() - 1.0).abs() < 1.0e-9,
        "quaternion normé"
    );
}

fn same_pose(a: &CameraView, b: &CameraView) {
    assert!(
        UniversePos::delta_m(a.position, b.position).length() < 1.0e-6,
        "{a:?} contre {b:?}"
    );
    assert!(a.orientation.angle_between(b.orientation) < 1.0e-12);
}

/// Chaque champ de `NavInput` rempli de valeurs invalides, un à la fois.
fn poisoned_inputs() -> Vec<NavInput> {
    let mut inputs = Vec::new();
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let n = neutral_input();
        inputs.push(NavInput {
            drag_px: [bad, 0.0],
            ..n
        });
        inputs.push(NavInput {
            drag_px: [0.0, bad],
            ..n
        });
        inputs.push(NavInput {
            pan_px: [bad, 0.0],
            ..n
        });
        inputs.push(NavInput {
            pan_px: [0.0, bad],
            ..n
        });
        inputs.push(NavInput { scroll: bad, ..n });
        inputs.push(NavInput {
            click_px: Some([bad, 0.0]),
            ..n
        });
    }
    inputs
}

#[test]
fn invalid_inputs_never_panic_nor_jump() {
    let sky = Sky::solar_system();
    let (rig, targets) = orbiting_earth(&sky);
    // Entrée neutre de référence : une entrée non finie est lue comme un champ nul.
    let reference = rig.update(&neutral_input(), &targets, &[], DT_S).0.view();
    for input in poisoned_inputs() {
        let (next, _) = rig.update(&input, &targets, &[], DT_S);
        assert_finite(&next.view());
        same_pose(&next.view(), &reference);
    }
    // Fenêtre nulle : rotation et déplacement ignorés.
    let empty_window = NavInput {
        drag_px: [200.0, 100.0],
        pan_px: [50.0, 50.0],
        viewport_px: [0, 0],
        ..neutral_input()
    };
    same_pose(
        &rig.update(&empty_window, &targets, &[], DT_S).0.view(),
        &reference,
    );
    // Temps : non fini ou négatif -> 0 ; trop grand -> 0,1 s.
    let zero = rig.update(&scroll_input(3.0), &targets, &[], 0.0).0.view();
    for dt in [f64::NAN, -1.0, f64::NEG_INFINITY, f64::INFINITY] {
        same_pose(
            &rig.update(&scroll_input(3.0), &targets, &[], dt).0.view(),
            &zero,
        );
    }
    let capped = rig
        .update(&scroll_input(3.0), &targets, &[], MAX_DT_S)
        .0
        .view();
    for dt in [10.0, 1.0e9] {
        same_pose(
            &rig.update(&scroll_input(3.0), &targets, &[], dt).0.view(),
            &capped,
        );
    }
    // Scroll gigantesque : borné à 50 crans, donc au plus l'effet d'un `dt` de 0,1 s.
    let huge = rig
        .update(&scroll_input(1.0e30), &targets, &[], 10.0)
        .0
        .view();
    let fifty = rig
        .update(&scroll_input(50.0), &targets, &[], MAX_DT_S)
        .0
        .view();
    same_pose(&huge, &fifty);
}

#[test]
fn invalid_targets_are_ignored() {
    let sky = Sky::solar_system();
    let (rig, targets) = orbiting_earth(&sky);
    let reference = rig.update(&scroll_input(2.0), &targets, &[], DT_S).0;
    let earth = target_of(&targets, EARTH);
    let make = |id: u64, radius_m: f64, min_altitude_m: f64| NavTarget {
        id: ObjectId(900 + id),
        position: earth.position,
        radius_m,
        min_altitude_m,
        is_light_source: false,
    };
    let far = NavTarget {
        position: UniversePos {
            cell: [i64::MAX - 2, 0, 0],
            offset_m: DVec3::ZERO,
        },
        ..make(5, 1.0e6, 1.0e5)
    };
    let mut polluted = targets.clone();
    polluted.extend([
        make(1, 0.0, 0.0),
        make(2, f64::NAN, 0.0),
        make(3, -5.0, 0.0),
        make(4, 1.0e6, f64::NAN),
        make(6, f64::INFINITY, 0.0),
        far,
    ]);
    let (next, out) = rig.update(&scroll_input(2.0), &polluted, &[], DT_S);
    same_pose(&next.view(), &reference.view());
    assert_eq!(next.mode(), reference.mode());
    assert_eq!(out.arrived, None);
    assert!(out.picked.is_none());
}

#[test]
fn camera_far_outside_the_range_does_not_panic() {
    let far = UniversePos {
        cell: [i64::MAX - 1, 0, 0],
        offset_m: DVec3::ZERO,
    };
    let rig = CameraRig::new(CameraView::looking_along(far, DVec3::X, DVec3::Z, 1.0));
    let (next, out) = rig.update(
        &neutral_input(),
        &Sky::solar_system().targets(0.0),
        &[],
        DT_S,
    );
    assert_finite(&next.view());
    assert!(out.altitude_m.is_none_or(f64::is_finite));
}

#[test]
fn the_output_reports_the_altitude_above_the_nearest_exclusion_sphere() {
    let sky = Sky::solar_system();
    let (rig, targets) = orbiting_earth(&sky);
    let (_, out) = rig.update(&neutral_input(), &targets, &[], DT_S);
    let earth = target_of(&targets, EARTH);
    let expected = distance_m(&rig.view(), &earth) - (earth.radius_m + earth.min_altitude_m);
    assert!((out.altitude_m.expect("altitude") - expected).abs() < 1.0e-3);
    assert_eq!(
        rig.update(&neutral_input(), &[], &[], DT_S).1.altitude_m,
        None
    );
}

#[test]
fn target_removed_switches_to_free_without_jump() {
    let sky = Sky::solar_system();
    let (rig, targets) = orbiting_earth(&sky);
    let without_earth: Vec<NavTarget> = targets.iter().copied().filter(|t| t.id != EARTH).collect();
    let (next, out) = rig.update(&neutral_input(), &without_earth, &[], DT_S);
    assert_eq!(next.mode(), CameraMode::Free);
    same_pose(&next.view(), &rig.view());
    assert_eq!(out.arrived, None);
}

#[test]
fn pending_mode_resolves_on_next_update() {
    let sky = Sky::solar_system();
    let targets = sky.targets(0.0);
    let earth = target_of(&targets, EARTH);
    let free = camera_near(&earth, DVec3::new(0.7, 0.2, 0.5), earth.radius_m * 4.0);
    assert_eq!(free.mode(), CameraMode::Free);
    let asked = free.with_mode(CameraModeRequest::Orbit);
    same_pose(&asked.view(), &free.view());
    let (resolved, _) = asked.update(&neutral_input(), &targets, &[], DT_S);
    assert_eq!(resolved.mode(), CameraMode::Orbit { target: EARTH });
    let follow = resolved
        .with_mode(CameraModeRequest::Follow)
        .update(&neutral_input(), &targets, &[], DT_S)
        .0;
    assert_eq!(follow.mode(), CameraMode::Follow { target: EARTH });
    let freed = follow.with_mode(CameraModeRequest::Free);
    assert_eq!(freed.mode(), CameraMode::Free);
    same_pose(&freed.view(), &follow.view());
}

#[test]
fn with_mode_orbit_from_free_picks_the_nearest_body() {
    let sky = Sky::solar_system();
    let targets = sky.targets(0.0);
    for (id, expected) in [(MOON, MOON), (SATURN, SATURN), (EARTH, EARTH)] {
        let body = target_of(&targets, id);
        let rig = camera_near(&body, DVec3::new(0.3, 0.9, 0.1), body.radius_m * 3.0);
        let resolved = rig
            .with_mode(CameraModeRequest::Orbit)
            .update(&neutral_input(), &targets, &[], DT_S)
            .0;
        assert_eq!(resolved.mode(), CameraMode::Orbit { target: expected });
    }
}

#[test]
fn mode_reports_pending_requests() {
    let sky = Sky::solar_system();
    let (orbit, targets) = orbiting_earth(&sky);
    // Vol demandé : le mode demandé est annoncé tout de suite.
    assert_eq!(
        orbit.fly_to(SATURN).mode(),
        CameraMode::FlyTo { target: SATURN }
    );
    // Suivi demandé pendant une orbite : même cible, nouveau mode.
    assert_eq!(
        orbit.with_mode(CameraModeRequest::Follow).mode(),
        CameraMode::Follow { target: EARTH }
    );
    // Orbit demandé depuis le mode libre sans cible mémorisée : mode courant (aucune cible connue).
    let earth = target_of(&targets, EARTH);
    let free = camera_near(&earth, DVec3::X, earth.radius_m * 4.0);
    assert_eq!(
        free.with_mode(CameraModeRequest::Orbit).mode(),
        CameraMode::Free
    );
    // Avec une cible mémorisée (dernière cible suivie) : Orbit sur cette cible.
    let remembered = orbit
        .with_mode(CameraModeRequest::Free)
        .with_mode(CameraModeRequest::Orbit);
    assert_eq!(remembered.mode(), CameraMode::Orbit { target: EARTH });
    // Vol vers une cible inconnue : demande abandonnée, mode inchangé.
    let abandoned = orbit
        .fly_to(ObjectId(12_345))
        .update(&neutral_input(), &targets, &[], DT_S)
        .0;
    assert_eq!(abandoned.mode(), CameraMode::Orbit { target: EARTH });
}

#[test]
fn movement_keys_or_pan_leave_the_target_for_free_navigation() {
    let sky = Sky::solar_system();
    let (rig, targets) = orbiting_earth(&sky);
    let walk = NavInput {
        keys: KeyState {
            forward: true,
            ..KeyState::default()
        },
        ..neutral_input()
    };
    assert_eq!(
        rig.update(&walk, &targets, &[], DT_S).0.mode(),
        CameraMode::Free
    );
    let pan = NavInput {
        pan_px: [10.0, 0.0],
        ..neutral_input()
    };
    assert_eq!(
        rig.update(&pan, &targets, &[], DT_S).0.mode(),
        CameraMode::Free
    );
    let shift_only = NavInput {
        keys: KeyState {
            fast: true,
            ..KeyState::default()
        },
        ..neutral_input()
    };
    assert_eq!(
        rig.update(&shift_only, &targets, &[], DT_S).0.mode(),
        CameraMode::Orbit { target: EARTH }
    );
}
