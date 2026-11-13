//! CA-70 (EF-09, EF-09b) : orbite et suivi d'un corps en mouvement, zoom logarithmique, bornes D39 et 10^5 au.
//! Tests t1 à t6 et t10 du plan U1 (§ 4, sous-lot U1a). Éphémérides synthétiques : `tests/support`.
#![allow(clippy::disallowed_methods)] // D3 concerne la physique ; ces tests construisent des poses et des mesures

mod support;

use glam::DVec3;
use pandora_coords::{CameraView, UniversePos};
use pandora_model::ObjectId;
use pandora_navigation::{
    CameraMode, CameraModeRequest, CameraRig, MAX_DISTANCE_FROM_SUN_M, NavInput,
};
use support::*;

/// Facteur de temps du test CA-70 : 1 an par seconde murale.
const ONE_YEAR_PER_S: f64 = YEAR_S;
/// Nombre d'images du test de distance (EF-09) : 3 600 images, `dt` de 8 à 33 ms.
const FRAMES: usize = 3_600;
/// Images pendant lesquelles l'instant simulé est figé (cas « instant figé »).
const FROZEN_RANGE: std::ops::Range<usize> = 1_000..1_030;

/// Une image de la course : la vue et les cibles de l'image.
struct Frame {
    view: CameraView,
    targets: Vec<pandora_navigation::NavTarget>,
}

/// Caméra libre à `distance_m` du centre de `id`, puis demande d'orbite ou de suivi.
fn tracking_rig(sky: &Sky, id: ObjectId, distance_m: f64, follow: bool) -> CameraRig {
    let target = target_of(&sky.targets(0.0), id);
    let request = if follow {
        CameraModeRequest::Follow
    } else {
        CameraModeRequest::Orbit
    };
    camera_near(&target, DVec3::new(0.8, -0.5, 0.35), distance_m).with_mode(request)
}

/// `FRAMES` images à 1 an/s, `dt` irréguliers (graine 1), instant figé sur `FROZEN_RANGE`.
fn run_tracking(sky: &Sky, id: ObjectId, distance_m: f64, follow: bool) -> Vec<Frame> {
    let mut rig = tracking_rig(sky, id, distance_m, follow);
    let mut rng = Lcg(1);
    let mut t_sim_s = 0.0;
    // Image d'établissement à l'instant 0 : la demande d'orbite ou de suivi est résolue là où la caméra a été posée.
    rig = rig
        .update(&neutral_input(), &sky.targets(0.0), &[], 0.016)
        .0;
    let mut frames = Vec::with_capacity(FRAMES);
    for i in 0..FRAMES {
        let dt_s = rng.range(0.008, 0.033);
        if !FROZEN_RANGE.contains(&i) {
            t_sim_s += dt_s * ONE_YEAR_PER_S;
        }
        let targets = sky.targets(t_sim_s);
        rig = rig.update(&neutral_input(), &targets, &[], dt_s).0;
        frames.push(Frame {
            view: rig.view(),
            targets,
        });
    }
    frames
}

/// Les six cas du plan : Terre à 400 km, Terre à 36 000 km d'altitude, Lune à 0,1 rayon ; orbite et suivi.
fn tracking_cases() -> Vec<(&'static str, ObjectId, f64, bool)> {
    let earth_r = 6_371_008.4;
    let moon_r = 1_737_400.0;
    let mut cases = Vec::new();
    for follow in [false, true] {
        cases.push(("Terre 400 km", EARTH, earth_r + 400_000.0, follow));
        cases.push(("Terre 36 000 km", EARTH, earth_r + 36_000_000.0, follow));
        cases.push(("Lune 0,1 R", MOON, moon_r * 1.1, follow));
    }
    cases
}

#[test]
fn ca70_follow_keeps_distance_within_one_percent_for_60_simulated_s_at_one_year_per_s() {
    let sky = Sky::solar_system();
    let mut worst = 0.0_f64;
    for (name, id, distance, follow) in tracking_cases() {
        let frames = run_tracking(&sky, id, distance, follow);
        let d0 = distance_m(&frames[0].view, &target_of(&frames[0].targets, id));
        for f in &frames {
            let d = distance_m(&f.view, &target_of(&f.targets, id));
            let err = (d / d0 - 1.0).abs();
            worst = worst.max(err);
            assert!(err <= 0.01, "{name} suivi={follow} : |d/d0 - 1| = {err}");
        }
    }
    println!("t1 max |d/d0 - 1| = {worst:e}");
}

