//! CA-71 (EF-09, EF-10b) : vol animé vers une cible, chemin zoom-pan de van Wijk et Nuij.
//! Tests f2 à f8 du plan U1 (§ 4, sous-lot U1c) ; f1 est dans `src/zoom_pan.rs`. Éphémérides synthétiques :
//! `tests/support` et `tests/flight_support` ; l'évitement des corps est dans `ca71_avoidance.rs`.
#![allow(clippy::disallowed_methods)] // D3 concerne la physique ; ces tests construisent des poses et des mesures

mod flight_support;
mod support;

use flight_support::*;
use glam::DVec3;
use pandora_coords::{CameraView, UniversePos};
use pandora_model::ObjectId;
use pandora_navigation::{
    CameraMode, CameraModeRequest, CameraRig, KeyState, NavInput, NavOutput, NavTarget,
};
use support::*;

// ---------------------------------------------------------------------------------------------------------------
// Références indépendantes du code (formules de l'article et du plan)

/// Distance d'arrivée : le **diamètre projeté** du disque vaut le tiers de la hauteur. Le limbe est vu sous l'angle
/// `α` tel que `sin α = R/d`, projeté à `tan α / tan(fov/2)` de la demi-hauteur ; `tan α = R / sqrt(d² - R²)` égal à
/// `tan(fov/2) / 3` donne `d = R sqrt(1 + 9 / tan²(fov/2))` (5,29 R à 60°). Plancher `2ρ`.
fn arrival_distance_m(t: &NavTarget) -> f64 {
    let tan_half = (FOV_Y_RAD / 2.0).tan();
    let projected = t.radius_m * (1.0 + 9.0 / (tan_half * tan_half)).sqrt();
    projected.max(2.0 * (t.radius_m + t.min_altitude_m))
}

/// Longueur `S` du chemin de l'article (éq. de `b_i`, `r_i = -asinh b_i`), recalculée dans le test.
fn reference_path_length(w0: f64, w1: f64, d1: f64) -> f64 {
    if d1 < 1.0e-9 * w0.max(w1) {
        return (w1 / w0).ln().abs() / ZOOM_PAN_RHO;
    }
    let rho2 = ZOOM_PAN_RHO * ZOOM_PAN_RHO;
    let b0 = (w1 * w1 - w0 * w0 + rho2 * rho2 * d1 * d1) / (2.0 * w0 * rho2 * d1);
    let b1 = (w1 * w1 - w0 * w0 - rho2 * rho2 * d1 * d1) / (2.0 * w1 * rho2 * d1);
    (b0.asinh() - b1.asinh()) / ZOOM_PAN_RHO
}

/// `S` d'un vol qui part d'une caméra libre regardant `source` (point visé = centre de `source`).
fn expected_path_length(view: &CameraView, source: &NavTarget, target: &NavTarget) -> f64 {
    let w0 = window_m(distance_m(view, source));
    let w1 = window_m(arrival_distance_m(target));
    let d1 = UniversePos::delta_m(source.position, target.position).length();
    reference_path_length(w0, w1, d1)
}

fn expected_duration_s(path_length: f64) -> f64 {
    (FLIGHT_BASE_S + FLIGHT_S_PER_UNIT * path_length).clamp(FLIGHT_MIN_S, FLIGHT_MAX_S)
}

// ---------------------------------------------------------------------------------------------------------------
// f2

/// Vol Terre -> `target` depuis `distance_m` du centre de la Terre dans la direction `dir` ; renvoie
/// `(durée mesurée, durée attendue, S attendu)`.
fn measured_vs_expected(
    scene: &[NavTarget],
    dir: DVec3,
    distance_m: f64,
    target: ObjectId,
    dt_s: f64,
) -> (f64, f64, f64) {
    let earth = target_of(scene, EARTH);
    let rig = start_rig(&earth, dir, distance_m);
    let s = expected_path_length(&rig.view(), &earth, &target_of(scene, target));
    let (samples, _) = fly(&rig.fly_to(target), scene, dt_s);
    (duration_s(&samples), expected_duration_s(s), s)
}

#[test]
fn ca71_flight_duration_is_logarithmic_and_bounded() {
    let scene = static_scene(&[]);
    let dt_s = 1.0 / 240.0;
    let far_earth_dir = -DVec3::X;
    let cases = [
        ("Terre -> Lune", START_DIR, EARTH_36000_KM_M, MOON),
        ("Terre -> Mars", START_DIR, EARTH_36000_KM_M, MARS),
        ("Terre -> Saturne", START_DIR, EARTH_36000_KM_M, SATURN),
        ("Terre -> Pluton", START_DIR, EARTH_36000_KM_M, PLUTO),
        // Caméra à 10^5 au - 0,5 au de l'origine (limite EF-09b), Terre en -X, caméra au-delà d'elle en -X.
        (
            "10^5 au -> Terre",
            far_earth_dir,
            (1.0e5 - 1.5) * AU_M,
            EARTH,
        ),
        ("Terre de loin -> Terre de près", START_DIR, 1.0e9, EARTH),
    ];
    let mut by_label = Vec::new();
    for (label, dir, distance, target) in cases {
        let (measured, expected, s) = measured_vs_expected(&scene, dir, distance, target, dt_s);
        eprintln!("f2 {label}: S = {s:.3}, durée = {measured:.3} s (attendue {expected:.3} s)");
        assert!(
            (FLIGHT_MIN_S - 1.0e-9..=FLIGHT_MAX_S + dt_s).contains(&measured),
            "{label}"
        );
        // L'arrivée est émise à la première image dont le temps cumulé atteint la durée : de 0 à `dt` après.
        assert!(
            (0.0..=dt_s + 1.0e-6).contains(&(measured - expected)),
            "{label}: {measured} vs {expected}"
        );
        by_label.push(measured);
    }
    // Terre -> Lune, Mars, Saturne, Pluton : même départ, cible de plus en plus lointaine, durée croissante.
    assert!(
        by_label[..4].windows(2).all(|p| p[1] >= p[0] - 1.0e-9),
        "{by_label:?}"
    );
    assert!(by_label[3] > by_label[0] + 0.5, "{by_label:?}");
}

