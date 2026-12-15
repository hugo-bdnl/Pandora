//! U1b : navigation libre et non-traversée des corps (tests b1 à b6 du plan U1, § 4 ; EF-09b, CA-70).
#![allow(clippy::disallowed_methods)] // D3 concerne la physique ; ces tests construisent des poses et des mesures

mod support;

use glam::{DMat3, DVec3};
use pandora_coords::{CameraView, UniversePos};
use pandora_model::ObjectId;
use pandora_model::galactic::solar_system_origin;
use pandora_navigation::{
    CameraModeRequest, CameraRig, KeyState, MAX_DISTANCE_FROM_SUN_M, NavInput, NavTarget,
    min_altitude_m,
};
use support::*;

const DT_S: f64 = 1.0 / 60.0;
/// Tolérance relative de la non-traversée (plan b1).
const RHO_TOLERANCE: f64 = 1.0e-12;
/// Tolérance de l'orthonormalité (plan b4).
const ORTHONORMAL_TOLERANCE: f64 = 1.0e-12;
/// Variation maximale de `ln h` par image avec la molette (plan b6).
const MAX_DELTA_LN_H: f64 = 0.15;

fn rho_m(t: &NavTarget) -> f64 {
    t.radius_m + t.min_altitude_m
}

/// Distance minimale (m) du segment `a -> b` au centre de `t`.
fn segment_distance_m(a: UniversePos, b: UniversePos, t: &NavTarget) -> f64 {
    let p0 = UniversePos::delta_m(t.position, a);
    let v = UniversePos::delta_m(a, b);
    let s = if v.length_squared() > 0.0 {
        (-p0.dot(v) / v.length_squared()).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p0 + v * s).length()
}

fn free_rig_at(position: UniversePos, forward: DVec3) -> CameraRig {
    CameraRig::new(CameraView::looking_along(
        position,
        forward,
        ecliptic_north(),
        std::f64::consts::FRAC_PI_3,
    ))
    .with_mode(CameraModeRequest::Free)
}

fn keys(f: impl FnOnce(&mut KeyState)) -> KeyState {
    let mut k = KeyState::default();
    f(&mut k);
    k
}

/// Un pas ; vérifie en passant la non-traversée de toutes les cibles et met à jour le pire rapport distance / ρ.
fn step_checked(
    rig: &CameraRig,
    input: &NavInput,
    targets: &[NavTarget],
    dt_s: f64,
    worst_ratio: &mut f64,
) -> CameraRig {
    let (next, _) = rig.update(input, targets, &[], dt_s);
    let (a, b) = (rig.view().position, next.view().position);
    for t in targets {
        let end = UniversePos::delta_m(t.position, b).length() / rho_m(t);
        *worst_ratio = worst_ratio.min(end);
        assert!(
            end >= 1.0 - RHO_TOLERANCE,
            "dans la sphère de {:?} : rho x {end}",
            t.id
        );
        let segment = segment_distance_m(a, b, t);
        assert!(
            segment >= t.radius_m,
            "segment coupe {:?} : {segment}",
            t.id
        );
    }
    next
}

fn sky_with_jupiter() -> Sky {
    let mut sky = Sky::solar_system();
    sky.bodies.push(Body {
        id: ObjectId(5),
        horizons_id: "5",
        radius_m: 69_911_000.0, // IAU 2015 B3, rayon équatorial
        parent: Some(0),
        orbit_radius_m: 5.2 * AU_M,
        period_s: 11.86 * YEAR_S,
        phase_rad: 0.7,
        is_light_source: false,
    });
    sky
}

fn random_input(rng: &mut Lcg) -> NavInput {
    let mut flag = |p: f64| rng.next_f64() < p;
    let k = KeyState {
        forward: flag(0.5),
        back: flag(0.2),
        left: flag(0.2),
        right: flag(0.2),
        up: flag(0.2),
        down: flag(0.2),
        fast: flag(0.5),
        roll_left: flag(0.1),
        roll_right: flag(0.1),
    };
    let mut px = |scale: f64| rng.range(-scale, scale) as f32;
    NavInput {
        drag_px: [px(80.0), px(80.0)],
        pan_px: [px(40.0), px(40.0)],
        scroll: px(2.0),
        keys: k,
        ..neutral_input()
    }
}

