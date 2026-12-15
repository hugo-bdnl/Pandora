//! Aides communes aux tests de vol (`ca71_flight`, `ca71_avoidance`) : constantes, scènes figées, références du
//! plan, pilote de vol et mesures de vitesse perceptive. Éphémérides synthétiques : `tests/support`.
#![allow(dead_code)] // chaque binaire de test n'utilise qu'une partie des aides
#![allow(clippy::disallowed_methods)] // D3 concerne la physique ; ces tests construisent des poses et des mesures

use std::f64::consts::{FRAC_PI_3, SQRT_2};

use glam::DVec3;
use pandora_coords::{CameraView, UniversePos};
use pandora_model::ObjectId;
use pandora_model::galactic::solar_system_origin;
use pandora_navigation::{CameraModeRequest, CameraRig, NavOutput, NavTarget, min_altitude_m};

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
        shape: None,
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

// ---------------------------------------------------------------------------------------------------------------
// Éphémérides mobiles (D-U1f-1)

/// Vol enregistré dans un ciel : vue de départ, images, et cibles de chaque image (`frames[k]` : cibles de l'image
/// `k`, `samples[k]` : vue rendue à la même image) ; `start_targets` : cibles de l'instant du départ.
pub struct SkyFlight {
    pub start: CameraView,
    pub start_targets: Vec<NavTarget>,
    pub samples: Vec<Sample>,
    pub frames: Vec<Vec<NavTarget>>,
}

/// Instant mural (s) où le vol est demandé et son chemin calculé, le même pour tous les pas : le chemin (longueur,
/// durée) dépend des positions des corps à cet instant, pas du pas `dt_s`.
pub const FLIGHT_REQUEST_WALL_S: f64 = FRAME_DT_S;

/// Orbite à `altitude_m` de la surface de la Terre, demande de vol vers `target` à `FLIGHT_REQUEST_WALL_S` (image de
/// durée nulle : le vol est résolu sans avancer), puis images de `dt_s` jusqu'à l'arrivée. `rate_s_per_s` : secondes
/// simulées par seconde murale (0 : cibles figées à l'instant 0).
pub fn fly_in_sky(
    sky: &Sky,
    altitude_m: f64,
    target: ObjectId,
    rate_s_per_s: f64,
    dt_s: f64,
) -> SkyFlight {
    let t0 = sky.targets(0.0);
    let earth = target_of(&t0, EARTH);
    let rig = start_rig(&earth, START_DIR, earth.radius_m + altitude_m)
        .with_mode(CameraModeRequest::Orbit);
    let rig = rig.update(&neutral_input(), &t0, &[], FRAME_DT_S).0;
    let request = sky.targets(rate_s_per_s * FLIGHT_REQUEST_WALL_S);
    let mut rig = rig
        .fly_to(target)
        .update(&neutral_input(), &request, &[], 0.0)
        .0;
    let mut flight = SkyFlight {
        start: rig.view(),
        start_targets: request,
        samples: Vec::new(),
        frames: Vec::new(),
    };
    for n in 1..=((MAX_FLIGHT_S / dt_s).ceil() as usize) {
        let t_s = n as f64 * dt_s;
        let targets = sky.targets(rate_s_per_s * (FLIGHT_REQUEST_WALL_S + t_s));
        let (next, output) = rig.update(&neutral_input(), &targets, &[], dt_s);
        rig = next;
        flight.samples.push(Sample {
            view: rig.view(),
            output,
            t_s,
        });
        flight.frames.push(targets);
        if output.arrived.is_some() {
            return flight;
        }
    }
    panic!("le vol n'est pas arrivé en {MAX_FLIGHT_S} s");
}

impl SkyFlight {
    /// Pas successifs `|r_k - r_(k-1)|` (m) de la position relative `r = caméra - corps` : le corps est pris à la
    /// position de **chaque image** (repère du corps, pas repère inertiel).
    pub fn relative_steps_m(&self, id: ObjectId) -> Vec<f64> {
        let mut previous = offset_to(&self.start, &target_of(&self.start_targets, id));
        self.samples
            .iter()
            .zip(&self.frames)
            .map(|(sample, targets)| {
                let relative = offset_to(&sample.view, &target_of(targets, id));
                let step = (relative - previous).length();
                previous = relative;
                step
            })
            .collect()
    }

    /// Vitesses perceptives de f3 dans le repère de la cible `t` : `q_k = |r_k - r_(k-1)| / (dt w_k)`, `r = caméra -
    /// cible` aux positions de chaque image, `w_k = window_m(aim_distance_m)` : largeur de la vue au point visé, calculée
    /// avec les positions `S_k` (Terre) et `T_k` (cible) de l'image. Pour des corps immobiles, c'est exactement
    /// `perceptual_speeds`.
    pub fn target_frame_speeds(&self, target: ObjectId, dt_s: f64) -> Vec<f64> {
        let steps = self.relative_steps_m(target);
        self.samples
            .iter()
            .zip(&self.frames)
            .zip(steps)
            .map(|((sample, targets), step)| {
                let (s, t) = (target_of(targets, EARTH), target_of(targets, target));
                step / (dt_s * window_m(aim_distance_m(&sample.view, &s, &t)))
            })
            .collect()
    }
}