#[test]
fn ca70_tracked_target_stays_centred_within_half_a_pixel() {
    let sky = Sky::solar_system();
    let mut worst = 0.0_f64;
    for (name, id, distance, follow) in tracking_cases() {
        for f in run_tracking(&sky, id, distance, follow) {
            let err = centre_error_px(&f.view, &target_of(&f.targets, id));
            worst = worst.max(err);
            assert!(err <= 0.5, "{name} suivi={follow} : écart {err} px");
        }
    }
    println!("t2 écart max = {worst:e} px");
}

/// Altitude de surface de la Terre dans la course de zoom.
fn earth_altitude_m(rig: &CameraRig, targets: &[pandora_navigation::NavTarget]) -> f64 {
    surface_altitude_m(&rig.view(), &target_of(targets, EARTH))
}

/// Mesures cumulées de la course de zoom (t3).
struct ZoomStats {
    prev_ln: f64,
    prev_delta: f64,
    max_origin: f64,
    max_dln: f64,
    max_d2ln: f64,
    max_jitter: f64,
}

impl ZoomStats {
    fn new(initial_ln_d: f64) -> Self {
        Self {
            prev_ln: initial_ln_d,
            prev_delta: 0.0,
            max_origin: 0.0,
            max_dln: 0.0,
            max_d2ln: 0.0,
            max_jitter: 0.0,
        }
    }

    fn observe(
        &mut self,
        rig: &CameraRig,
        earth: &pandora_navigation::NavTarget,
        min_altitude_m: f64,
    ) {
        let view = rig.view();
        let altitude = surface_altitude_m(&view, earth);
        assert!(altitude >= min_altitude_m - 1.0e-3, "altitude {altitude} m");
        self.max_origin = self.max_origin.max(origin_distance_m(&view));
        let ln_d = distance_m(&view, earth).ln();
        let delta = ln_d - self.prev_ln;
        self.max_dln = self.max_dln.max(delta.abs());
        self.max_d2ln = self.max_d2ln.max((delta - self.prev_delta).abs());
        (self.prev_ln, self.prev_delta) = (ln_d, delta);
        self.max_jitter = self.max_jitter.max(centre_error_px(&view, earth));
    }
}

#[test]
fn ca70_zoom_from_400_km_above_earth_to_1e5_au_and_back() {
    const DT_S: f64 = 1.0 / 60.0;
    const FRAMES_PER_NOTCH: usize = 3;
    const MIN_ALTITUDE_M: f64 = 400_000.0;
    let sky = Sky::solar_system();
    let targets = sky.targets(0.0);
    let earth = target_of(&targets, EARTH);
    let mut rig = tracking_rig(&sky, EARTH, earth.radius_m + MIN_ALTITUDE_M, false);
    rig = rig.update(&neutral_input(), &targets, &[], DT_S).0;
    let mut stats = ZoomStats::new(distance_m(&rig.view(), &earth).ln());
    // Aller : un cran vers l'arrière toutes les 3 images jusqu'à la borne.
    for i in 0..4_000 {
        let notch = if i % FRAMES_PER_NOTCH == 0 { -1.0 } else { 0.0 };
        rig = rig.update(&scroll_input(notch), &targets, &[], DT_S).0;
        stats.observe(&rig, &earth, MIN_ALTITUDE_M);
        if origin_distance_m(&rig.view()) >= 0.9995 * MAX_DISTANCE_FROM_SUN_M {
            break;
        }
    }
    assert!(
        stats.max_origin >= 0.999 * MAX_DISTANCE_FROM_SUN_M,
        "borne atteinte : {}",
        stats.max_origin
    );
    // Prolongement : 50 crans de plus vers l'arrière contre la borne, mêmes critères.
    for i in 0..(50 * FRAMES_PER_NOTCH) {
        let notch = if i % FRAMES_PER_NOTCH == 0 { -1.0 } else { 0.0 };
        rig = rig.update(&scroll_input(notch), &targets, &[], DT_S).0;
        stats.observe(&rig, &earth, MIN_ALTITUDE_M);
    }
    // Retour : un cran vers l'avant toutes les 3 images, puis repos.
    for i in 0..4_000 {
        let notch = if i % FRAMES_PER_NOTCH == 0 { 1.0 } else { 0.0 };
        rig = rig.update(&scroll_input(notch), &targets, &[], DT_S).0;
        stats.observe(&rig, &earth, MIN_ALTITUDE_M);
    }
    for _ in 0..240 {
        rig = rig.update(&neutral_input(), &targets, &[], DT_S).0;
        stats.observe(&rig, &earth, MIN_ALTITUDE_M);
    }
    println!(
        "t3 max distance/borne = {:.12}, max |d ln d| = {:.4}, max |d2 ln d| = {:.4}, jitter = {:e} px",
        stats.max_origin / MAX_DISTANCE_FROM_SUN_M,
        stats.max_dln,
        stats.max_d2ln,
        stats.max_jitter
    );
    assert!(stats.max_origin <= MAX_DISTANCE_FROM_SUN_M * (1.0 + 1.0e-12));
    let back = earth_altitude_m(&rig, &targets);
    assert!(
        (back / MIN_ALTITUDE_M - 1.0).abs() <= 0.01,
        "retour à {back} m"
    );
    assert!(
        stats.max_dln <= 0.15 && stats.max_d2ln <= 0.05,
        "{} {}",
        stats.max_dln,
        stats.max_d2ln
    );
    assert!(
        stats.max_jitter <= 0.5,
        "tremblement {} px",
        stats.max_jitter
    );
}