#[test]
fn ca70_camera_never_enters_a_body_in_free_flight() {
    let sky = sky_with_jupiter();
    let targets = sky.targets(0.0);
    let mut worst = f64::INFINITY;
    for id in [EARTH, ObjectId(5), SUN] {
        let body = target_of(&targets, id);
        let dir = DVec3::new(0.3, -0.8, 0.5).normalize();
        let position = body.position.try_add(dir * rho_m(&body) * 30.0).unwrap();
        let mut rig = free_rig_at(position, -dir);
        let input = NavInput {
            keys: keys(|k| {
                k.forward = true;
                k.fast = true;
            }),
            ..neutral_input()
        };
        for _ in 0..1200 {
            rig = step_checked(&rig, &input, &targets, DT_S, &mut worst);
        }
        let end = UniversePos::delta_m(body.position, rig.view().position).length();
        assert!(
            end / rho_m(&body) < 1.0 + 1.0e-6,
            "arrêtée sur la sphère de {id:?}"
        );
    }
    println!("b1 avance a fond : distance min / rho = {worst:.15}");
    let mut worst_random = f64::INFINITY;
    for near in [EARTH, MOON] {
        let body = target_of(&targets, near);
        let position = body
            .position
            .try_add(DVec3::X * rho_m(&body) * 2.0)
            .unwrap();
        let mut rig = free_rig_at(position, -DVec3::X);
        let mut rng = Lcg(2);
        for frame in 0..10_000 {
            if frame % 100 == 0 {
                // Revise le regard vers le corps : les entrées aléatoires seules ne s'en approchent jamais.
                let to_body = -UniversePos::delta_m(body.position, rig.view().position);
                rig = free_rig_at(rig.view().position, to_body);
            }
            let input = random_input(&mut rng);
            let dt_s = rng.range(0.008, 0.033);
            rig = step_checked(&rig, &input, &targets, dt_s, &mut worst_random);
        }
    }
    println!("b1 entrees aleatoires : distance min / rho = {worst_random:.15}");
}

/// Une cible isolée sans altitude minimale, à l'origine.
fn lone_body() -> NavTarget {
    NavTarget {
        id: ObjectId(42),
        position: solar_system_origin(),
        radius_m: 1.0e6,
        min_altitude_m: 0.0,
        is_light_source: false,
        shape: None,
    }
}

/// Une Terre isolée à l'origine : rayon moyen 6 371 008,4 m (IAU 2015 B3) et altitude minimale D39 de 400 km. Sa sphère
/// d'exclusion est plus grande que sa surface : l'altitude de surface (celle que l'on affiche) et la distance à la
/// sphère diffèrent, ce que `lone_body` (altitude minimale nulle) ne départage pas.
fn earth_body() -> NavTarget {
    NavTarget {
        id: ObjectId(43),
        position: solar_system_origin(),
        radius_m: 6_371_008.4,
        min_altitude_m: 400_000.0,
        is_light_source: false,
        shape: None,
    }
}

/// Vitesse mesurée, en altitudes de **surface** par seconde, à `altitude_m` au-dessus de la surface de la Terre.
fn measured_speed_per_altitude(altitude_m: f64, fast: bool) -> f64 {
    let body = earth_body();
    let position = body
        .position
        .try_add(DVec3::X * (body.radius_m + altitude_m))
        .unwrap();
    let rig = free_rig_at(position, DVec3::Y);
    let input = NavInput {
        keys: keys(|k| {
            k.right = true;
            k.fast = fast;
        }),
        ..neutral_input()
    };
    let dt_s = 1.0e-3;
    let (next, _) = rig.update(&input, &[body], &[], dt_s);
    let moved_m = UniversePos::delta_m(position, next.view().position).length();
    moved_m / dt_s / altitude_m
}

