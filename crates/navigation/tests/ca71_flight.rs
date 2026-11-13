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
/// Vitesse de roulis du mode orbite et libre (rad/s) : borne du saut de roulis par image (`orbit::ROLL_RATE_RAD_PER_S`).
const ROLL_RATE_RAD_PER_S: f64 = 1.0;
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

/// Distance d'arrivée : le **diamètre projeté** du disque vaut le tiers de la hauteur. Le limbe est vu sous l'angle
/// `α` tel que `sin α = R/d`, projeté à `tan α / tan(fov/2)` de la demi-hauteur ; `tan α = R / sqrt(d² - R²)` égal à
/// `tan(fov/2) / 3` donne `d = R sqrt(1 + 9 / tan²(fov/2))` (5,29 R à 60°). Plancher `2ρ`.
fn arrival_distance_m(t: &NavTarget) -> f64 {
    let tan_half = (FOV_Y_RAD / 2.0).tan();
    let projected = t.radius_m * (1.0 + 9.0 / (tan_half * tan_half)).sqrt();
    projected.max(2.0 * (t.radius_m + t.min_altitude_m))
}

/// Diamètre projeté (fraction de la hauteur) du disque de `target` vu par `view`, mesuré sur les deux points du
/// limbe dans le plan vertical de la caméra, par la projection f32 du rendu (`project_px`).
fn projected_diameter_fraction(view: &CameraView, target: &NavTarget) -> f64 {
    let d = distance_m(view, target);
    let r = target.radius_m;
    let to_camera = offset_to(view, target).normalize();
    let limb = |sign: f64| {
        let tangent =
            (r * r / d) * to_camera + sign * r * (1.0 - r * r / (d * d)).sqrt() * view.up();
        let point = target.position.try_add(tangent).expect("position finie");
        project_px(view, point, VIEWPORT_PX).expect("limbe devant la caméra")[1]
    };
    (limb(-1.0) - limb(1.0)).abs() / f64::from(VIEWPORT_PX[1])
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