#[test]
fn ca70_zoom_range_on_other_bodies_stops_at_a_tenth_of_the_radius() {
    const DT_S: f64 = 1.0 / 60.0;
    let sky = Sky::solar_system();
    let targets = sky.targets(0.0);
    for id in [MOON, SATURN, SUN] {
        let body = target_of(&targets, id);
        let mut rig = tracking_rig(&sky, id, body.radius_m * 30.0, false);
        for i in 0..600 {
            let notch = if i < 100 { 1.0 } else { 0.0 };
            rig = rig.update(&scroll_input(notch), &targets, &[], DT_S).0;
            let altitude = surface_altitude_m(&rig.view(), &body);
            assert!(
                altitude >= 0.1 * body.radius_m * (1.0 - 1.0e-9),
                "{id:?} : altitude {altitude}"
            );
        }
        let altitude = surface_altitude_m(&rig.view(), &body);
        assert!(
            (altitude / (0.1 * body.radius_m) - 1.0).abs() <= 0.01,
            "{id:?} : {altitude}"
        );
    }
}

/// Composante de `offset` le long du nord de l'écliptique, et sa partie horizontale.
fn split_vertical(offset: DVec3) -> (f64, DVec3) {
    let n = ecliptic_north();
    (offset.dot(n), offset - n * offset.dot(n))
}

fn camera_offset(rig: &CameraRig, target: &pandora_navigation::NavTarget) -> DVec3 {
    UniversePos::delta_m(target.position, rig.view().position)
}

fn drag_input(dx_px: f32, dy_px: f32) -> NavInput {
    NavInput {
        drag_px: [dx_px, dy_px],
        ..neutral_input()
    }
}

#[test]
fn ca70_drag_rotates_around_the_target() {
    const DT_S: f64 = 1.0 / 60.0;
    let sky = Sky::solar_system();
    let targets = sky.targets(0.0);
    let earth = target_of(&targets, EARTH);
    let rig = tracking_rig(&sky, EARTH, earth.radius_m * 5.0, false);
    let rig = rig.update(&neutral_input(), &targets, &[], DT_S).0;
    let before = camera_offset(&rig, &earth);
    let (vertical_before, horizontal_before) = split_vertical(before);
    // Une hauteur d'écran glissée à l'horizontale : une rotation de pi autour du nord de l'écliptique.
    let height = VIEWPORT_PX[1] as f32;
    let turned = rig.update(&drag_input(height, 0.0), &targets, &[], DT_S).0;
    let after = camera_offset(&turned, &earth);
    let (vertical_after, horizontal_after) = split_vertical(after);
    let d = before.length();
    assert!(
        (after.length() / d - 1.0).abs() < 1.0e-9,
        "distance inchangée"
    );
    assert!((vertical_after - vertical_before).abs() < 1.0e-9 * d);
    assert!(
        (horizontal_after + horizontal_before).length() < 1.0e-9 * d,
        "azimut + pi : {horizontal_after:?} contre {horizontal_before:?}"
    );
    assert!(
        centre_error_px(&turned.view(), &earth) < 0.5,
        "la cible reste centrée"
    );
    // Un quart de hauteur : un quart de demi-tour.
    let quarter = rig
        .update(&drag_input(height / 4.0, 0.0), &targets, &[], DT_S)
        .0;
    let (_, horizontal_quarter) = split_vertical(camera_offset(&quarter, &earth));
    let cos = horizontal_quarter
        .normalize()
        .dot(horizontal_before.normalize());
    assert!(
        (cos - (std::f64::consts::FRAC_PI_4).cos()).abs() < 1.0e-9,
        "cos = {cos}"
    );
}