/// Plus grand écart (relatif à `|r|`) entre la position relative `r = caméra - corps` de ce vol et celle du vol `fine`
/// (même ciel, pas `ratio` fois plus petit) aux instants communs, avant l'arrivée de l'un ou l'autre. La position
/// d'un vol ne dépend que de l'instant (chemin, cibles de l'instant) : un écart non nul vient d'un état qui dépend du
/// pas, tel un test de segment fait dans le mauvais repère.
pub fn max_deviation_from_finer(
    coarse: &SkyFlight,
    fine: &SkyFlight,
    ratio: usize,
    id: ObjectId,
) -> f64 {
    let relative = |flight: &SkyFlight, k: usize| {
        offset_to(&flight.samples[k].view, &target_of(&flight.frames[k], id))
    };
    let common = (coarse.samples.len() - 1).min((fine.samples.len() - 1) / ratio);
    (0..common)
        .map(|k| {
            let (c, f) = (relative(coarse, k), relative(fine, (k + 1) * ratio - 1));
            (c - f).length() / f.length()
        })
        .fold(0.0, f64::max)
}

// ---------------------------------------------------------------------------------------------------------------
// Ciel de Mars : Mars et ses deux lunes rapides (vol en temps accéléré, test de segment des petits corps)

pub const PHOBOS: ObjectId = ObjectId(100);
pub const DEIMOS: ObjectId = ObjectId(101);

/// `Sky::solar_system()` plus Mars (1,5237 au, 1,8808 an : NASA Planetary Fact Sheet), Phobos (a = 9 376 km,
/// P = 0,31891 j, rayon moyen 11,1 km) et Deimos (a = 23 463 km, P = 1,26244 j, rayon moyen 6,2 km : NASA Planetary
/// Satellite Physical/Mean Orbital Parameters, orbites circulaires dans l'écliptique pour ce banc). Les phases des
/// lunes sont des paramètres : le contact n'arrive que pour certaines phases, que le test balaie.
pub fn mars_sky(phobos_phase_rad: f64, deimos_phase_rad: f64) -> Sky {
    let mut sky = Sky::solar_system();
    let sun = 0;
    let mars = sky.bodies.len();
    let body = |id, hid, radius_m, parent, orbit_radius_m, period_s, phase_rad| Body {
        id,
        horizons_id: hid,
        radius_m,
        parent: Some(parent),
        orbit_radius_m,
        period_s,
        phase_rad,
        is_light_source: false,
    };
    sky.bodies.extend([
        body(
            MARS,
            "499",
            MARS_RADIUS_M,
            sun,
            1.5237 * AU_M,
            1.8808 * YEAR_S,
            4.0,
        ),
        body(
            PHOBOS,
            "401",
            11_100.0,
            mars,
            9_376.0e3,
            0.31891 * DAY_S,
            phobos_phase_rad,
        ),
        body(
            DEIMOS,
            "402",
            6_200.0,
            mars,
            23_463.0e3,
            1.26244 * DAY_S,
            deimos_phase_rad,
        ),
    ]);
    sky
}

// ---------------------------------------------------------------------------------------------------------------
// Premières images d'un vol demandé avec un pas `dt > 0` (défaut B1 : saut à la première image)

/// Images d'orbite autour de la Terre, dans le ciel mobile, avant la demande de vol.
pub const ORBIT_FRAMES_BEFORE_REQUEST: usize = 3;

/// Position relative `r = caméra - Terre` (Terre à la position de **chaque image**) de l'image qui précède la
/// demande (indice 0), puis des `frames` premières images du vol (indices 1 à `frames`). La demande de vol est reçue
/// par l'image 1 avec un pas `dt_s > 0` (en conditions réelles : une image ordinaire). `rate_s_per_s` : secondes
/// simulées par seconde murale. `frozen` : le ciel reste à l'instant de la demande (même vol, cibles figées : le
/// chemin, sa durée et ses pas sont ceux du vol mobile, au mouvement des corps près).
pub fn first_frames_relative_to_earth(
    sky: &Sky,
    dir: DVec3,
    altitude_m: f64,
    target: ObjectId,
    (rate_s_per_s, frozen): (f64, bool),
    dt_s: f64,
    frames: usize,
) -> Vec<DVec3> {
    let request_n = ORBIT_FRAMES_BEFORE_REQUEST;
    let sky_at = |n: usize| {
        let wall_n = if frozen { request_n } else { n };
        sky.targets(rate_s_per_s * wall_n as f64 * dt_s)
    };
    let t0 = sky_at(0);
    let earth0 = target_of(&t0, EARTH);
    let mut rig = start_rig(&earth0, dir.normalize(), earth0.radius_m + altitude_m)
        .with_mode(CameraModeRequest::Orbit);
    let mut relative = Vec::new();
    for n in 0..(request_n + frames) {
        if n == request_n {
            rig = rig.fly_to(target);
        }
        let targets = sky_at(n);
        rig = rig.update(&neutral_input(), &targets, &[], dt_s).0;
        if n + 1 >= request_n {
            relative.push(offset_to(&rig.view(), &target_of(&targets, EARTH)));
        }
    }
    relative
}

/// Pas relatifs à la Terre `|r_k - r_(k-1)|` et variations de distance `| |r_k| - |r_(k-1)| |` (m), `k` de 1 à `frames`.
pub fn steps_and_distance_changes_m(relative: &[DVec3]) -> Vec<(f64, f64)> {
    relative
        .windows(2)
        .map(|w| {
            (
                (w[1] - w[0]).length(),
                (w[1].length() - w[0].length()).abs(),
            )
        })
        .collect()
}