/// Deux corps de rayon `radius_m` séparés de `separation_radii` rayons, caméra à 10 rayons du premier.
fn two_body_duration_s(radius_m: f64, separation_radii: f64) -> f64 {
    let source = fixed_body(ObjectId(21), DVec3::ZERO, radius_m, None);
    let far = fixed_body(
        ObjectId(22),
        separation_radii * radius_m * DVec3::X,
        radius_m,
        None,
    );
    let rig = start_rig(&source, START_DIR, 10.0 * radius_m);
    let s = expected_path_length(&rig.view(), &source, &far);
    let (samples, _) = fly(&rig.fly_to(far.id), &[source, far], 1.0 / 240.0);
    let measured = duration_s(&samples);
    assert!((0.0..=1.0 / 240.0 + 1.0e-6).contains(&(measured - expected_duration_s(s))));
    measured
}

#[test]
fn ca71_flight_duration_grows_with_the_distance_ratio_and_not_with_the_scale() {
    let ratios = [30.0, 300.0, 3.0e3, 3.0e4, 3.0e5];
    let small: Vec<f64> = ratios
        .iter()
        .map(|k| two_body_duration_s(1.0e6, *k))
        .collect();
    let large: Vec<f64> = ratios
        .iter()
        .map(|k| two_body_duration_s(1.0e9, *k))
        .collect();
    eprintln!("f2 durées par rapport de distance {ratios:?} : {small:?}");
    assert!(small.windows(2).all(|p| p[1] > p[0]), "{small:?}");
    // Le chemin ne dépend que des rapports : mille fois plus grand, même durée (à une image près).
    for (a, b) in small.iter().zip(&large) {
        assert!(
            (a - b).abs() <= 1.0 / 240.0 + 1.0e-6,
            "{small:?} / {large:?}"
        );
    }
}

#[test]
fn ca71_speed_profile_is_continuous() {
    let scene = static_scene(&[]);
    let (earth, saturn) = (target_of(&scene, EARTH), target_of(&scene, SATURN));
    let rig = start_rig(&earth, START_DIR, EARTH_36000_KM_M);
    let (samples, _) = fly(&rig.fly_to(SATURN), &scene, FINE_DT_S);
    let q = perceptual_speeds(&rig.view(), &samples, &earth, &saturn);
    assert_profile_is_continuous(&q, "f3 Terre -> Saturne");
}

// ---------------------------------------------------------------------------------------------------------------
// F5 : roulis

/// Saut de roulis (rad) entre deux images : angle entre le haut obtenu et celui que donnerait la rotation de moindre
/// arc qui porte l'ancien regard sur le nouveau (la part de rotation qui n'est pas du roulis pur).
fn roll_jump_rad(previous: &CameraView, current: &CameraView) -> f64 {
    let arc = glam::DQuat::from_rotation_arc(previous.forward(), current.forward());
    (arc * previous.up()).angle_between(current.up())
}

#[test]
fn ca71_flight_does_not_flip_the_roll_when_the_start_is_opposite_to_the_arrival() {
    let scene = static_scene(&[]);
    let earth = target_of(&scene, EARTH);
    let nearly_opposite = (DVec3::X + 0.035 * ecliptic_y()).normalize();
    for (label, dir) in [
        ("+X exact", DVec3::X),
        ("+X 2 deg", nearly_opposite),
        ("START_DIR", START_DIR),
    ] {
        let rig = start_rig(&earth, dir, EARTH_36000_KM_M).with_mode(CameraModeRequest::Orbit);
        let rig = rig.update(&neutral_input(), &scene, &[], FRAME_DT_S).0;
        let (samples, _) = fly(&rig.fly_to(SATURN), &scene, FRAME_DT_S);
        let mut previous = rig.view();
        let mut worst = 0.0_f64;
        for s in &samples {
            worst = worst.max(roll_jump_rad(&previous, &s.view));
            previous = s.view;
        }
        eprintln!(
            "F5 {label} : saut de roulis max = {worst:.4} rad (borne {:.4})",
            ROLL_RATE_RAD_PER_S * FRAME_DT_S
        );
        assert!(
            worst <= ROLL_RATE_RAD_PER_S * FRAME_DT_S,
            "{label} : saut de roulis {worst} rad"
        );
    }
}
// ---------------------------------------------------------------------------------------------------------------
// f4

