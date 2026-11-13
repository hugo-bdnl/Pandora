//! CA-71 (EF-09, EF-10b) : vol animé vers une cible, chemin zoom-pan de van Wijk et Nuij.
//! Tests f2 à f8 du plan U1 (§ 4, sous-lot U1c) ; f1 est dans `src/zoom_pan.rs`. Éphémérides synthétiques :
//! `tests/support` ; les aides propres au vol sont dans ce fichier.
#![allow(clippy::disallowed_methods)] // D3 concerne la physique ; ces tests construisent des poses et des mesures

mod support;

use std::f64::consts::{FRAC_PI_3, SQRT_2};

use glam::DVec3;
use pandora_coords::{CameraView, UniversePos};
use pandora_model::ObjectId;
use pandora_model::galactic::solar_system_origin;
use pandora_navigation::{
    CameraMode, CameraModeRequest, CameraRig, KeyState, NavInput, NavOutput, NavTarget,
    min_altitude_m,
};
use support::*;

/// Champ vertical de `support::camera_near`.
const FOV_Y_RAD: f64 = FRAC_PI_3;
/// `ρ` de l'article de van Wijk et Nuij.
const ZOOM_PAN_RHO: f64 = SQRT_2;
/// Durée d'un vol : `clamp(2 + 0,2 S, 2, 6)` s (plan § 3.2).
const FLIGHT_BASE_S: f64 = 2.0;
const FLIGHT_S_PER_UNIT: f64 = 0.2;
const FLIGHT_MIN_S: f64 = 2.0;
const FLIGHT_MAX_S: f64 = 6.0;
/// Pas de temps des mesures fines (f3, f5) : 1 ms.
const FINE_DT_S: f64 = 0.001;
/// Pas de temps d'une image à 60 Hz.
const FRAME_DT_S: f64 = 1.0 / 60.0;
/// Garde-fou : un vol dure au plus 6 s ; au-delà de 7 s le test échoue.
const MAX_FLIGHT_S: f64 = 7.0;
/// Rayons recopiés de IAU WGCCRE 2015 (Archinal et al. 2018) : tests synthétiques, ordre de grandeur suffisant.
const VENUS: ObjectId = ObjectId(2);
const MARS: ObjectId = ObjectId(5);
const PLUTO: ObjectId = ObjectId(9);
const VENUS_RADIUS_M: f64 = 6_051_800.0;
const MARS_RADIUS_M: f64 = 3_389_500.0;
const PLUTO_RADIUS_M: f64 = 1_188_300.0;
/// Distance de départ des cas : Terre à 36 000 km d'altitude, du centre.
const EARTH_RADIUS_M: f64 = 6_371_008.4;
const EARTH_36000_KM_M: f64 = EARTH_RADIUS_M + 36.0e6;
/// Direction de départ des caméras des tests (pas alignée sur la droite du vol).
const START_DIR: DVec3 = DVec3::new(0.8, -0.5, 0.35);

// ---------------------------------------------------------------------------------------------------------------
// Scènes

fn at(centre_m: DVec3) -> UniversePos {
    solar_system_origin()
        .try_add(centre_m)
        .expect("position finie")
}

fn fixed_body(
    id: ObjectId,
    centre_m: DVec3,
    radius_m: f64,
    horizons_id: Option<&str>,
) -> NavTarget {
    NavTarget {
        id,
        position: at(centre_m),
        radius_m,
        min_altitude_m: min_altitude_m(horizons_id, radius_m),
        is_light_source: id == SUN,
    }
}

/// Axe de l'écliptique perpendiculaire à X.
fn ecliptic_y() -> DVec3 {
    ecliptic_north().cross(DVec3::X).normalize()
}