#[test]
fn ca70_drag_elevation_is_limited_to_89_degrees() {
    const DT_S: f64 = 1.0 / 60.0;
    let sky = Sky::solar_system();
    let targets = sky.targets(0.0);
    let earth = target_of(&targets, EARTH);
    let mut rig = tracking_rig(&sky, EARTH, earth.radius_m * 5.0, false);
    rig = rig.update(&neutral_input(), &targets, &[], DT_S).0;
    for sign in [1.0_f32, -1.0] {
        for _ in 0..20 {
            rig = rig
                .update(&drag_input(0.0, sign * 500.0), &targets, &[], DT_S)
                .0;
            let offset = camera_offset(&rig, &earth);
            let elevation = (offset.dot(ecliptic_north()) / offset.length())
                .asin()
                .to_degrees();
            assert!(elevation.abs() <= 89.0 + 1.0e-6, "inclinaison {elevation}°");
            assert!(centre_error_px(&rig.view(), &earth) < 0.5);
            assert!(
                rig.view().up().dot(ecliptic_north()) > 0.0,
                "la caméra ne bascule pas"
            );
        }
        let offset = camera_offset(&rig, &earth);
        let elevation = (offset.dot(ecliptic_north()) / offset.length())
            .asin()
            .to_degrees();
        assert!(
            (elevation.abs() - 89.0).abs() < 1.0e-6,
            "borne atteinte : {elevation}°"
        );
    }
}

/// Angle (rad) entre deux vecteurs.
fn angle_rad(a: DVec3, b: DVec3) -> f64 {
    a.normalize().dot(b.normalize()).clamp(-1.0, 1.0).acos()
}

#[test]
fn ca70_follow_keeps_the_light_side_and_orbit_keeps_the_stars() {
    const FRAMES_QUARTER: usize = 60;
    const DT_S: f64 = 0.0167;
    let sky = Sky::solar_system();
    for follow in [true, false] {
        let first = sky.targets(0.0);
        let earth0 = target_of(&first, EARTH);
        let mut rig = tracking_rig(&sky, EARTH, earth0.radius_m * 6.0, follow);
        rig = rig.update(&neutral_input(), &first, &[], DT_S).0;
        let offset0 = camera_offset(&rig, &earth0);
        let sun_angle0 = angle_rad(
            UniversePos::delta_m(earth0.position, target_of(&first, SUN).position),
            offset0,
        );
        let mut worst = 0.0_f64;
        for i in 1..=FRAMES_QUARTER {
            let targets = sky.targets(0.25 * YEAR_S * i as f64 / FRAMES_QUARTER as f64);
            rig = rig.update(&neutral_input(), &targets, &[], DT_S).0;
            let earth = target_of(&targets, EARTH);
            let offset = camera_offset(&rig, &earth);
            let err = if follow {
                let to_sun =
                    UniversePos::delta_m(earth.position, target_of(&targets, SUN).position);
                (angle_rad(to_sun, offset) - sun_angle0).abs()
            } else {
                angle_rad(offset, offset0)
            };
            worst = worst.max(err);
            assert!(err < 1.0e-9, "suivi={follow} image {i} : {err} rad");
            assert!(centre_error_px(&rig.view(), &earth) < 0.5);
        }
        println!("t6 suivi={follow} : écart max = {worst:e} rad");
    }
}

#[test]
fn zoom_is_logarithmic() {
    const DT_S: f64 = 1.0 / 60.0;
    const STEP: f64 = 1.25;
    let sky = Sky::solar_system();
    let targets = sky.targets(0.0);
    let d0 = 1.0e9;
    for (notches, in_one_frame) in [(7_i32, false), (7, true), (-5, false)] {
        let mut rig = tracking_rig(&sky, EARTH, d0, false);
        rig = rig.update(&neutral_input(), &targets, &[], DT_S).0;
        let start = distance_m(&rig.view(), &target_of(&targets, EARTH));
        if in_one_frame {
            rig = rig
                .update(&scroll_input(notches as f32), &targets, &[], DT_S)
                .0;
        } else {
            for _ in 0..notches.abs() {
                rig = rig
                    .update(&scroll_input(notches.signum() as f32), &targets, &[], DT_S)
                    .0;
            }
        }
        for _ in 0..(2.0 / DT_S) as usize {
            rig = rig.update(&neutral_input(), &targets, &[], DT_S).0;
        }
        let d = distance_m(&rig.view(), &target_of(&targets, EARTH));
        let expected = start * STEP.powi(-notches);
        assert!(
            (d / expected - 1.0).abs() < 1.0e-6,
            "n = {notches} : {d} contre {expected}"
        );
    }
    assert!(matches!(
        tracking_rig(&sky, EARTH, d0, true)
            .update(&neutral_input(), &targets, &[], DT_S)
            .0
            .mode(),
        CameraMode::Follow { target: EARTH }
    ));
}