/// Caméra à 1,5 s d'un vol Terre -> Saturne (cibles figées), 60 Hz.
fn mid_flight() -> (CameraRig, Vec<NavTarget>) {
    let scene = static_scene(&[]);
    let earth = target_of(&scene, EARTH);
    let mut rig = start_rig(&earth, START_DIR, EARTH_36000_KM_M).fly_to(SATURN);
    for _ in 0..90 {
        rig = rig.update(&neutral_input(), &scene, &[], FRAME_DT_S).0;
    }
    assert_eq!(rig.mode(), CameraMode::FlyTo { target: SATURN });
    (rig, scene)
}

/// Altitude de la caméra au-dessus du corps le plus proche (échelle des déplacements permis).
fn nearest_altitude_m(view: &CameraView, scene: &[NavTarget]) -> f64 {
    scene
        .iter()
        .map(|t| surface_altitude_m(view, t))
        .fold(f64::INFINITY, f64::min)
}

/// Altitude de vitesse du mode libre (m) : au-dessus de la **surface** du corps dont la sphère d'exclusion est la plus
/// proche (celle que l'on affiche), comme `free::speed_altitude_m`.
fn free_speed_altitude_m(view: &CameraView, scene: &[NavTarget]) -> f64 {
    let clearance = |t: &NavTarget| distance_m(view, t) - (t.radius_m + t.min_altitude_m);
    let nearest = scene
        .iter()
        .min_by(|a, b| clearance(a).total_cmp(&clearance(b)))
        .expect("scène non vide");
    surface_altitude_m(view, nearest)
}

/// Pas de zoom par cran de molette et constante de temps du filtre de zoom, tels que `free::wheel_travel` les prend
/// (`orbit::ZOOM_STEP` 1,25 et `orbit::ZOOM_TAU_S` 0,12 s).
const WHEEL_ZOOM_STEP: f64 = 1.25;
const WHEEL_ZOOM_TAU_S: f64 = 0.12;

/// Avance (m) de la molette à la première image : `h (1 - 1,25^-1)` (un cran) consommé par le filtre exponentiel.
fn expected_wheel_advance_m(h_m: f64, dt_s: f64) -> f64 {
    h_m * (1.0 - WHEEL_ZOOM_STEP.powi(-1)) * (1.0 - (-dt_s / WHEEL_ZOOM_TAU_S).exp())
}

/// Mode libre à la pose de vol, sans saut, et `arrived` jamais émis (une seconde de plus, sans entrée). Le
/// déplacement de l'image vaut `expected_m` (vecteur) à 1 % près de sa norme (à 1e-9 de l'altitude s'il est nul).
fn assert_interrupted(
    rig_after: CameraRig,
    output: NavOutput,
    last: &CameraView,
    scene: &[NavTarget],
    expected_m: DVec3,
    label: &str,
) {
    assert_eq!(rig_after.mode(), CameraMode::Free, "{label}");
    assert_eq!(output.arrived, None, "{label}");
    let actual = UniversePos::delta_m(last.position, rig_after.view().position);
    let tolerance = (0.01 * expected_m.length()).max(1.0e-9 * nearest_altitude_m(last, scene));
    assert!(
        (actual - expected_m).length() <= tolerance,
        "{label} : déplacement {actual} m, attendu {expected_m} m"
    );
    let mut rig = rig_after;
    for _ in 0..60 {
        let (next, out) = rig.update(&neutral_input(), scene, &[], FRAME_DT_S);
        assert_eq!(out.arrived, None, "{label}");
        rig = next;
    }
    assert_eq!(rig.mode(), CameraMode::Free, "{label}");
}

#[test]
fn ca71_mouse_input_interrupts_the_flight() {
    let (rig, scene) = mid_flight();
    let last = rig.view();
    let altitude_m = nearest_altitude_m(&last, &scene);
    let h_m = free_speed_altitude_m(&last, &scene);
    let forward = last.forward();
    let key = |f: fn(&mut KeyState)| {
        let mut keys = KeyState::default();
        f(&mut keys);
        NavInput {
            keys,
            ..neutral_input()
        }
    };
    // (libellé, entrée, déplacement attendu en m) : glisser, clic et Échap ne déplacent pas la caméra ; la touche
    // avance de `h dt` (vitesse 1 h/s) et la molette de la formule de `free::wheel_travel`, le long du regard.
    let inputs: [(&str, NavInput, DVec3); 5] = [
        (
            "glisser",
            NavInput {
                drag_px: [40.0, -15.0],
                ..neutral_input()
            },
            DVec3::ZERO,
        ),
        (
            "molette",
            scroll_input(1.0),
            forward * expected_wheel_advance_m(h_m, FRAME_DT_S),
        ),
        (
            "clic",
            NavInput {
                click_px: Some([960.0, 540.0]),
                ..neutral_input()
            },
            DVec3::ZERO,
        ),
        (
            "touche",
            key(|k| k.forward = true),
            forward * (h_m * FRAME_DT_S),
        ),
        (
            "Échap",
            NavInput {
                cancel: true,
                ..neutral_input()
            },
            DVec3::ZERO,
        ),
    ];
    for (label, input, expected_m) in inputs {
        let (after, output) = rig.update(&input, &scene, &[], FRAME_DT_S);
        eprintln!(
            "f4 {label} : déplacement = {:.4e} m, attendu {:.4e} m (h = {h_m:.3e} m, altitude {altitude_m:.3e} m)",
            moved_m(&last, &after.view()),
            expected_m.length()
        );
        assert_interrupted(after, output, &last, &scene, expected_m, label);
    }
    for (label, request) in [
        ("with_mode(Free)", CameraModeRequest::Free),
        ("with_mode(Orbit)", CameraModeRequest::Orbit),
        ("with_mode(Follow)", CameraModeRequest::Follow),
    ] {
        let asked = rig.with_mode(request);
        assert_eq!(asked.mode(), CameraMode::Free, "{label}");
        assert_eq!(asked.view(), last, "{label} : pose inchangée");
        let (after, output) = asked.update(&neutral_input(), &scene, &[], FRAME_DT_S);
        assert_eq!(after.view(), last, "{label} : pas de pivot");
        assert_interrupted(after, output, &last, &scene, DVec3::ZERO, label);
    }
}

