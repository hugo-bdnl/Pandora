//! CA-71 (EF-09, EF-10b) : non-traversée des corps pendant le vol (cas F1 et f5 du plan U1, § 4). Aides communes :
//! `tests/flight_support`, éphémérides synthétiques : `tests/support`.
#![allow(clippy::disallowed_methods)] // D3 concerne la physique ; ces tests construisent des poses et des mesures

mod flight_support;
mod support;

use glam::DVec3;
use pandora_coords::{CameraView, UniversePos};
use pandora_model::ObjectId;
use pandora_model::galactic::solar_system_origin;
use pandora_navigation::{CameraModeRequest, CameraRig, NavTarget, min_altitude_m};

use flight_support::*;
use support::*;

/// Vénus posée près de la trajectoire de la caméra à la fraction `at_fraction` du vol, décalée latéralement (à
/// la direction de marche) de `lateral_rho` fois sa sphère d'exclusion.
fn venus_near_the_path(control: &[Sample], at_fraction: f64, lateral_rho: f64) -> NavTarget {
    let k = (control.len() as f64 * at_fraction) as usize;
    let tangent =
        UniversePos::delta_m(control[k].view.position, control[k + 1].view.position).normalize();
    let lateral = tangent.cross(ecliptic_north()).normalize();
    let rho = VENUS_RADIUS_M + min_altitude_m(Some("299"), VENUS_RADIUS_M);
    let centre = UniversePos::delta_m(solar_system_origin(), control[k].view.position)
        + lateral_rho * rho * lateral;
    fixed_body(VENUS, centre, VENUS_RADIUS_M, Some("299"))
}

/// Distance minimale (m) du segment `a -> b` au centre de `body`.
fn segment_distance_m(a: &CameraView, b: &CameraView, body: &NavTarget) -> f64 {
    let p0 = UniversePos::delta_m(body.position, a.position);
    let v = UniversePos::delta_m(a.position, b.position);
    let s = (-p0.dot(v) / v.length_squared().max(f64::MIN_POSITIVE)).clamp(0.0, 1.0);
    (p0 + s * v).length()
}

/// Marges d'un vol, tous corps de la scène confondus : distance minimale des **échantillons** à la sphère
/// d'exclusion (en `rho`) et des **segments** entre images consécutives au centre (en rayons `R`).
#[derive(Debug, Clone, Copy)]
struct Clearance {
    sample_over_rho: f64,
    chord_over_radius: f64,
}

fn clearance(start: &CameraView, samples: &[Sample], scene: &[NavTarget]) -> Clearance {
    let mut result = Clearance {
        sample_over_rho: f64::INFINITY,
        chord_over_radius: f64::INFINITY,
    };
    let mut previous = *start;
    for sample in samples {
        for body in scene {
            let rho = body.radius_m + body.min_altitude_m;
            result.sample_over_rho = result
                .sample_over_rho
                .min(distance_m(&sample.view, body) / rho);
            let chord = segment_distance_m(&previous, &sample.view, body);
            result.chord_over_radius = result.chord_over_radius.min(chord / body.radius_m);
        }
        previous = sample.view;
    }
    result
}

/// Vol de `rig` vers `target` dans `scene` à `dt_s` ; vérifie la non-traversée (échantillons >= rho, segments >= R).
fn fly_and_check(
    label: &str,
    rig: &CameraRig,
    scene: &[NavTarget],
    target: ObjectId,
    dt_s: f64,
) -> (Vec<Sample>, Clearance) {
    let (samples, _) = fly(&rig.fly_to(target), scene, dt_s);
    let c = clearance(&rig.view(), &samples, scene);
    eprintln!(
        "{label} (dt {dt_s:.4}) : échantillon / rho = {:.4}, segment / R = {:.4}",
        c.sample_over_rho, c.chord_over_radius
    );
    assert!(
        c.sample_over_rho >= 1.0 - 1.0e-9,
        "{label} (dt {dt_s}) : échantillon à {:.4} rho",
        c.sample_over_rho
    );
    assert!(
        c.chord_over_radius >= 1.0,
        "{label} (dt {dt_s}) : segment à {:.4} R du centre",
        c.chord_over_radius
    );
    (samples, c)
}

/// Départ derrière la Terre, alignée avec le Soleil et Saturne : le point visé (la Terre), le Soleil et la cible
/// sont sur une droite que la caméra suivrait de plein fouet.
fn aligned_behind_earth(scene: &[NavTarget]) -> CameraRig {
    start_rig(&target_of(scene, EARTH), -DVec3::X, EARTH_36000_KM_M)
}

