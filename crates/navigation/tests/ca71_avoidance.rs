//! CA-71 (EF-09, EF-10b) : non-traversée des corps pendant le vol (cas F1 et f5 du plan U1, § 4). Aides communes :
//! `tests/flight_support`, éphémérides synthétiques : `tests/support`.
#![allow(clippy::disallowed_methods)] // D3 concerne la physique ; ces tests construisent des poses et des mesures

mod flight_support;
mod support;

use glam::DVec3;
use pandora_coords::{CameraView, UniversePos};
use pandora_model::ObjectId;
use pandora_model::galactic::solar_system_origin;
use pandora_navigation::{
    CameraModeRequest, CameraRig, KeyState, NavInput, NavTarget, min_altitude_m,
};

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

// ---------------------------------------------------------------------------------------------------------------
// Éphémérides mobiles (1 an/s) : un corps qui avance de plus de `MAX_BODY_JUMP_RHO rho` par image n'a plus de test de
// segment (m2) ; la non-traversée du vol repose alors sur la projection par échantillon et les bosses d'évitement.

/// Distance minimale (m) au centre du corps du segment `r_(k-1) -> r_k` de la position relative `r = caméra - corps`
/// (corps à la position de chaque image), sur tout le vol, et distance minimale des échantillons.
fn moving_clearance_m(flight: &SkyFlight, id: ObjectId) -> (f64, f64) {
    let mut previous = offset_to(&flight.start, &target_of(&flight.start_targets, id));
    let (mut chord, mut sample) = (f64::INFINITY, f64::INFINITY);
    for (s, targets) in flight.samples.iter().zip(&flight.frames) {
        let r = offset_to(&s.view, &target_of(targets, id));
        let v = r - previous;
        let t = (-previous.dot(v) / v.length_squared().max(f64::MIN_POSITIVE)).clamp(0.0, 1.0);
        chord = chord.min((previous + v * t).length());
        sample = sample.min(r.length());
        previous = r;
    }
    (chord, sample)
}