#[test]
fn ca71_second_fly_to_restarts_from_the_current_pose() {
    let (rig, scene) = mid_flight();
    let last = rig.view();
    let asked = rig.fly_to(MOON);
    assert_eq!(asked.mode(), CameraMode::FlyTo { target: MOON });
    let (first, _) = asked.update(&neutral_input(), &scene, &[], FRAME_DT_S);
    let altitude_m = nearest_altitude_m(&last, &scene);
    // Nouveau chemin, repart au repos : pas de saut à la première image.
    assert!(moved_m(&last, &first.view()) <= 1.0e-3 * altitude_m);
    let (samples, rig) = fly(&first, &scene, FRAME_DT_S);
    assert_eq!(samples.last().expect("images").output.arrived, Some(MOON));
    assert_eq!(rig.mode(), CameraMode::Follow { target: MOON });
}

// ---------------------------------------------------------------------------------------------------------------
// f6 et f8

/// Instant simulé des cibles à 1 an par seconde murale.
fn moving_targets(sky: &Sky, wall_s: f64) -> Vec<NavTarget> {
    sky.targets(wall_s * YEAR_S)
}

/// Orbite autour de la Terre à `EARTH_36000_KM_M`, puis demande de vol vers `target` ; cibles à 1 an/s.
fn moving_flight(sky: &Sky, target: ObjectId) -> (CameraRig, f64) {
    let earth = target_of(&sky.targets(0.0), EARTH);
    let rig = start_rig(&earth, START_DIR, EARTH_36000_KM_M).with_mode(CameraModeRequest::Orbit);
    let (rig, _) = rig.update(&neutral_input(), &sky.targets(0.0), &[], FRAME_DT_S);
    (rig.fly_to(target), 0.0)
}

#[test]
fn ca71_flight_reaches_a_moving_target_at_one_year_per_s() {
    let sky = Sky::solar_system();
    let (mut rig, mut wall_s) = moving_flight(&sky, SATURN);
    let mut arrival = None;
    for _ in 0..((MAX_FLIGHT_S / FRAME_DT_S) as usize) {
        wall_s += FRAME_DT_S;
        let targets = moving_targets(&sky, wall_s);
        let (next, output) = rig.update(&neutral_input(), &targets, &[], FRAME_DT_S);
        rig = next;
        if output.arrived.is_some() {
            arrival = Some((output, targets));
            break;
        }
    }
    let (output, targets) = arrival.expect("arrivée en moins de 7 s");
    assert_eq!(output.arrived, Some(SATURN));
    let saturn = target_of(&targets, SATURN);
    let view = rig.view();
    let centre_px = centre_error_px(&view, &saturn);
    let distance = distance_m(&view, &saturn);
    // Diamètre projeté en pixels, mesuré sur le limbe (projection f32 du rendu) : un tiers de la hauteur d'écran.
    let apparent = projected_diameter_fraction(&view, &saturn);
    eprintln!(
        "f6 centrage = {centre_px:.4} px, diamètre projeté = {:.1} px sur {} (fraction {apparent:.4}, cible 0,3333), t = {wall_s:.3} s",
        apparent * f64::from(VIEWPORT_PX[1]),
        VIEWPORT_PX[1]
    );
    assert!(centre_px <= 1.0, "centrage {centre_px} px");
    assert!(
        (apparent / (1.0 / 3.0) - 1.0).abs() <= 0.05,
        "diamètre projeté {apparent}"
    );
    assert_eq!(rig.mode(), CameraMode::Follow { target: SATURN });
    // 600 images de suivi : distance constante à 1 % près, `arrived` n'est plus émis.
    let mut worst = 0.0_f64;
    for _ in 0..600 {
        wall_s += FRAME_DT_S;
        let targets = moving_targets(&sky, wall_s);
        let (next, out) = rig.update(&neutral_input(), &targets, &[], FRAME_DT_S);
        rig = next;
        assert_eq!(out.arrived, None);
        let d = distance_m(&rig.view(), &target_of(&targets, SATURN));
        worst = worst.max((d / distance - 1.0).abs());
    }
    eprintln!("f6 suivi 600 images : écart de distance max = {worst:.3e}");
    assert!(worst <= 0.01, "écart de distance {worst}");
}