/// Scène figée : Terre et Saturne de part et d'autre du Soleil (Terre en -X), Lune, Mars, Pluton, plus `extra`.
fn static_scene(extra: &[NavTarget]) -> Vec<NavTarget> {
    let earth = -AU_M * DVec3::X;
    let mut scene = vec![
        fixed_body(SUN, DVec3::ZERO, 695_700_000.0, Some("10")),
        fixed_body(EARTH, earth, EARTH_RADIUS_M, Some("399")),
        fixed_body(
            MOON,
            earth + 384_400_000.0 * ecliptic_y(),
            1_737_400.0,
            Some("301"),
        ),
        fixed_body(SATURN, 9.5826 * AU_M * DVec3::X, 58_232_000.0, Some("6")),
        fixed_body(
            MARS,
            1.524 * AU_M * ecliptic_y(),
            MARS_RADIUS_M,
            Some("499"),
        ),
        fixed_body(
            PLUTO,
            -39.48 * AU_M * ecliptic_y(),
            PLUTO_RADIUS_M,
            Some("999"),
        ),
    ];
    scene.extend_from_slice(extra);
    scene
}

/// Caméra libre à `distance_m` du centre de `source`, regardant `source`.
fn start_rig(source: &NavTarget, dir: DVec3, distance_m: f64) -> CameraRig {
    camera_near(source, dir, distance_m)
}

// ---------------------------------------------------------------------------------------------------------------
// Références indépendantes du code (formules de l'article et du plan)

/// Largeur de la vue (m) à la distance `distance_m` : `2 d tan(fov/2)`.
fn window_m(distance_m: f64) -> f64 {
    2.0 * distance_m * (FOV_Y_RAD / 2.0).tan()
}

