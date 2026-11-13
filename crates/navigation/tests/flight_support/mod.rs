//! Aides communes aux tests de vol (`ca71_flight`, `ca71_avoidance`) : constantes, scènes figées, références du
//! plan, pilote de vol et mesures de vitesse perceptive. Éphémérides synthétiques : `tests/support`.
#![allow(dead_code)] // chaque binaire de test n'utilise qu'une partie des aides
#![allow(clippy::disallowed_methods)] // D3 concerne la physique ; ces tests construisent des poses et des mesures

use std::f64::consts::{FRAC_PI_3, SQRT_2};

use glam::DVec3;
use pandora_coords::{CameraView, UniversePos};
use pandora_model::ObjectId;
use pandora_model::galactic::solar_system_origin;
use pandora_navigation::{CameraRig, NavOutput, NavTarget, min_altitude_m};

use super::support::*;

/// Champ vertical de `support::camera_near`.
pub const FOV_Y_RAD: f64 = FRAC_PI_3;
/// Vitesse de roulis du mode orbite et libre (rad/s) : borne du saut de roulis par image (`orbit::ROLL_RATE_RAD_PER_S`).
pub const ROLL_RATE_RAD_PER_S: f64 = 1.0;
/// `ρ` de l'article de van Wijk et Nuij.
pub const ZOOM_PAN_RHO: f64 = SQRT_2;
/// Durée d'un vol : `clamp(2 + 0,2 S, 2, 6)` s (plan § 3.2).
pub const FLIGHT_BASE_S: f64 = 2.0;
pub const FLIGHT_S_PER_UNIT: f64 = 0.2;
pub const FLIGHT_MIN_S: f64 = 2.0;
pub const FLIGHT_MAX_S: f64 = 6.0;
/// Pas de temps des mesures fines (f3, f5) : 1 ms.
pub const FINE_DT_S: f64 = 0.001;
/// Pas de temps d'une image à 60 Hz.
pub const FRAME_DT_S: f64 = 1.0 / 60.0;
/// Garde-fou : un vol dure au plus 6 s ; au-delà de 7 s le test échoue.
pub const MAX_FLIGHT_S: f64 = 7.0;
/// Rayons recopiés de IAU WGCCRE 2015 (Archinal et al. 2018) : tests synthétiques, ordre de grandeur suffisant.
pub const VENUS: ObjectId = ObjectId(2);
pub const MARS: ObjectId = ObjectId(5);
pub const PLUTO: ObjectId = ObjectId(10); // `data/bodies/bodies.json` : Neptune 9, Pluton 10
pub const VENUS_RADIUS_M: f64 = 6_051_800.0;
pub const MARS_RADIUS_M: f64 = 3_389_500.0;
pub const PLUTO_RADIUS_M: f64 = 1_188_300.0;
/// Distance de départ des cas : Terre à 36 000 km d'altitude, du centre.
pub const EARTH_RADIUS_M: f64 = 6_371_008.4;
pub const EARTH_36000_KM_M: f64 = EARTH_RADIUS_M + 36.0e6;
/// Direction de départ des caméras des tests (pas alignée sur la droite du vol).
pub const START_DIR: DVec3 = DVec3::new(0.8, -0.5, 0.35);
// ---------------------------------------------------------------------------------------------------------------
// Scènes

pub fn at(centre_m: DVec3) -> UniversePos {
    solar_system_origin()
        .try_add(centre_m)
        .expect("position finie")
}

pub fn fixed_body(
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
pub fn ecliptic_y() -> DVec3 {
    ecliptic_north().cross(DVec3::X).normalize()
}

/// Scène figée : Terre et Saturne de part et d'autre du Soleil (Terre en -X), Lune, Mars, Pluton, plus `extra`.
pub fn static_scene(extra: &[NavTarget]) -> Vec<NavTarget> {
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
pub fn start_rig(source: &NavTarget, dir: DVec3, distance_m: f64) -> CameraRig {
    camera_near(source, dir, distance_m)
}

/// Largeur de la vue (m) à la distance `distance_m` : `2 d tan(fov/2)`.
pub fn window_m(distance_m: f64) -> f64 {
    2.0 * distance_m * (FOV_Y_RAD / 2.0).tan()
}
// ---------------------------------------------------------------------------------------------------------------
// Pilote de vol

#[derive(Debug, Clone)]
pub struct Sample {
    pub view: CameraView,
    pub output: NavOutput,
    /// Temps mural écoulé à la fin de l'image (s).
    pub t_s: f64,
}

/// Images de `start` (avec sa demande de vol déjà posée) jusqu'à l'arrivée, `dt_s` constant, cibles figées.
pub fn fly(start: &CameraRig, targets: &[NavTarget], dt_s: f64) -> (Vec<Sample>, CameraRig) {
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

pub fn duration_s(samples: &[Sample]) -> f64 {
    samples.last().expect("au moins une image").t_s
}

/// Décalage caméra - cible (m).
pub fn offset_to(view: &CameraView, target: &NavTarget) -> DVec3 {
    UniversePos::delta_m(target.position, view.position)
}

pub fn moved_m(a: &CameraView, b: &CameraView) -> f64 {
    UniversePos::delta_m(a.position, b.position).length()
}
// ---------------------------------------------------------------------------------------------------------------
// f3 et f5

/// Distance (m) de la caméra au point visé `c` de la droite `S T` (centres de `s` et `t`), reconstruit comme le
/// point de la droite le plus proche du rayon de visée (la caméra regarde exactement `c`). Quasi colinéaire (fin du
/// vol : la caméra est sur la droite) : distance au centre de `t`, seule approximation disponible.
pub fn aim_distance_m(view: &CameraView, s: &NavTarget, t: &NavTarget) -> f64 {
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
pub fn perceptual_speeds(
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
pub fn q_statistics(q: &[f64]) -> (f64, f64, f64, f64) {
    let max = q.iter().copied().fold(0.0, f64::max);
    let jump = q
        .windows(2)
        .map(|p| (p[1] - p[0]).abs())
        .fold(0.0, f64::max);
    (jump, max, q[0], q[q.len() - 1])
}

pub fn assert_profile_is_continuous(q: &[f64], label: &str) -> (f64, f64) {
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

/// Diamètre projeté (fraction de la hauteur) du disque de `target` vu par `view`, mesuré sur les deux points du
/// limbe dans le plan vertical de la caméra, par la projection f32 du rendu (`project_px`).
pub fn projected_diameter_fraction(view: &CameraView, target: &NavTarget) -> f64 {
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