#[test]
fn ca71_flight_ends_in_follow_mode_without_jump() {
    // Cibles figées : l'arrivée est exactement `T + back1 x d_arrivée`, `back1` allant de `T` vers le point visé.
    let scene = static_scene(&[]);
    let (earth, saturn) = (target_of(&scene, EARTH), target_of(&scene, SATURN));
    let rig = start_rig(&earth, START_DIR, EARTH_36000_KM_M).fly_to(SATURN);
    let (samples, mut rig) = fly(&rig, &scene, FRAME_DT_S);
    let arrival = samples.last().expect("images");
    let d = arrival_distance_m(&saturn);
    let to_earth = UniversePos::delta_m(saturn.position, earth.position).normalize();
    let endpoint_error = (offset_to(&arrival.view, &saturn) - to_earth * d).length();
    assert_eq!(rig.mode(), CameraMode::Follow { target: SATURN });
    let mut worst = endpoint_error;
    for _ in 0..30 {
        let (next, out) = rig.update(&neutral_input(), &scene, &[], FRAME_DT_S);
        rig = next;
        assert_eq!(out.arrived, None);
        worst = worst.max(moved_m(&arrival.view, &rig.view()));
    }
    eprintln!(
        "f8 cibles figées : écart max = {worst:.3e} m, d = {d:.3e} m, rapport = {:.2e}",
        worst / d
    );
    assert!(worst <= 1.0e-9 * d, "écart {worst} m pour d = {d} m");

    // Cibles à 1 an/s : le décalage par rapport à la cible, lui, ne saute pas à la première image de suivi.
    let sky = Sky::solar_system();
    let (mut rig, mut wall_s) = moving_flight(&sky, SATURN);
    loop {
        wall_s += FRAME_DT_S;
        let targets = moving_targets(&sky, wall_s);
        let (next, out) = rig.update(&neutral_input(), &targets, &[], FRAME_DT_S);
        rig = next;
        if out.arrived.is_some() {
            let at_arrival = offset_to(&rig.view(), &target_of(&targets, SATURN));
            wall_s += FRAME_DT_S;
            let targets = moving_targets(&sky, wall_s);
            let (after, _) = rig.update(&neutral_input(), &targets, &[], FRAME_DT_S);
            let next_offset = offset_to(&after.view(), &target_of(&targets, SATURN));
            let jump = (next_offset - at_arrival).length();
            eprintln!(
                "f8 1 an/s : saut du décalage = {jump:.3e} m, d = {d:.3e} m, rapport = {:.2e}",
                jump / d
            );
            assert!(jump <= 1.0e-9 * d, "saut {jump} m");
            return;
        }
        assert!(wall_s < MAX_FLIGHT_S, "pas d'arrivée");
    }
}

// ---------------------------------------------------------------------------------------------------------------
// f7

#[test]
fn ca71_flight_to_an_unknown_or_vanished_target_is_dropped() {
    let scene = static_scene(&[]);
    let earth = target_of(&scene, EARTH);
    let unusable = NavTarget {
        radius_m: f64::NAN,
        ..fixed_body(ObjectId(50), DVec3::ZERO, 1.0, None)
    };
    let mut with_unusable = scene.clone();
    with_unusable.push(unusable);
    // Cible inconnue ou de rayon inutilisable : demande abandonnée, mode inchangé (libre, puis orbite).
    for (rig, mode) in [
        (
            start_rig(&earth, START_DIR, EARTH_36000_KM_M),
            CameraMode::Free,
        ),
        (
            start_rig(&earth, START_DIR, EARTH_36000_KM_M).with_mode(CameraModeRequest::Orbit),
            CameraMode::Orbit { target: EARTH },
        ),
    ] {
        let (rig, _) = rig.update(&neutral_input(), &scene, &[], FRAME_DT_S);
        let before = rig.view();
        for unknown in [ObjectId(99), ObjectId(50)] {
            let asked = rig.fly_to(unknown);
            assert_eq!(asked.mode(), CameraMode::FlyTo { target: unknown });
            let (after, output) = asked.update(&neutral_input(), &with_unusable, &[], FRAME_DT_S);
            assert_eq!(after.mode(), mode);
            assert_eq!(output.arrived, None);
            assert_eq!(after.view(), before);
        }
    }
    // Cible disparue en cours de vol : libre à la pose de l'image précédente, sans saut.
    let (rig, scene) = mid_flight();
    let last = rig.view();
    let without_saturn: Vec<NavTarget> = scene.iter().copied().filter(|t| t.id != SATURN).collect();
    let (after, output) = rig.update(&neutral_input(), &without_saturn, &[], FRAME_DT_S);
    assert_eq!(after.mode(), CameraMode::Free);
    assert_eq!(output.arrived, None);
    assert_eq!(after.view(), last);
    // Corps de départ disparu : le vol continue vers la cible, sans panique ni saut.
    let without_earth: Vec<NavTarget> = scene.iter().copied().filter(|t| t.id != EARTH).collect();
    let (after, output) = rig.update(&neutral_input(), &without_earth, &[], FRAME_DT_S);
    assert_eq!(after.mode(), CameraMode::FlyTo { target: SATURN });
    assert_eq!(output.arrived, None);
    assert!(moved_m(&last, &after.view()) < 0.1 * distance_m(&last, &target_of(&scene, SATURN)));
}