#[test]
fn ca71_flight_clears_the_bodies_with_moving_ephemerides() {
    let sky = Sky::solar_system();
    let mut failures = Vec::new();
    for altitude_m in [400.0e3, 36.0e6] {
        for target in [SATURN, MOON] {
            for dt_s in [FINE_DT_S, FRAME_DT_S] {
                let flight = fly_in_sky(&sky, altitude_m, target, YEAR_S, dt_s);
                for id in [EARTH, target] {
                    let body = target_of(&flight.start_targets, id);
                    let rho = body.radius_m + body.min_altitude_m;
                    let (chord, sample) = moving_clearance_m(&flight, id);
                    eprintln!(
                        "moving {altitude_m} m -> {target:?} dt {dt_s:.4} corps {id:?} : segment / R = {:.4}, échantillon / rho = {:.4}",
                        chord / body.radius_m,
                        sample / rho
                    );
                    if chord < body.radius_m || sample < rho * (1.0 - 1.0e-9) {
                        failures.push(format!(
                            "{altitude_m} m -> {target:?} dt {dt_s} corps {id:?} : segment {chord} m, échantillon {sample} m"
                        ));
                    }
                }
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// Mode libre, touche « avancer » tenue, corps à 1 an/s : la caméra libre est fixe dans le repère inertiel, le
/// segment `prev -> next` est testé contre les positions de l'image (les deux extrémités sont de cette image : aucun
/// faux contact possible, contrairement au vol dont la pose précédente suit un corps). Aucun saut : le pas de la
/// caméra ne dépasse jamais `FREE_SPEED_PER_S × h × dt` (`h` : altitude au-dessus du corps le plus proche de l'image).
#[test]
fn ca71_free_navigation_does_not_jump_with_moving_ephemerides() {
    let sky = Sky::solar_system();
    let forward = NavInput {
        keys: KeyState {
            forward: true,
            ..KeyState::default()
        },
        ..neutral_input()
    };
    let mut worst: f64 = 0.0;
    for altitude_m in [400.0e3, 36.0e6] {
        for dt_s in [FINE_DT_S, FRAME_DT_S] {
            let t0 = sky.targets(0.0);
            let earth = target_of(&t0, EARTH);
            let mut rig = start_rig(&earth, START_DIR, earth.radius_m + altitude_m);
            let mut previous = rig.view();
            for n in 1..=200 {
                let targets = sky.targets(YEAR_S * n as f64 * dt_s);
                let h = targets
                    .iter()
                    .map(|b| (distance_m(&previous, b) - b.radius_m).max(0.0))
                    .fold(f64::INFINITY, f64::min);
                rig = rig.update(&forward, &targets, &[], dt_s).0;
                let step = moved_m(&previous, &rig.view());
                let allowed = h * dt_s * (1.0 + 1.0e-9) + 1.0e-6;
                worst = worst.max(step / allowed);
                assert!(
                    step <= allowed,
                    "{altitude_m} m, dt {dt_s} image {n} : pas {step} m > {allowed} m"
                );
                previous = rig.view();
            }
        }
    }
    eprintln!("libre mobile : pas / pas autorisé au plus {worst:.4}");
}

/// Phases de départ balayées pour Phobos et Deimos : le contact avec une lune de 10 km n'arrive que pour quelques-unes (aucune dans ce banc : les bosses
/// d'évitement et la projection tiennent seules ; le test de segment est couvert par `fly_to.rs`, m2b).
const MOON_PHASES: usize = 24;

/// Vol Terre -> Mars en temps accéléré (60 Hz) : dans le repère de Phobos et de Deimos, aucun segment entre deux poses
/// ne traverse la sphère d'exclusion `rho`, pour 24 phases des lunes. Phobos avance de 1,4e4 m par image (relativement
/// à Mars) à 5 min/s, sous `MAX_BODY_JUMP_RHO rho` ; Mars avance de 3,5e7 m par image à 5 min/s. Avant le correctif
/// de `body_frames` (déplacement inertiel au lieu du déplacement relatif à la cible), les lunes perdaient leur test
/// de segment dès ce débit.
#[test]
fn ca71_flight_to_mars_does_not_cross_the_moons_in_accelerated_time() {
    let mut failures = Vec::new();
    for (rate_s_per_s, target) in [300.0, 3_600.0, DAY_S, YEAR_S]
        .into_iter()
        .flat_map(|rate| [MARS, PHOBOS, DEIMOS].map(|target| (rate, target)))
    {
        let mut worst = [f64::INFINITY; 2];
        for k in 0..MOON_PHASES {
            let phase = std::f64::consts::TAU * k as f64 / MOON_PHASES as f64;
            let sky = mars_sky(phase, phase + 1.0);
            let flight = fly_in_sky(&sky, 400.0e3, target, rate_s_per_s, FRAME_DT_S);
            for (slot, id) in [PHOBOS, DEIMOS].into_iter().enumerate() {
                let body = target_of(&flight.start_targets, id);
                let rho = body.radius_m + body.min_altitude_m;
                let (chord, sample) = moving_clearance_m(&flight, id);
                worst[slot] = worst[slot].min(chord / rho);
                if chord < rho * (1.0 - 1.0e-9) || sample < rho * (1.0 - 1.0e-9) {
                    failures.push(format!(
                        "{rate_s_per_s} s/s, phase {k}/{MOON_PHASES}, corps {id:?} : segment {chord} m, échantillon {sample} m, rho {rho} m"
                    ));
                }
            }
        }
        eprintln!(
            "-> {target:?} {rate_s_per_s} s/s : segment / rho minimal, Phobos {:.2}, Deimos {:.2}",
            worst[0], worst[1]
        );
    }
    assert!(
        failures.is_empty(),
        "{} échecs, premiers : {:#?}",
        failures.len(),
        &failures[..failures.len().min(5)]
    );
}