#[test]
fn free_speed_scales_with_altitude() {
    // 1e6 m : mesurée depuis la sphère d'exclusion (400 km plus haut), l'altitude serait 40 % trop faible et la vitesse
    // mesurée 1,67 fois trop grande : le test échouerait.
    for altitude_m in [1.0e6, 1.0e9, 1.0e12] {
        let slow = measured_speed_per_altitude(altitude_m, false);
        let fast = measured_speed_per_altitude(altitude_m, true);
        println!("b2 h = {altitude_m:e} m : v/h = {slow:.6} /s, avec Maj {fast:.6} /s");
        assert!((slow - 1.0).abs() <= 0.01, "{altitude_m} : {slow}");
        assert!((fast - 10.0).abs() <= 0.1, "{altitude_m} : {fast}");
    }
}

#[test]
fn lateral_pan_moves_sideways_without_turning() {
    let body = lone_body();
    let position = body.position.try_add(DVec3::X * 5.0e7).unwrap();
    let rig = free_rig_at(position, DVec3::new(0.2, 1.0, -0.3));
    let input = NavInput {
        pan_px: [200.0, -100.0],
        ..neutral_input()
    };
    let (next, _) = rig.update(&input, &[body], &[], DT_S);
    let (before, after) = (rig.view(), next.view());
    assert_eq!(before.orientation, after.orientation);
    let moved = UniversePos::delta_m(before.position, after.position);
    assert!(moved.length() > 1.0, "le déplacement a eu lieu");
    // 1e-9 : l'ulp de la position (environ 10^-5 m à l'origine du système solaire) sur un déplacement de 10^7 m.
    assert!(
        moved.normalize().dot(before.forward()).abs() < 1.0e-9,
        "{}",
        moved.normalize().dot(before.forward())
    );
    // Le monde suit le pointeur : glisser à droite et vers le haut déplace la caméra à gauche et vers le bas.
    assert!(moved.dot(before.right()) < 0.0 && moved.dot(before.up()) < 0.0);
}

#[test]
fn look_and_roll_keep_an_orthonormal_basis() {
    let mut rig = free_rig_at(solar_system_origin(), DVec3::new(0.4, -0.2, 0.9));
    let mut rng = Lcg(4);
    let start = rig.view().orientation;
    let mut worst = 0.0_f64;
    for _ in 0..100_000 {
        let input = NavInput {
            drag_px: [
                rng.range(-300.0, 300.0) as f32,
                rng.range(-300.0, 300.0) as f32,
            ],
            keys: keys(|k| {
                k.roll_left = rng.next_f64() < 0.3;
                k.roll_right = rng.next_f64() < 0.3;
            }),
            ..neutral_input()
        };
        rig = rig.update(&input, &[], &[], DT_S).0;
        let q = rig.view().orientation;
        let m = DMat3::from_quat(q);
        let error = (m.transpose() * m - DMat3::IDENTITY)
            .to_cols_array()
            .iter()
            .fold((q.length() - 1.0).abs(), |a, e| a.max(e.abs()));
        worst = worst.max(error);
    }
    println!("b4 ecart d'orthonormalite max = {worst:e}");
    assert!(worst <= ORTHONORMAL_TOLERANCE, "{worst}");
    assert!(
        rig.view().orientation.angle_between(start) > 1.0e-3,
        "elle a tourné"
    );
}