// ---------------------------------------------------------------------------------------------------------------
// N1 : départ depuis l'orbite ou le suivi, cibles mobiles

/// Tolérance relative sur la distance à la première image du vol. Le vol bouge réellement à cette image
/// (`smootherstep` : environ 3,5e2 m sur 4,2e7 m, soit 8e-6, identique pour 1 h/s et 1 an/s) ; le défaut N1 donnait
/// 2e-2 à 4e2. 1e-4 sépare les deux.
const FIRST_FRAME_DISTANCE_TOLERANCE: f64 = 1.0e-4;

/// Orbite à 36 000 km de la Terre à l'instant 0 (une image d'orbite posée), cibles de `sky` à 0.
fn orbiting_earth(sky: &Sky) -> CameraRig {
    let t0 = sky.targets(0.0);
    let earth = target_of(&t0, EARTH);
    let rig = start_rig(&earth, START_DIR, EARTH_36000_KM_M).with_mode(CameraModeRequest::Orbit);
    rig.update(&neutral_input(), &t0, &[], FRAME_DT_S).0
}

/// Vitesses perceptives `|dx| / (dt w)` des `frames` premières images du vol, `x` : décalage à la Terre de l'image,
/// `w` : largeur de la vue à cette distance ; cibles à `rate_s_per_s` secondes simulées par seconde murale.
fn first_frame_speeds(sky: &Sky, rate_s_per_s: f64, frames: usize) -> Vec<f64> {
    let mut rig = orbiting_earth(sky).fly_to(SATURN);
    let mut previous = offset_to(&rig.view(), &target_of(&sky.targets(0.0), EARTH));
    (1..=frames)
        .map(|k| {
            let targets = sky.targets(k as f64 * rate_s_per_s * FRAME_DT_S);
            rig = rig.update(&neutral_input(), &targets, &[], FRAME_DT_S).0;
            let offset = offset_to(&rig.view(), &target_of(&targets, EARTH));
            let q = (offset - previous).length() / (FRAME_DT_S * window_m(offset.length()));
            previous = offset;
            q
        })
        .collect()
}

