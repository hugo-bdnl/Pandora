//! U1a : machine des modes, validation des entrées à la frontière (tests t8 et t9 du plan U1, § 4).
#![allow(clippy::disallowed_methods)] // D3 concerne la physique ; ces tests construisent des poses et des mesures

mod support;

use glam::DVec3;
use pandora_coords::{CameraView, UniversePos};
use pandora_model::ObjectId;
use pandora_navigation::{
    CameraMode, CameraModeRequest, CameraRig, KeyState, MAX_DISTANCE_FROM_SUN_M, NavInput,
    NavTarget,
};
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
        shape: None,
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
fn the_output_reports_the_altitude_above_the_surface_of_the_nearest_body() {
    let sky = Sky::solar_system();
    let targets = sky.targets(0.0);
    // Terre à 400 km (limite D39) et Lune à 0,1 rayon : altitude de surface, pas de la sphère d'exclusion.
    for (id, altitude_m) in [(EARTH, 400_000.0), (MOON, 0.1 * 1_737_400.0)] {
        let body = target_of(&targets, id);
        let rig = camera_near(&body, DVec3::new(0.7, 0.2, 0.5), body.radius_m + altitude_m)
            .with_mode(CameraModeRequest::Orbit);
        let (rig, out) = rig.update(&neutral_input(), &targets, &[], DT_S);
        let reported = out.altitude_m.expect("altitude");
        assert!(
            (reported - altitude_m).abs() < 1.0,
            "{id:?} : {reported} contre {altitude_m}"
        );
        assert!((surface_altitude_m(&rig.view(), &body) - altitude_m).abs() < 1.0);
    }
    let (rig, _) = orbiting_earth(&sky);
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
fn roll_input(right: bool) -> NavInput {
    NavInput {
        keys: KeyState {
            roll_left: !right,
            roll_right: right,
            ..KeyState::default()
        },
        ..neutral_input()
    }
}

#[test]
fn roll_in_tracking_keeps_the_mode_distance_and_centring() {
    // Roulis en orbite et en suivi (tableau Q2) : même mode, même position, cible centrée, haut tourné de
    // `ROLL_RATE_RAD_PER_S` (1 rad/s, plan § 2.3).
    const FRAMES: usize = 30;
    let sky = Sky::solar_system();
    let (orbit, targets) = orbiting_earth(&sky);
    let earth = target_of(&targets, EARTH);
    let follow = orbit
        .with_mode(CameraModeRequest::Follow)
        .update(&neutral_input(), &targets, &[], DT_S)
        .0;
    for (rig, mode) in [
        (orbit, CameraMode::Orbit { target: EARTH }),
        (follow, CameraMode::Follow { target: EARTH }),
    ] {
        for right in [true, false] {
            let start = rig.view();
            let mut rolled = rig.clone();
            for _ in 0..FRAMES {
                rolled = rolled.update(&roll_input(right), &targets, &[], DT_S).0;
                assert_eq!(rolled.mode(), mode);
                assert!(centre_error_px(&rolled.view(), &earth) <= 0.5);
            }
            let end = rolled.view();
            let d0 = distance_m(&start, &earth);
            assert!((distance_m(&end, &earth) / d0 - 1.0).abs() < 1.0e-12);
            assert!(UniversePos::delta_m(start.position, end.position).length() < 1.0e-6 * d0);
            let expected = FRAMES as f64 * DT_S;
            let angle = start.up().angle_between(end.up());
            assert!(
                (angle - expected).abs() < 1.0e-9,
                "roulis {angle} rad contre {expected}"
            );
            // Sens : roulis à droite = rotation positive autour de l'axe de visée.
            let forward = start.orientation * -DVec3::Z;
            assert_eq!(start.up().cross(end.up()).dot(forward) > 0.0, right);
        }
    }
}

#[test]
fn oversized_radii_are_ignored() {
    let sky = Sky::solar_system();
    let (rig, targets) = orbiting_earth(&sky);
    let reference = rig.update(&scroll_input(2.0), &targets, &[], DT_S).0;
    let earth = target_of(&targets, EARTH);
    let make = |id: u64, radius_m: f64, min_altitude_m: f64| NavTarget {
        id: ObjectId(950 + id),
        position: earth.position,
        radius_m,
        min_altitude_m,
        is_light_source: false,
        shape: None,
    };
    let mut polluted = targets.clone();
    polluted.extend([
        make(1, f64::MAX, 0.0),
        make(2, 1.0e300, 0.0),
        make(3, f64::MAX, f64::MAX), // somme infinie
        make(4, 1.0e6, f64::MAX),
        make(5, MAX_DISTANCE_FROM_SUN_M, 0.0),
    ]);
    let (next, out) = rig.update(&scroll_input(2.0), &polluted, &[], DT_S);
    same_pose(&next.view(), &reference.view());
    assert_eq!(next.mode(), reference.mode());
    let expected = rig
        .update(&scroll_input(2.0), &targets, &[], DT_S)
        .1
        .altitude_m;
    assert_eq!(out.altitude_m, expected);
    // Un tel corps n'est pas non plus une cible de mode.
    let rig = camera_near(&earth, DVec3::X, earth.radius_m * 4.0);
    let only_huge = [make(1, f64::MAX, 0.0)];
    let (next, _) =
        rig.with_mode(CameraModeRequest::Orbit)
            .update(&neutral_input(), &only_huge, &[], DT_S);
    assert_eq!(next.mode(), CameraMode::Free);
}

#[test]
fn a_target_that_leaves_the_representable_range_frees_the_camera_without_a_jump() {
    let sky = Sky::solar_system();
    let (rig, targets) = orbiting_earth(&sky);
    let moved: Vec<NavTarget> = targets
        .iter()
        .map(|t| {
            if t.id == EARTH {
                NavTarget {
                    position: UniversePos {
                        cell: [i64::MAX - 1, 0, 0],
                        offset_m: DVec3::ZERO,
                    },
                    ..*t
                }
            } else {
                *t
            }
        })
        .collect();
    let (next, _) = rig.update(&scroll_input(3.0), &moved, &[], DT_S);
    assert_eq!(next.mode(), CameraMode::Free);
    same_pose(&next.view(), &rig.view());
}

#[test]
fn clamped_camera_next_to_the_outer_bound_keeps_a_consistent_offset() {
    // Cible à 10^6 m de la sphère de 10^5 au : la distance maximale retombe sur le plancher 2ρ, la caméra posée à
    // 10^7 m dépasse la sphère et est ramenée dessus ; le décalage mémorisé doit suivre (branche `shifted_offset`).
    let target = NavTarget {
        id: ObjectId(77),
        position: pandora_model::galactic::solar_system_origin()
            .try_add(DVec3::X * (MAX_DISTANCE_FROM_SUN_M - 1.0e6))
            .expect("position finie"),
        radius_m: 6_371_008.4,
        min_altitude_m: 400_000.0,
        is_light_source: false,
        shape: None,
    };
    let rig = camera_near(&target, DVec3::X, 1.0e7).with_mode(CameraModeRequest::Orbit);
    let (rig, _) = rig.update(&neutral_input(), &[target], &[], DT_S);
    assert_eq!(
        rig.mode(),
        CameraMode::Orbit {
            target: ObjectId(77)
        }
    );
    assert!(origin_distance_m(&rig.view()) <= MAX_DISTANCE_FROM_SUN_M * (1.0 + 1.0e-12));
    assert!((distance_m(&rig.view(), &target) - 1.0e6).abs() < 1.0);
    // Un demi-tour autour de la cible : le décalage ramené (10^6 m) tourne, pas le décalage d'origine (10^7 m).
    let drag = NavInput {
        drag_px: [VIEWPORT_PX[1] as f32, 0.0],
        ..neutral_input()
    };
    let (turned, _) = rig.update(&drag, &[target], &[], DT_S);
    let d = distance_m(&turned.view(), &target);
    assert!(d < 2.0e6, "distance après rotation : {d} m");
    assert!(origin_distance_m(&turned.view()) <= MAX_DISTANCE_FROM_SUN_M * (1.0 + 1.0e-12));
    assert!(centre_error_px(&turned.view(), &target) <= 0.5);
}

/// Cibles de la Terre et d'un « Soleil » placé à `sun_dir` (unitaire) à 1 au de la Terre.
fn earth_and_sun(sun_dir: DVec3) -> Vec<NavTarget> {
    let earth = target_of(&Sky::solar_system().targets(0.0), EARTH);
    let sun = NavTarget {
        id: SUN,
        position: earth
            .position
            .try_add(sun_dir * AU_M)
            .expect("position finie"),
        radius_m: 695_700_000.0,
        min_altitude_m: 69_570_000.0,
        is_light_source: true,
        shape: None,
    };
    vec![earth, sun]
}

#[test]
fn opposite_light_direction_in_follow_keeps_the_camera_on_its_side_of_the_ecliptic() {
    let north = ecliptic_north();
    // Directions dans le plan de l'écliptique : l'axe arbitraire d'un arc de 180° varie d'une direction à l'autre.
    let directions = [
        DVec3::X,
        DVec3::X.cross(north),
        -DVec3::X,
        north.cross(DVec3::X),
    ];
    for sun_dir in directions {
        let first = earth_and_sun(sun_dir);
        let earth = first[0];
        let rig = camera_near(&earth, DVec3::new(0.8, -0.5, 0.35), earth.radius_m * 6.0)
            .with_mode(CameraModeRequest::Follow);
        let (rig, _) = rig.update(&neutral_input(), &first, &[], DT_S);
        let (rig, _) = rig.update(&neutral_input(), &first, &[], DT_S);
        let before = UniversePos::delta_m(earth.position, rig.view().position);
        let side = before.dot(north);
        assert!(side > 0.0);
        let (flipped, _) = rig.update(&neutral_input(), &earth_and_sun(-sun_dir), &[], DT_S);
        let view = flipped.view();
        let offset = UniversePos::delta_m(earth.position, view.position);
        assert!(
            (offset.dot(north) / side - 1.0).abs() < 1.0e-9,
            "composante sur le nord conservée : {} contre {side}",
            offset.dot(north)
        );
        assert!(view.up().dot(north) > 0.0, "tête renversée");
        assert!(centre_error_px(&view, &earth) <= 0.5);
        // Demi-tour autour du nord : la partie horizontale du décalage est opposée.
        let horizontal = |v: DVec3| v - north * v.dot(north);
        assert!((horizontal(offset) + horizontal(before)).length() < 1.0e-9 * before.length());
    }
}