/// Distance d'arrivée (plan § 2.3) : le disque occupe le tiers de la hauteur, plancher `2ρ`.
fn arrival_distance_m(t: &NavTarget) -> f64 {
    (t.radius_m / (FOV_Y_RAD / 6.0).tan()).max(2.0 * (t.radius_m + t.min_altitude_m))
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
// Pilote de vol

#[derive(Debug, Clone)]
struct Sample {
    view: CameraView,
    output: NavOutput,
    /// Temps mural écoulé à la fin de l'image (s).
    t_s: f64,
}

/// Images de `start` (avec sa demande de vol déjà posée) jusqu'à l'arrivée, `dt_s` constant, cibles figées.
fn fly(start: &CameraRig, targets: &[NavTarget], dt_s: f64) -> (Vec<Sample>, CameraRig) {
    let mut rig = start.clone();
    let mut samples = Vec::new();
    let frames = (MAX_FLIGHT_S / dt_s).ceil() as usize;
    for n in 1..=frames {
        let (next, output) = rig.update(&neutral_input(), targets, &[], dt_s);
        rig = next;
        samples.push(Sample {
            view: rig.view(),
            output,
            t_s: n as f64 * dt_s,
        });
        if output.arrived.is_some() {
            return (samples, rig);
        }
    }
    panic!("le vol n'est pas arrivé en {MAX_FLIGHT_S} s");
}

fn duration_s(samples: &[Sample]) -> f64 {
    samples.last().expect("au moins une image").t_s
}

/// Décalage caméra - cible (m).
fn offset_to(view: &CameraView, target: &NavTarget) -> DVec3 {
    UniversePos::delta_m(target.position, view.position)
}

fn moved_m(a: &CameraView, b: &CameraView) -> f64 {
    UniversePos::delta_m(a.position, b.position).length()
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

// ---------------------------------------------------------------------------------------------------------------
// f3 et f5

/// Distance (m) de la caméra au point visé `c` de la droite `S T` (centres de `s` et `t`), reconstruit comme le
/// point de la droite le plus proche du rayon de visée (la caméra regarde exactement `c`). Quasi colinéaire (fin du
/// vol : la caméra est sur la droite) : distance au centre de `t`, seule approximation disponible.
fn aim_distance_m(view: &CameraView, s: &NavTarget, t: &NavTarget) -> f64 {
    let cam = UniversePos::delta_m(s.position, view.position);
    let to_t = UniversePos::delta_m(s.position, t.position);
    let e = to_t.normalize();
    let f = view.forward();
    let (b, d, ec) = (f.dot(e), f.dot(cam), e.dot(cam));
    let denom = 1.0 - b * b;
    if denom > 1.0e-6 {
        (b * ec - d) / denom
    } else {
        (cam - to_t).length()
    }
}

/// Vitesses perceptives `q_i = |x_i - x_(i-1)| / (dt w_i)` (1/s), `w_i` : largeur de la vue au point visé.
fn perceptual_speeds(
    start: &CameraView,
    samples: &[Sample],
    s: &NavTarget,
    t: &NavTarget,
) -> Vec<f64> {
    let mut previous = *start;
    samples
        .iter()
        .map(|sample| {
            let w = window_m(aim_distance_m(&sample.view, s, t));
            let q = moved_m(&previous, &sample.view) / (FINE_DT_S * w);
            previous = sample.view;
            q
        })
        .collect()
}

/// Plus grand saut de `q` entre deux échantillons, `q` maximal, `q` au premier et au dernier échantillon.
fn q_statistics(q: &[f64]) -> (f64, f64, f64, f64) {
    let max = q.iter().copied().fold(0.0, f64::max);
    let jump = q
        .windows(2)
        .map(|p| (p[1] - p[0]).abs())
        .fold(0.0, f64::max);
    (jump, max, q[0], q[q.len() - 1])
}

fn assert_profile_is_continuous(q: &[f64], label: &str) -> (f64, f64) {
    let (jump, max, first, last) = q_statistics(q);
    eprintln!(
        "{label}: saut de q max = {jump:.3e}, q max = {max:.3e}, q premier = {first:.2e}, dernier = {last:.2e}"
    );
    assert!(jump <= 0.02 * max, "{label}: saut {jump} > 2 % de {max}");
    assert!(
        first <= 0.02 * max && last <= 0.02 * max,
        "{label}: bords {first} {last} / {max}"
    );
    (jump, max)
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

/// Vol Terre -> Saturne (le Soleil est sur la droite S T) avec Vénus à `lateral_rho` sphères d'exclusion de la
/// trajectoire sans obstacle, au début du vol (là où la caméra est lente). Renvoie `(distance minimale / rho,
/// distance minimale sans contournement / rho de Vénus, vitesses perceptives)`.
fn fly_past_venus(lateral_rho: f64) -> (f64, f64, Vec<f64>) {
    let plain = static_scene(&[]);
    let earth = target_of(&plain, EARTH);
    let rig = start_rig(&earth, START_DIR, EARTH_36000_KM_M);
    let (control, _) = fly(&rig.fly_to(SATURN), &plain, FINE_DT_S);
    let venus = venus_near_the_path(&control, 0.12, lateral_rho);
    let rho_venus = venus.radius_m + venus.min_altitude_m;
    let unmapped = control
        .windows(2)
        .map(|p| segment_distance_m(&p[0].view, &p[1].view, &venus))
        .fold(f64::INFINITY, f64::min);

    let scene = static_scene(&[venus]);
    let (samples, _) = fly(&rig.fly_to(SATURN), &scene, FINE_DT_S);
    let mut worst = f64::INFINITY;
    for sample in &samples {
        for body in &scene {
            let rho = body.radius_m + body.min_altitude_m;
            let d = distance_m(&sample.view, body);
            worst = worst.min(d / rho);
            assert!(
                d >= rho * (1.0 - 1.0e-9),
                "corps {:?} : {:.4} rho",
                body.id,
                d / rho
            );
        }
    }
    let (earth_t, saturn_t) = (target_of(&scene, EARTH), target_of(&scene, SATURN));
    let q = perceptual_speeds(&rig.view(), &samples, &earth_t, &saturn_t);
    (worst, unmapped / rho_venus, q)
}

#[test]
fn ca71_flight_goes_around_bodies() {
    // Vénus à droite de la trajectoire, dans la zone douce [rho ; 2 rho] : le chemin est écarté, sans à-coup.
    let (worst, unmapped, q) = fly_past_venus(1.3);
    eprintln!(
        "f5 Vénus à droite : distance minimale / rho = {worst:.4} (sans contournement : {unmapped:.3} rho de Vénus)"
    );
    assert!(
        unmapped > 1.0 && unmapped < 2.0,
        "la trajectoire doit longer Vénus dans la zone douce : {unmapped}"
    );
    assert!(worst >= 1.0 - 1.0e-9, "{worst}");
    assert_profile_is_continuous(&q, "f5 Vénus à droite");
    // Vénus en plein sur la trajectoire : la sphère reste inviolée (le chemin contourne par la surface ; la
    // continuité de la vitesse n'est garantie que pour un passage latéral).
    let (worst, unmapped, _) = fly_past_venus(0.0);
    eprintln!(
        "f5 Vénus sur le chemin : distance minimale / rho = {worst:.4} (sans contournement : {unmapped:.3} rho de Vénus)"
    );
    assert!(
        unmapped < 1.0,
        "le contrôle doit traverser Vénus : {unmapped}"
    );
    assert!(worst >= 1.0 - 1.0e-9, "{worst}");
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

/// Max de déplacement permis à une entrée de déplacement (molette, clavier) : fraction de l'altitude.
const MAX_INPUT_STEP_FRACTION: f64 = 0.25;

/// Mode libre à la pose de vol, sans saut, et `arrived` jamais émis (une seconde de plus, sans entrée).
fn assert_interrupted(
    rig_after: CameraRig,
    output: NavOutput,
    last: &CameraView,
    scene: &[NavTarget],
    max_step_m: f64,
    label: &str,
) {
    assert_eq!(rig_after.mode(), CameraMode::Free, "{label}");
    assert_eq!(output.arrived, None, "{label}");
    let step = moved_m(last, &rig_after.view());
    assert!(
        step <= max_step_m,
        "{label} : déplacement {step} m > {max_step_m} m"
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
    let key = |f: fn(&mut KeyState)| {
        let mut keys = KeyState::default();
        f(&mut keys);
        NavInput {
            keys,
            ..neutral_input()
        }
    };
    // (libellé, entrée, déplacement permis en m) : glisser, clic et Échap ne déplacent pas la caméra.
    let inputs: [(&str, NavInput, f64); 5] = [
        (
            "glisser",
            NavInput {
                drag_px: [40.0, -15.0],
                ..neutral_input()
            },
            1.0e-9 * altitude_m,
        ),
        (
            "molette",
            scroll_input(1.0),
            MAX_INPUT_STEP_FRACTION * altitude_m,
        ),
        (
            "clic",
            NavInput {
                click_px: Some([960.0, 540.0]),
                ..neutral_input()
            },
            1.0e-9 * altitude_m,
        ),
        (
            "touche",
            key(|k| k.forward = true),
            MAX_INPUT_STEP_FRACTION * altitude_m,
        ),
        (
            "Échap",
            NavInput {
                cancel: true,
                ..neutral_input()
            },
            1.0e-9 * altitude_m,
        ),
    ];
    for (label, input, max_step_m) in inputs {
        let (after, output) = rig.update(&input, &scene, &[], FRAME_DT_S);
        eprintln!(
            "f4 {label} : déplacement = {:.3e} m (altitude {altitude_m:.3e} m)",
            moved_m(&last, &after.view())
        );
        assert_interrupted(after, output, &last, &scene, max_step_m, label);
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
        assert_interrupted(after, output, &last, &scene, 0.0, label);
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
    // Diamètre angulaire apparent 2 asin(R/d) rapporté au champ vertical : un tiers de la hauteur d'écran.
    let apparent = 2.0 * (saturn.radius_m / distance).asin() / FOV_Y_RAD;
    eprintln!(
        "f6 centrage = {centre_px:.4} px, diamètre apparent = {:.4} de la hauteur (cible 0,3333), t = {wall_s:.3} s",
        apparent
    );
    assert!(centre_px <= 1.0, "centrage {centre_px} px");
    assert!(
        (apparent / (1.0 / 3.0) - 1.0).abs() <= 0.05,
        "diamètre apparent {apparent}"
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