#[test]
fn ca71_flight_from_tracking_starts_without_a_jump() {
    let sky = Sky::solar_system();
    let t0 = sky.targets(0.0);
    let orbit = orbiting_earth(&sky);
    let orbit_distance_m = distance_m(&orbit.view(), &target_of(&t0, EARTH));
    let mut failures: Vec<String> = Vec::new();
    for (label, rate) in [("1 h/s", 3600.0), ("1 j/s", DAY_S), ("1 an/s", YEAR_S)] {
        let t1 = sky.targets(rate * FRAME_DT_S);
        let earth = target_of(&t1, EARTH);
        // Référence : ce que fait l'orbite à la même image (distance et variation du regard).
        let (orbiting, _) = orbit.update(&neutral_input(), &t1, &[], FRAME_DT_S);
        let orbit_turn = orbiting
            .view()
            .forward()
            .angle_between(orbit.view().forward());
        let (flying, _) = orbit
            .fly_to(SATURN)
            .update(&neutral_input(), &t1, &[], FRAME_DT_S);
        let distance = distance_m(&flying.view(), &earth);
        let turn = flying
            .view()
            .forward()
            .angle_between(orbit.view().forward());
        eprintln!(
            "N1 {label} : distance {distance:.4e} m (orbite {orbit_distance_m:.4e} m), regard {turn:.3e} rad (orbite {orbit_turn:.3e} rad)"
        );
        if (distance / orbit_distance_m - 1.0).abs() > FIRST_FRAME_DISTANCE_TOLERANCE {
            failures.push(format!(
                "{label} : distance {distance} m au lieu de {orbit_distance_m} m"
            ));
        }
        if turn > orbit_turn + 1.0e-6 {
            failures.push(format!(
                "{label} : le regard saute de {turn} rad (orbite : {orbit_turn} rad)"
            ));
        }
        // f3 : la vitesse perceptive part du repos et croît sans saut sur les premières images.
        let q = first_frame_speeds(&sky, rate, 10);
        let (jump, max, first, _) = q_statistics(&q);
        eprintln!("N1 {label} : q premier = {first:.3e}, q max = {max:.3e}, saut max = {jump:.3e}");
        if first > 0.05 * max {
            failures.push(format!("{label} : q premier {first} / {max}"));
        }
        if jump > 0.25 * max {
            failures.push(format!("{label} : saut de q {jump} / {max}"));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

// ---------------------------------------------------------------------------------------------------------------
// D-U1f-1 : continuité dans le repère de chaque corps proche, éphémérides mobiles (1 an/s)

/// Pas fin de référence : `FINE_RATIO` fois plus petit que le pas mesuré.
const FINE_RATIO: usize = 4;
/// Écart relatif toléré entre un vol et le même vol à pas `FINE_RATIO` fois plus petit, aux instants communs. Le
/// chemin ne dépend que de l'instant : l'écart attendu est celui de l'arrondi (3e-11 mesuré). Le défaut D-U1f-1 donne
/// 3e-2 (saut de 297 km à 8 100 km de la Terre, repère Terre).
const MAX_DEVIATION_FROM_FINER: f64 = 1.0e-9;
/// Saut de q toléré (f3, plan U1 § 4) : 2 % de q max.
const Q_JUMP_FRACTION: f64 = 0.02;

/// Critère de continuité avec éphémérides mobiles. Le plan fixe f3 pour des corps immobiles ; ici :
/// - position relative `r = x - B` à chaque image, `x` caméra et `B` corps (Terre, puis cible) **à la position de
///   l'image** (repère du corps, pas repère inertiel) ; « pas d'à-coup » = `r(t)` d'un vol au pas `dt` égale `r(t)` du
///   même vol au pas `dt / FINE_RATIO` (un à-coup local de `r`, 3 % de la distance, n'est pas visible dans le rapport
///   de deux pas successifs qui varie de 3 à 5 % par ms au milieu du vol, ni par rapport à un vol à cibles figées
///   dont la géométrie diffère) ;
/// - q de f3 dans le repère de la cible : `q_k = |r_k - r_(k-1)| / (dt w_k)`, `r` caméra - cible (`r_(-1)` : départ,
///   cibles de l'instant 0), `w_k = 2 d_k tan(fov/2)`, `d_k` distance au point visé reconstruit sur la droite
///   `S_k T_k` (`S` : Terre), toutes positions de l'image `k`. Seul le saut de q est contraint (pas ses bords : la
///   Terre bouge dans le repère de la cible), au pas de 1 ms comme f3.
fn moving_flight_failures(altitude_m: f64, target: ObjectId, dt_s: f64) -> Vec<String> {
    let sky = Sky::solar_system();
    let coarse = fly_in_sky(&sky, altitude_m, target, YEAR_S, dt_s);
    let fine = fly_in_sky(&sky, altitude_m, target, YEAR_S, dt_s / FINE_RATIO as f64);
    let label = format!(
        "Terre -> {target:?} depuis {:.0} km, pas {dt_s:.4} s",
        altitude_m / 1.0e3
    );
    let mut failures = Vec::new();
    for (name, body) in [("Terre", EARTH), ("cible", target)] {
        let deviation = max_deviation_from_finer(&coarse, &fine, FINE_RATIO, body);
        eprintln!("D-U1f-1 {label}, repère {name} : écart au pas fin = {deviation:.3e}");
        if deviation > MAX_DEVIATION_FROM_FINER {
            failures.push(format!(
                "{label}, repère {name} : écart au pas fin {deviation} > {MAX_DEVIATION_FROM_FINER}"
            ));
        }
    }
    if dt_s == FINE_DT_S {
        let (jump, max, _, _) = q_statistics(&coarse.target_frame_speeds(target, dt_s));
        eprintln!("D-U1f-1 {label} : saut de q / q max = {:.4e}", jump / max);
        if jump > Q_JUMP_FRACTION * max {
            failures.push(format!("{label} : saut de q {jump} > 2 % de {max}"));
        }
    }
    failures
}

#[test]
fn ca71_flight_is_continuous_with_moving_ephemerides() {
    let mut failures = Vec::new();
    for altitude_m in [400.0e3, 36.0e6] {
        for target in [SATURN, MOON] {
            for dt_s in [FINE_DT_S, FRAME_DT_S] {
                failures.extend(moving_flight_failures(altitude_m, target, dt_s));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

// ---------------------------------------------------------------------------------------------------------------
// B1 : les premières images d'un vol demandé avec un pas non nul ne sautent pas (éphémérides mobiles)

/// Images mesurées à partir de l'image de la demande : pas relatif à la Terre et continuité de la distance à la
/// Terre. Plus loin, le vol figé n'est plus une référence (la Lune a bougé : pas de 6 à 19 % d'écart dès la 3e image).
const CHECKED_FRAMES: usize = 2;
/// Marge sur le pas du même vol en cibles figées : 1 % plus 1 m d'arrondi.
const STEP_MARGIN_FRACTION: f64 = 0.01;
const STEP_MARGIN_M: f64 = 1.0;
/// Dès la deuxième image, la Lune tourne autour de la Terre de 0,22 rad par image à 60 Hz et 1 an/s : le point visé
/// `S + u (T - S)` suit, et le pas relatif à la Terre s'écarte de celui du vol figé de 5 à 12 % (mesuré, proportionnel
/// au pas de temps : sous 1 % à 1 ms). Le saut recherché vaut 10^5 à 10^7 fois le pas : cette marge ne le masque pas.
const MOON_MOTION_MARGIN_FRACTION: f64 = 0.15;

/// Débits testés (s simulées par s murale) : 1 jour/s (la Terre avance d'environ 6 rho par image à 60 Hz : la
/// translation `carried` de la première image est exercée sans que le corps ait quitté son test de segment) et 1 an/s.
const B1_RATES_S_PER_S: [f64; 2] = [DAY_S, YEAR_S];

/// 11 directions de départ (caméra - Terre), dans la base (vitesse de la Terre, radiale, nord) : 6 dans l'hémisphère
/// avant (`r . v > 0`), 4 dans l'arrière, la direction `START_DIR` des autres tests.
fn start_directions(sky: &Sky) -> Vec<(String, DVec3)> {
    let (a, b) = (sky.targets(0.0), sky.targets(1.0));
    let (earth_a, earth_b) = (target_of(&a, EARTH), target_of(&b, EARTH));
    let velocity = UniversePos::delta_m(earth_a.position, earth_b.position).normalize();
    let radial = UniversePos::delta_m(target_of(&a, SUN).position, earth_a.position).normalize();
    let north = velocity.cross(radial).normalize();
    let basis = |v: f64, r: f64, n: f64| velocity * v + radial * r + north * n;
    [
        ("avant", basis(1.0, 0.0, 0.0)),
        ("avant+radiale", basis(1.0, 1.0, 0.0)),
        ("avant+nord", basis(1.0, 0.0, 1.0)),
        ("avant-radiale", basis(1.0, -1.0, 0.5)),
        ("avant diagonale", basis(0.3, -0.5, 0.8)),
        ("avant rasant", basis(0.1, 1.0, 0.0)),
        ("arrière", basis(-1.0, 0.0, 0.0)),
        ("arrière+nord", basis(-1.0, 0.0, 1.0)),
        ("radiale", basis(0.0, 1.0, 0.0)),
        ("sud", basis(0.0, 0.0, -1.0)),
        ("START_DIR", START_DIR),
    ]
    .into_iter()
    .map(|(name, d)| (name.to_owned(), d.normalize()))
    .collect()
}

/// Pas et variations de distance (m) des premières images d'un vol, mobile puis figé, pour une direction de départ.
struct FirstFrames {
    name: String,
    moving: Vec<(f64, f64)>,
    frozen: Vec<(f64, f64)>,
}

/// Premières images de ce vol dans chacune des 11 directions.
fn first_frame_steps(
    sky: &Sky,
    altitude_m: f64,
    target: ObjectId,
    rate_s_per_s: f64,
    dt_s: f64,
) -> Vec<FirstFrames> {
    start_directions(sky)
        .into_iter()
        .map(|(name, dir)| {
            let run = |frozen| {
                let relative = first_frames_relative_to_earth(
                    sky,
                    dir,
                    altitude_m,
                    target,
                    (rate_s_per_s, frozen),
                    dt_s,
                    CHECKED_FRAMES,
                );
                steps_and_distance_changes_m(&relative)
            };
            FirstFrames {
                name,
                moving: run(false),
                frozen: run(true),
            }
        })
        .collect()
}

#[test]
fn ca71_first_frames_of_a_flight_do_not_jump_with_moving_ephemerides() {
    let sky = Sky::solar_system();
    let mut failures = Vec::new();
    for altitude_m in [400.0e3, 36.0e6] {
        for (target, rate_s_per_s) in B1_RATES_S_PER_S
            .into_iter()
            .flat_map(|rate| [SATURN, MOON].map(|target| (target, rate)))
        {
            for dt_s in [FINE_DT_S, FRAME_DT_S] {
                let label = format!(
                    "Terre -> {target:?} depuis {:.0} km, {rate_s_per_s:.0} s/s, pas {dt_s:.4} s",
                    altitude_m / 1.0e3
                );
                for FirstFrames {
                    name,
                    moving,
                    frozen,
                } in first_frame_steps(&sky, altitude_m, target, rate_s_per_s, dt_s)
                {
                    let margin = |k: usize| match (target, k) {
                        (MOON, 1..) => MOON_MOTION_MARGIN_FRACTION,
                        _ => STEP_MARGIN_FRACTION,
                    };
                    let bound = |k: usize| frozen[k].0 * (1.0 + margin(k)) + STEP_MARGIN_M;
                    let worst_step = (0..CHECKED_FRAMES)
                        .map(|k| moving[k].0 / bound(k))
                        .fold(0.0, f64::max);
                    let worst_distance = (0..CHECKED_FRAMES)
                        .map(|k| moving[k].1 / bound(k))
                        .fold(0.0, f64::max);
                    eprintln!(
                        "B1 {label}, {name} : pas 1 = {:.3e} m (figé {:.3e}), pas 2 = {:.3e} m (figé {:.3e})",
                        moving[0].0, frozen[0].0, moving[1].0, frozen[1].0
                    );
                    if worst_step > 1.0 || worst_distance > 1.0 {
                        failures.push(format!(
                            "{label}, {name} : pas {:.3e} / {:.3e} m (figé {:.3e} / {:.3e}), |r| varie de {:.3e} m",
                            moving[0].0,
                            moving[1].0,
                            frozen[0].0,
                            frozen[1].0,
                            moving.iter().map(|m| m.1).fold(0.0, f64::max)
                        ));
                    }
                }
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