#[test]
fn ca71_flight_goes_around_bodies() {
    let plain = static_scene(&[]);
    let (earth, saturn) = (target_of(&plain, EARTH), target_of(&plain, SATURN));
    let rig = start_rig(&earth, START_DIR, EARTH_36000_KM_M);
    for dt_s in [FINE_DT_S, FRAME_DT_S] {
        let (control, _) = fly(&rig.fly_to(SATURN), &plain, dt_s);
        // Vénus à droite de la trajectoire (zone douce), tangente, puis en plein sur la trajectoire.
        for lateral_rho in [1.3, 0.3, 0.0] {
            let venus = venus_near_the_path(&control, 0.12, lateral_rho);
            let scene = static_scene(&[venus]);
            let label = format!("f5 Vénus à {lateral_rho} rho");
            let (samples, _) = fly_and_check(&label, &rig, &scene, SATURN, dt_s);
            if dt_s == FINE_DT_S {
                let q = perceptual_speeds(&rig.view(), &samples, &earth, &saturn);
                assert_profile_is_continuous(&q, &label);
            }
        }
        // Terre, Soleil et Saturne alignés, caméra derrière la Terre.
        let behind = aligned_behind_earth(&plain);
        let (samples, _) = fly_and_check("f5 Terre-Soleil-Saturne", &behind, &plain, SATURN, dt_s);
        if dt_s == FINE_DT_S {
            let q = perceptual_speeds(&behind.view(), &samples, &earth, &saturn);
            assert_profile_is_continuous(&q, "f5 Terre-Soleil-Saturne");
        }
    }
}
// ---------------------------------------------------------------------------------------------------------------
// F1 : la cible est derrière le corps de départ

/// Plus grand écart entre deux pas successifs (m), rapporté au plus grand pas : continuité de la vitesse de la caméra.
fn step_jump_over_max(start: &CameraView, samples: &[Sample]) -> f64 {
    let mut previous = *start;
    let steps: Vec<f64> = samples
        .iter()
        .map(|s| {
            let step = moved_m(&previous, &s.view);
            previous = s.view;
            step
        })
        .collect();
    let max = steps.iter().copied().fold(0.0, f64::max);
    let jump = steps
        .windows(2)
        .map(|p| (p[1] - p[0]).abs())
        .fold(0.0, f64::max);
    jump / max
}

/// Caméra en orbite de la Terre, du côté opposé à la Lune (Lune « derrière » la Terre), `degrees` degrés hors de l'axe.
fn orbit_far_side_of_the_moon(scene: &[NavTarget], distance_m: f64, degrees: f64) -> CameraRig {
    let a = degrees.to_radians();
    let dir = (-ecliptic_y() * a.cos() + DVec3::X * a.sin()).normalize();
    let rig =
        start_rig(&target_of(scene, EARTH), dir, distance_m).with_mode(CameraModeRequest::Orbit);
    rig.update(&neutral_input(), scene, &[], FRAME_DT_S).0
}

/// Caméra libre à 2e7 m de la Terre, la Terre dans le dos, regardant `degrees` degrés hors de la direction de `target`.
fn free_earth_behind(scene: &[NavTarget], axis: DVec3, side: DVec3, degrees: f64) -> CameraRig {
    let a = degrees.to_radians();
    let earth = target_of(scene, EARTH);
    let position = earth
        .position
        .try_add(axis * 2.0e7)
        .expect("position finie");
    let look = (axis * a.cos() + side * a.sin()).normalize();
    CameraRig::new(CameraView::looking_along(
        position,
        look,
        ecliptic_north(),
        FOV_Y_RAD,
    ))
}

#[test]
fn ca71_flight_clears_the_departure_body_when_the_target_is_behind_it() {
    let scene = static_scene(&[]);
    let mut cases: Vec<(String, CameraRig, ObjectId)> = Vec::new();
    for degrees in [0.0, 1.0, 2.0, 10.0, 30.0] {
        for (name, distance) in [
            ("400 km", EARTH_RADIUS_M + 400_000.0),
            ("36 000 km", EARTH_36000_KM_M),
        ] {
            let rig = orbit_far_side_of_the_moon(&scene, distance, degrees);
            cases.push((
                format!("F1 orbite Terre {name} -> Lune, {degrees} deg"),
                rig,
                MOON,
            ));
        }
        let (axis, side) = (DVec3::X, ecliptic_y());
        let rig = free_earth_behind(&scene, axis, side, degrees);
        cases.push((
            format!("F1 libre Terre dans le dos -> Saturne, {degrees} deg"),
            rig,
            SATURN,
        ));
        let rig = free_earth_behind(&scene, ecliptic_y(), DVec3::X, degrees);
        cases.push((
            format!("F1 libre Terre dans le dos -> Lune, {degrees} deg"),
            rig,
            MOON,
        ));
    }
    for (label, rig, target) in &cases {
        for dt_s in [FINE_DT_S, FRAME_DT_S] {
            let (samples, _) = fly_and_check(label, rig, &scene, *target, dt_s);
            if dt_s == FINE_DT_S {
                let jump = step_jump_over_max(&rig.view(), &samples);
                eprintln!("{label} : saut de pas max / pas max = {jump:.4}");
                assert!(jump <= 0.02, "{label} : saut de vitesse {jump}");
            }
        }
    }
}