#[test]
fn free_look_and_roll_follow_the_orbit_conventions() {
    let targets = Sky::solar_system().targets(0.0);
    let earth = target_of(&targets, EARTH);
    let dir = DVec3::new(0.7, 0.2, 0.5).normalize();
    let free = camera_near(&earth, dir, earth.radius_m * 4.0).with_mode(CameraModeRequest::Free);
    let orbit = camera_near(&earth, dir, earth.radius_m * 4.0).with_mode(CameraModeRequest::Orbit);
    let roll = NavInput {
        keys: keys(|k| k.roll_right = true),
        ..neutral_input()
    };
    let (orbit, _) = orbit.update(&neutral_input(), &targets, &[], DT_S);
    let (orbit, _) = orbit.update(&roll, &targets, &[], DT_S);
    let (rolled, _) = free.update(&roll, &targets, &[], DT_S);
    let (a, b) = (orbit.view(), rolled.view());
    assert!((a.up() - b.up()).length() < 1.0e-9, "même sens de roulis");
    assert!((a.forward() - b.forward()).length() < 1.0e-9);
    // Glisser vers la droite : on regarde à gauche (le monde suit le pointeur).
    let drag = NavInput {
        drag_px: [100.0, 0.0],
        ..neutral_input()
    };
    let (turned, _) = free.update(&drag, &targets, &[], DT_S);
    assert!(turned.view().forward().dot(free.view().right()) < 0.0);
}

#[test]
fn free_flight_stays_inside_1e5_au() {
    let targets = Sky::solar_system().targets(0.0);
    let start = solar_system_origin()
        .try_add(DVec3::X * 0.9 * MAX_DISTANCE_FROM_SUN_M)
        .unwrap();
    let mut rig = free_rig_at(start, DVec3::X);
    let forward_fast = NavInput {
        keys: keys(|k| {
            k.forward = true;
            k.fast = true;
        }),
        ..neutral_input()
    };
    let mut farthest = 0.0_f64;
    for frame in 0..600 {
        let input = if frame < 300 {
            forward_fast
        } else {
            scroll_input(-50.0)
        };
        rig = rig.update(&input, &targets, &[], DT_S).0;
        let d = origin_distance_m(&rig.view());
        assert!(d <= MAX_DISTANCE_FROM_SUN_M * (1.0 + 1.0e-12), "{d}");
        farthest = farthest.max(d);
    }
    println!(
        "b5 distance max / borne = {:.15}",
        farthest / MAX_DISTANCE_FROM_SUN_M
    );
    assert!(
        farthest >= 0.999 * MAX_DISTANCE_FROM_SUN_M,
        "la borne est atteinte"
    );
}

#[test]
fn wheel_in_free_mode_is_smooth() {
    let targets = Sky::solar_system().targets(0.0);
    let earth = target_of(&targets, EARTH);
    let dir = DVec3::new(0.0, 0.6, 0.8);
    let mut rig =
        camera_near(&earth, dir, earth.radius_m + 1.0e9).with_mode(CameraModeRequest::Free);
    let (mut previous, mut worst, mut lowest) = (None::<f64>, 0.0_f64, f64::INFINITY);
    let notch_every_3 =
        |n: usize, sign: f32| (0..n).map(move |i| if i % 3 == 0 { sign } else { 0.0 });
    let mut frames: Vec<f32> = notch_every_3(300, 1.0).collect();
    frames.extend(notch_every_3(300, -1.0));
    frames.extend([50.0, 0.0, 0.0, -50.0, 0.0, 0.0]);
    frames.extend([0.0; 120]);
    for notches in frames {
        let (next, out) = rig.update(&scroll_input(notches), &targets, &[], DT_S);
        rig = next;
        let h = out.altitude_m.expect("altitude");
        if let Some(p) = previous {
            worst = worst.max((h / p).ln().abs());
        }
        lowest = lowest.min(h);
        previous = Some(h);
    }
    println!("b6 |delta ln h| max = {worst:.4}, altitude min = {lowest:e} m");
    assert!(worst <= MAX_DELTA_LN_H, "{worst}");
    assert!(lowest < 1.0e9 * 0.1, "la molette a fait avancer la caméra");
    assert!(lowest >= min_altitude_m(Some("399"), earth.radius_m) * (1.0 - 1.0e-9));
}
