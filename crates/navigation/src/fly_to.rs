//! Vol animé vers une cible (lot U1c, EF-09, CA-71) : chemin zoom-pan de van Wijk et Nuij (`zoom_pan.rs`).
//!
//! Le chemin est calculé une fois au départ. À chaque image, la fraction de longueur parcourue `p = ease(t / T)`
//! donne l'avancement `u` du point visé `c = S + u (T - S)` (positions **de l'image courante** de `S` et de `T`) et la
//! largeur `w` de la vue ; la caméra est à `c + back(p) w / (2 tan(fov/2))` et regarde `c`. À `p = 1` elle est à
//! `T + back1 d_arrivée` : passage en suivi (D66) sans saut.
//!
//! Non-traversée des corps : la trajectoire nominale reçoit des bosses latérales continues là où elle passe près d'un
//! corps (`zoom_pan::detour_offset_m`, y compris le corps de départ quand la cible est derrière lui) ; un test
//! segment-sphère (`first_contact`) entre la pose précédente et la nouvelle garde les images trop espacées, et la
//! projection dure `push_out_hard` tient la garantie par échantillon. Le segment se teste dans le repère de **chaque
//! corps** (`BodyFrame`) : à 1 an/s la Terre avance de 9,4e8 m par ms, et un segment pris dans le repère inertiel
//! coupait à tort sa sphère d'exclusion (défaut D-U1f-1). Les positions précédentes viennent du rig (image de la pose
//! précédente, `CameraRig::previous_positions`), pas de la scène courante (défaut B1). Un corps apparu ou déplacé de plus
//! de `MAX_BODY_JUMP_RHO` rho en une image, relativement à la cible du vol (que la caméra suit), n'a pas de segment.

use glam::{DQuat, DVec3};
use pandora_coords::UniversePos;
use pandora_model::ObjectId;

use crate::free::FreeState;
use crate::input::SafeInput;
use crate::limits::{
    Contact, exclusion_radius_m, first_contact, max_zoom_distance_m, nearest_body, point_along,
    push_out_hard,
};
use crate::orbit::{
    ECLIPTIC_NORTH_ICRF, ROLL_RATE_RAD_PER_S, Tracking, enter_tracking, look_orientation,
};
use crate::rig::{CameraRig, ModeState, NavTarget, Pose, Scene, Step};
use crate::zoom_pan::{Obstacle, ZoomPanPath, detour_offset_m, smootherstep};

/// Durée d'un vol : `FLIGHT_BASE_S + FLIGHT_S_PER_UNIT S`, bornée à `[FLIGHT_MIN_S ; FLIGHT_MAX_S]` (plan § 3.2).
const FLIGHT_BASE_S: f64 = 2.0;
const FLIGHT_S_PER_UNIT: f64 = 0.2;
const FLIGHT_MIN_S: f64 = 2.0;
const FLIGHT_MAX_S: f64 = 6.0;
/// À l'arrivée, le diamètre **projeté** du disque de la cible vaut `1 / ARRIVAL_SCREEN_RATIO` de la hauteur d'écran.
const ARRIVAL_SCREEN_RATIO: f64 = 3.0;
/// Distance de repli (m) entre la caméra libre et le point visé quand aucun corps n'est connu.
const FALLBACK_AIM_DISTANCE_M: f64 = 1.0e7;
/// Sous cette fraction de la distance d'arrivée, le point visé et la cible sont confondus (`back1 = back0`).
const SAME_POINT_FRACTION: f64 = 1.0e-9;
/// Sous ce sinus, deux directions unitaires sont jugées colinéaires.
const COLLINEAR_SIN_EPS: f64 = 1.0e-6;
/// Sous cette norme, un vecteur est jugé nul.
const NEGLIGIBLE_NORM: f64 = 1.0e-9;
/// Marge (fraction de `rho`) de la déviation d'un segment qui traverse une sphère d'exclusion.
const CHORD_MARGIN: f64 = 0.05;
/// Déviations successives d'un segment avant de l'arrêter au contact.
const CHORD_DEVIATIONS: usize = 4;
/// Un segment dont le plus proche passage est avant cette fraction de sa longueur n'est pas dévié (la pose précédente
/// est alors le point le plus proche : c'est la garantie par échantillon qui s'applique).
const CHORD_MIN_FRACTION: f64 = 0.05;
/// Arrêts successifs d'un segment au premier contact : l'arrêt sur un corps peut rentrer dans la sphère d'un autre
/// (chaque corps a son propre `prev`), il est donc recommencé jusqu'à ce qu'aucun contact ne reste.
const MAX_STOP_ITERATIONS: usize = 8;
/// Un contact à plus de cette fraction du segment est une pose posée sur la sphère par l'arrêt précédent (l'arrondi
/// la rend encore « entrante » (fraction mesurée à 1 - 3e-9 en rasant)) : le segment est réglé.
const SETTLED_FRACTION: f64 = 1.0 - 1.0e-6;
/// Un corps qui se déplace de plus de ce nombre de `rho` en une image est apparu ou déplacé d'un coup : son segment
/// n'a pas de sens, seule la projection `push_out_hard` par échantillon s'applique.
const MAX_BODY_JUMP_RHO: f64 = 10.0;
/// Le redressement du roulis ne dépasse pas cette fraction de la vitesse de roulis de la caméra (`ROLL_RATE_RAD_PER_S`).
const UPRIGHT_RATE_FRACTION: f64 = 0.9;
/// Redressement du roulis vers le haut de l'écliptique : sans effet quand le regard est presque le long du nord.
const UPRIGHT_FADE_SIN: f64 = 0.2;

/// État d'un vol en cours. `target` est lu par `CameraRig::mode`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Flight {
    pub target: ObjectId,
    /// Corps visé au départ (suivi : la cible suivie), mobile ; sinon le point fixe `aim_fixed`.
    aim_body: Option<ObjectId>,
    aim_fixed: UniversePos,
    path: ZoomPanPath,
    duration_s: f64,
    elapsed_s: f64,
    /// Direction point visé -> caméra au départ, et cible -> point visé à l'arrivée (unitaires).
    back0: DVec3,
    back1: DVec3,
    arrival_distance_m: f64,
    /// Position de chaque corps de la scène à l'image précédente (celle de `Pose` précédente) : le segment
    /// « pose précédente -> nouvelle pose » se teste dans le repère de chaque corps (`clear_of_bodies`), pas dans
    /// le repère inertiel où un corps qui avance de 10^9 m par image (1 an/s) couperait à tort le segment.
    previous_positions: Vec<(ObjectId, UniversePos)>,
}

impl Flight {
    /// Vol fictif vers `target`, pour les tests de `rig.rs` (que U1c ne modifie pas) : U1c le garde à jour.
    #[cfg(test)]
    pub(crate) fn test_stub(target: ObjectId) -> Self {
        Self {
            target,
            aim_body: None,
            aim_fixed: UniversePos::ORIGIN,
            path: ZoomPanPath::new(1.0, 1.0, 0.0),
            duration_s: FLIGHT_MIN_S,
            elapsed_s: 0.0,
            back0: DVec3::Z,
            back1: DVec3::Z,
            arrival_distance_m: 1.0,
            previous_positions: Vec::new(),
        }
    }
}

/// Point visé et caméra au départ du vol.
struct Departure {
    aim_body: Option<ObjectId>,
    aim: UniversePos,
    /// Distance caméra - point visé (m).
    distance_m: f64,
    back0: DVec3,
}

/// Durée du vol (s) pour un chemin de longueur `path_length`.
fn flight_duration_s(path_length: f64) -> f64 {
    (FLIGHT_BASE_S + FLIGHT_S_PER_UNIT * path_length).clamp(FLIGHT_MIN_S, FLIGHT_MAX_S)
}

/// Largeur de la vue (m) à la distance `distance_m` : `2 d tan(fov/2)`.
fn window_m(distance_m: f64, fov_y_rad: f64) -> f64 {
    2.0 * distance_m * (fov_y_rad / 2.0).tan()
}

/// Distance d'arrivée : le diamètre projeté du disque vaut le tiers de la hauteur. Le limbe est vu sous l'angle `α`
/// (`sin α = R/d`), projeté à `tan α / tan(fov/2)` de la demi-hauteur ; `tan α = R / sqrt(d² - R²)` égal à
/// `tan(fov/2) / 3` donne `d = R sqrt(1 + 9 / tan²(fov/2))` (5,29 R à 60°). Au moins `2ρ`.
pub(crate) fn arrival_distance_m(target: &NavTarget, fov_y_rad: f64) -> f64 {
    let tan_half = (fov_y_rad / 2.0).tan();
    let ratio = ARRIVAL_SCREEN_RATIO / tan_half;
    let projected = target.radius_m * (1.0 + ratio * ratio).sqrt();
    let floor = 2.0 * exclusion_radius_m(target);
    projected.max(floor).min(max_zoom_distance_m(target))
}

/// Vol suivi en orbite ou en suivi : le point visé est la cible suivie (mobile). La caméra suivie est recalculée
/// depuis la cible **de la même image** (plan § 2.1 et § 2.3) : le départ est `body.position + offset_m`, pas la pose
/// de l'image précédente (en retard du déplacement de la cible, donc fausse dès 1 h/s). L'orientation de départ est
/// celle de la pose, qui regarde déjà la cible le long de `-offset_m`.
fn tracking_departure(body: &NavTarget, tracking: &Tracking, pose: &Pose) -> Option<Departure> {
    let distance_m = tracking.offset_m.length();
    if !distance_m.is_finite() {
        return None;
    }
    Some(Departure {
        aim_body: Some(body.id),
        aim: body.position,
        distance_m,
        back0: tracking
            .offset_m
            .try_normalize()
            .unwrap_or(pose.orientation * DVec3::Z),
    })
}

/// Vol depuis la navigation libre (ou un vol en cours) : point fixe devant la caméra, à la distance du corps le
/// plus proche (repli `FALLBACK_AIM_DISTANCE_M` sans corps).
fn free_departure(pose: &Pose, scene: &Scene<'_>) -> Option<Departure> {
    let distance_m = nearest_body(pose.position, scene.targets)
        .map(|b| UniversePos::delta_m(b.position, pose.position).length())
        .filter(|d| d.is_finite() && *d > 0.0)
        .unwrap_or(FALLBACK_AIM_DISTANCE_M);
    let forward = pose.orientation * DVec3::NEG_Z;
    Some(Departure {
        aim_body: None,
        aim: pose.position.try_add(forward * distance_m).ok()?,
        distance_m,
        back0: -forward,
    })
}

fn departure(from: &CameraRig, scene: &Scene<'_>) -> Option<Departure> {
    match &from.mode {
        ModeState::Tracking(t) => match scene.get(t.target) {
            Some(body) => tracking_departure(body, t, &from.pose),
            None => free_departure(&from.pose, scene),
        },
        _ => free_departure(&from.pose, scene),
    }
}

/// Démarre un vol de `from` (mode et pose courants, demande déjà retirée) vers `target`. Cible inconnue (absente
/// de l'image, rayon invalide) ou géométrie non finie : `None` (demande abandonnée, mode inchangé).
pub(crate) fn start_flight(
    target: ObjectId,
    from: &CameraRig,
    scene: &Scene<'_>,
) -> Option<Flight> {
    let t = scene.get(target)?;
    let fov = from.fov_y_rad;
    let start = departure(from, scene)?;
    let arrival_m = arrival_distance_m(t, fov);
    let aim_to_target = UniversePos::delta_m(start.aim, t.position);
    let d1_m = aim_to_target.length();
    if !(d1_m.is_finite() && start.distance_m.is_finite() && fov.is_finite()) {
        return None;
    }
    let back1 = if d1_m > SAME_POINT_FRACTION * arrival_m {
        -aim_to_target / d1_m
    } else {
        start.back0
    };
    let path = ZoomPanPath::new(
        window_m(start.distance_m, fov),
        window_m(arrival_m, fov),
        d1_m,
    );
    Some(Flight {
        target,
        aim_body: start.aim_body,
        aim_fixed: start.aim,
        duration_s: flight_duration_s(path.length),
        path,
        elapsed_s: 0.0,
        back0: start.back0,
        back1,
        arrival_distance_m: arrival_m,
        // Positions de l'image de la pose de départ : celles de la scène courante (déplacement nul) si le rig n'a
        // pas d'historique (premier `update`).
        previous_positions: if from.previous_positions.is_empty() {
            scene.positions()
        } else {
            from.previous_positions.clone()
        },
    })
}

/// Axe unitaire perpendiculaire à `a` : `a × nord`, repli `a × X` si `a` est le nord. La rotation de `a` autour de cet
/// axe passe par le **nord** (`(a × n) × a = n - a (a·n)`).
fn perpendicular_axis(a: DVec3) -> DVec3 {
    let axis = a.cross(ECLIPTIC_NORTH_ICRF);
    if axis.length() > COLLINEAR_SIN_EPS {
        axis.normalize()
    } else {
        a.cross(DVec3::X).normalize()
    }
}

/// Direction unitaire à la fraction `t` de la rotation de `a` vers `b` (unitaires). Directions opposées : rotation
/// autour de `a × nord`, par le haut.
fn blend_directions(a: DVec3, b: DVec3, t: f64) -> DVec3 {
    let cross = a.cross(b);
    let (sin, cos) = (cross.length(), a.dot(b));
    let axis = if sin > COLLINEAR_SIN_EPS {
        cross / sin
    } else if cos > 0.0 {
        return a;
    } else {
        perpendicular_axis(a)
    };
    (DQuat::from_axis_angle(axis, sin.atan2(cos) * t) * a).normalize()
}

/// Avancement d'une image : fraction de chemin atteinte, précédente, et durée murale de l'image.
#[derive(Debug, Clone, Copy)]
struct Progress {
    p: f64,
    p_prev: f64,
    dt_s: f64,
}

/// Données d'une image du vol : cible, décalage du point visé et champ.
struct FrameGeometry<'a> {
    target: &'a NavTarget,
    /// Vecteur cible -> point visé (m), positions de l'image courante.
    to_aim_m: DVec3,
    fov_y_rad: f64,
}

impl Flight {
    /// Décalage nominal (m) de la caméra par rapport à la cible à la fraction de chemin `p`, sans évitement.
    fn nominal_offset_m(&self, p: f64, g: &FrameGeometry<'_>) -> DVec3 {
        let (u, w_m) = self.path.at(p);
        let back = blend_directions(self.back0, self.back1, p);
        let distance_m = if p >= 1.0 {
            self.arrival_distance_m
        } else {
            w_m / (2.0 * (g.fov_y_rad / 2.0).tan())
        };
        g.to_aim_m * (1.0 - u) + back * distance_m
    }

    /// Position nominale plus bosses d'évitement de tous les corps de la scène, à la fraction `p`.
    fn avoiding_offset_m(&self, p: f64, g: &FrameGeometry<'_>, scene: &Scene<'_>) -> DVec3 {
        let obstacles: Vec<Obstacle> = scene
            .targets
            .iter()
            .map(|t| Obstacle {
                centre_m: UniversePos::delta_m(g.target.position, t.position),
                rho_m: exclusion_radius_m(t),
            })
            .collect();
        let nominal = |q: f64| self.nominal_offset_m(q, g);
        nominal(p) + detour_offset_m(&nominal, &obstacles, p)
    }

    /// Orientation à la fraction `p` : regarde le point visé (`-back`) ; le haut est transporté d'une image à l'autre
    /// (rotation de moindre arc du regard : pas de bascule de roulis), puis redressé vers le nord de l'écliptique en
    /// proportion de l'avancement, sans effet quand le regard est presque le long du nord.
    fn orientation_at(&self, prev: &Pose, back: DVec3, step: &Progress) -> DQuat {
        let Progress { p, p_prev, dt_s } = *step;
        let forward = -back;
        let arc = DQuat::from_rotation_arc(prev.orientation * DVec3::NEG_Z, forward);
        let up = arc * (prev.orientation * DVec3::Y);
        let north_part = ECLIPTIC_NORTH_ICRF - forward * ECLIPTIC_NORTH_ICRF.dot(forward);
        let sin_a = north_part.length();
        if sin_a <= NEGLIGIBLE_NORM || p_prev >= 1.0 {
            return look_orientation(forward, up);
        }
        let upright = north_part / sin_a;
        let angle = forward.dot(up.cross(upright)).atan2(up.dot(upright));
        let share = ((p - p_prev) / (1.0 - p_prev)).clamp(0.0, 1.0)
            * smootherstep(sin_a / UPRIGHT_FADE_SIN);
        let limit = UPRIGHT_RATE_FRACTION * ROLL_RATE_RAD_PER_S * dt_s;
        let roll = (angle * share).clamp(-limit, limit);
        look_orientation(forward, DQuat::from_axis_angle(forward, roll) * up)
    }

    /// Pose à la fraction `p` (la précédente était à `p_prev`), ou `None` si la position n'est pas représentable.
    fn pose_at(
        &self,
        step: &Progress,
        g: &FrameGeometry<'_>,
        scene: &Scene<'_>,
        prev: &Pose,
    ) -> Option<Pose> {
        let offset = self.avoiding_offset_m(step.p, g, scene);
        let back = blend_directions(self.back0, self.back1, step.p);
        let raw = g.target.position.try_add(offset).ok()?;
        Some(Pose {
            position: clear_of_bodies(
                prev.position,
                raw,
                scene.targets,
                &self.previous_positions,
                target_moved_m(&self.previous_positions, g.target),
                back,
            ),
            orientation: self.orientation_at(prev, back, step),
        })
    }
}

/// Déplacement de la cible du vol depuis l'image précédente (nul si elle n'y figurait pas, ou position non finie).
fn target_moved_m(previous_positions: &[(ObjectId, UniversePos)], target: &NavTarget) -> DVec3 {
    previous_positions
        .iter()
        .find(|(id, _)| *id == target.id)
        .map(|(_, before)| UniversePos::delta_m(*before, target.position))
        .filter(|moved| moved.is_finite())
        .unwrap_or(DVec3::ZERO)
}

/// Dévie `next` pour que le segment `prev -> next` ne traverse pas la sphère d'exclusion de `body` : décalage de
/// l'extrémité dans la direction qui éloigne le point le plus proche du centre, de façon que ce point soit à
/// `rho (1 + CHORD_MARGIN)`. `None` si le plus proche passage est trop près de `prev`.
fn deflect_chord(prev: UniversePos, next: UniversePos, body: &NavTarget) -> Option<UniversePos> {
    let start = UniversePos::delta_m(body.position, prev);
    let chord = UniversePos::delta_m(prev, next);
    let fraction =
        (-start.dot(chord) / chord.length_squared().max(f64::MIN_POSITIVE)).clamp(0.0, 1.0);
    if fraction < CHORD_MIN_FRACTION {
        return None;
    }
    let closest = start + chord * fraction;
    let rho = exclusion_radius_m(body);
    let away = closest.try_normalize().unwrap_or_else(|| {
        chord
            .cross(ECLIPTIC_NORTH_ICRF)
            .try_normalize()
            .unwrap_or(DVec3::X)
    });
    let missing = rho * (1.0 + CHORD_MARGIN) - closest.length();
    next.try_add(away * (missing / fraction)).ok()
}

/// Un corps et la pose précédente de la caméra **portée dans son repère** : `prev` translatée du déplacement du
/// corps entre l'image précédente et l'image courante. `prev -> next` est alors le déplacement relatif au corps, dont
/// la position courante est `body.position`.
struct BodyFrame<'a> {
    body: &'a NavTarget,
    prev: UniversePos,
}

/// Les corps dont le segment a un sens : position précédente connue et déplacement d'au plus `MAX_BODY_JUMP_RHO rho`
/// en une image. Les autres (apparus, déplacés d'un coup) n'ont pas de segment : `push_out_hard` seul s'y applique.
fn body_frames<'a>(
    prev: UniversePos,
    targets: &'a [NavTarget],
    previous_positions: &[(ObjectId, UniversePos)],
    reference_moved_m: DVec3,
) -> Vec<BodyFrame<'a>> {
    targets
        .iter()
        .filter_map(|body| {
            let (_, before) = previous_positions.iter().find(|(id, _)| *id == body.id)?;
            let moved = UniversePos::delta_m(*before, body.position);
            // Déplacement relatif à la cible du vol : la caméra suit la cible, elle partage donc son mouvement
            // héliocentrique ; seul le reste peut faire traverser la sphère entre deux poses.
            let relative = moved - reference_moved_m;
            let within_reach = relative.length() <= MAX_BODY_JUMP_RHO * exclusion_radius_m(body);
            if !(moved.is_finite() && relative.is_finite() && within_reach) {
                return None;
            }
            let carried = prev.try_add(moved).ok()?;
            Some(BodyFrame {
                body,
                prev: carried,
            })
        })
        .collect()
}

/// Premier contact du déplacement vers `next`, chaque corps étant vu dans son repère ; le corps et son `prev`.
fn first_contact_in_frames<'a>(
    next: UniversePos,
    frames: &'a [BodyFrame<'a>],
) -> Option<(Contact, &'a BodyFrame<'a>)> {
    frames
        .iter()
        .filter_map(|f| first_contact(f.prev, next, std::slice::from_ref(f.body)).map(|c| (c, f)))
        .min_by(|x, y| {
            x.0.fraction
                .total_cmp(&y.0.fraction)
                .then(x.0.id.cmp(&y.0.id))
        })
}

/// Déviations puis arrêt du segment `prev -> next` : déviation (`CHORD_DEVIATIONS` fois), puis arrêt au premier
/// contact avec une sphère d'exclusion. Chaque corps voit son propre segment (`BodyFrame`).
fn deflect_then_stop(frames: &[BodyFrame<'_>], next: UniversePos) -> UniversePos {
    let mut candidate = next;
    for _ in 0..CHORD_DEVIATIONS {
        let Some((contact, frame)) = first_contact_in_frames(candidate, frames) else {
            break;
        };
        match deflect_chord(frame.prev, candidate, frame.body) {
            Some(moved) => candidate = moved,
            None => {
                candidate = point_along(frame.prev, candidate, contact.fraction);
                break;
            }
        }
    }
    for _ in 0..MAX_STOP_ITERATIONS {
        let Some((contact, frame)) = unsettled_contact(candidate, frames) else {
            break;
        };
        candidate = point_along(frame.prev, candidate, contact.fraction);
    }
    candidate
}

/// Premier contact du segment vers `next` qui n'est pas déjà réglé (`SETTLED_FRACTION`).
fn unsettled_contact<'a>(
    next: UniversePos,
    frames: &'a [BodyFrame<'a>],
) -> Option<(Contact, &'a BodyFrame<'a>)> {
    first_contact_in_frames(next, frames).filter(|(c, _)| c.fraction < SETTLED_FRACTION)
}

/// Position finale : segment dévié puis, en dernier recours, arrêté au premier contact avec une sphère d'exclusion ;
/// projection dure hors de toutes les sphères (garantie par échantillon). Le segment est celui de la pose précédente
/// à la nouvelle dans le repère de **chaque corps** (`BodyFrame`) : seul le déplacement relatif au corps peut le
/// faire traverser.
fn clear_of_bodies(
    prev: UniversePos,
    next: UniversePos,
    targets: &[NavTarget],
    previous_positions: &[(ObjectId, UniversePos)],
    reference_moved_m: DVec3,
    fallback_dir: DVec3,
) -> UniversePos {
    let frames = body_frames(prev, targets, previous_positions, reference_moved_m);
    push_out_hard(deflect_then_stop(&frames, next), targets, fallback_dir)
}

/// Fin de la navigation du vol : libre à la pose courante (cible disparue, pose non représentable).
fn dropped(pose: &Pose) -> Step {
    Step {
        pose: *pose,
        mode: ModeState::Free(FreeState::at_rest()),
        arrived: None,
    }
}

/// Arrivée : suivi de la cible (D66) à la pose d'arrivée, `arrived` émis.
fn arrive(target: &NavTarget, pose: &Pose) -> Step {
    match enter_tracking(target, pose, true) {
        Some((tracking, tracked)) => Step {
            pose: tracked,
            mode: ModeState::Tracking(tracking),
            arrived: Some(target.id),
        },
        None => dropped(pose),
    }
}

/// Un pas du vol : avance l'horloge de `dt_s` (secondes murales) et rend la pose du chemin ; à la fin du chemin,
/// passe en suivi de la cible. Cible disparue : libre à la pose courante.
pub(crate) fn step_flight(
    f: &Flight,
    pose: &Pose,
    fov_y_rad: f64,
    _input: &SafeInput,
    scene: &Scene<'_>,
    dt_s: f64,
) -> Step {
    let Some(target) = scene.get(f.target) else {
        return dropped(pose);
    };
    let elapsed_s = f.elapsed_s + dt_s;
    let fraction = (elapsed_s / f.duration_s).min(1.0);
    let aim = f
        .aim_body
        .and_then(|id| scene.get(id))
        .map_or(f.aim_fixed, |b| b.position);
    let geometry = FrameGeometry {
        target,
        to_aim_m: UniversePos::delta_m(target.position, aim),
        fov_y_rad,
    };
    let progress = Progress {
        p: smootherstep(fraction),
        p_prev: smootherstep(f.elapsed_s / f.duration_s),
        dt_s,
    };
    let next = f.pose_at(&progress, &geometry, scene, pose);
    match (next, fraction >= 1.0) {
        (Some(arrival), true) => arrive(target, &arrival),
        (None, true) => dropped(pose),
        (reached, false) => Step {
            pose: reached.unwrap_or(*pose),
            mode: ModeState::Flight(Flight {
                elapsed_s,
                previous_positions: scene.positions(),
                ..f.clone()
            }),
            arrived: None,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opposite_directions_turn_over_the_north_without_nan() {
        let a = DVec3::new(1.0, 0.0, 0.0);
        let mid = blend_directions(a, -a, 0.5);
        assert!((mid.length() - 1.0).abs() < 1.0e-12);
        assert!(mid.dot(a).abs() < 1.0e-12);
        // Par le nord, pas par le sud : le sens de la rotation compte.
        assert!(mid.dot(ECLIPTIC_NORTH_ICRF) > 0.99, "{mid}");
        assert!((blend_directions(a, -a, 1.0) + a).length() < 1.0e-12);
        assert_eq!(blend_directions(a, a, 0.7), a);
    }

    #[test]
    fn opposite_directions_along_the_north_axis_fall_back_to_x() {
        let a = ECLIPTIC_NORTH_ICRF;
        let mid = blend_directions(a, -a, 0.5);
        assert!((mid.length() - 1.0).abs() < 1.0e-12 && mid.dot(a).abs() < 1.0e-12);
    }

    #[test]
    fn flight_duration_is_bounded() {
        assert_eq!(flight_duration_s(0.0), 2.0);
        assert!((flight_duration_s(5.0) - 3.0).abs() < 1.0e-12);
        assert_eq!(flight_duration_s(1.0e3), 6.0);
    }

    #[test]
    fn arrival_distance_gives_a_third_of_the_height_in_projected_diameter() {
        let target = NavTarget {
            id: ObjectId(1),
            position: pandora_model::galactic::solar_system_origin(),
            radius_m: 6.0e6,
            min_altitude_m: 4.0e5,
            is_light_source: false,
            shape: None,
        };
        for fov in [0.5, std::f64::consts::FRAC_PI_3, 1.5] {
            let d = arrival_distance_m(&target, fov);
            let tan_alpha = target.radius_m / (d * d - target.radius_m * target.radius_m).sqrt();
            let fraction = tan_alpha / (fov / 2.0).tan();
            assert!(
                (fraction - 1.0 / 3.0).abs() < 1.0e-12,
                "fov {fov} : {fraction}"
            );
        }
        // 60° : 5,29 R.
        let d = arrival_distance_m(&target, std::f64::consts::FRAC_PI_3);
        assert!((d / target.radius_m - 5.2915).abs() < 1.0e-3);
    }

    // -----------------------------------------------------------------------------------------------------------
    // Segments dans le repère de chaque corps (m1, m2)

    fn sphere(id: u64, centre_m: DVec3) -> NavTarget {
        NavTarget {
            id: ObjectId(id),
            position: at(centre_m),
            radius_m: 1.0e6,
            min_altitude_m: 0.0, // rho = 1e6 m
            is_light_source: false,
            shape: None,
        }
    }

    fn at(centre_m: DVec3) -> UniversePos {
        pandora_model::galactic::solar_system_origin()
            .try_add(centre_m)
            .expect("position finie")
    }

    /// Position de `body` à l'image précédente : `body.position - shift_m`.
    fn moved_by(body: &NavTarget, shift_m: DVec3) -> (ObjectId, UniversePos) {
        (
            body.id,
            body.position.try_add(-shift_m).expect("position finie"),
        )
    }

    /// Suite pseudo-aléatoire déterministe dans `[-1 ; 1[`.
    fn lcg(state: &mut u64) -> f64 {
        *state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((*state >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0
    }

    /// m1 : après l'arrêt, plus aucun corps n'a de contact entrant, chaque corps étant vu dans son repère. Deux
    /// corps, dont un se déplace par image ; l'arrêt sur l'un entre dans la sphère de l'autre pour 9 tirages sur 40 000
    /// avec un seul arrêt. Reste 2 tirages sur 40 000 : deux `prev` qui se contredisent (cycle des arrêts, mesuré
    /// stable sur 8 itérations), où seule `push_out_hard` tient la garantie par échantillon.
    #[test]
    fn the_final_stop_leaves_no_contact_with_any_body() {
        let mut state = 0x5eed_u64;
        let (mut stopped_count, mut failures) = (0, Vec::new());
        for case in 0..40000 {
            let mut v = || DVec3::new(lcg(&mut state), lcg(&mut state), lcg(&mut state));
            let a = sphere(1, 3.0e6 * v());
            let b = sphere(2, 3.0e6 * v());
            let shift = 8.0e6 * v();
            let previous = [(a.id, a.position), moved_by(&b, shift)];
            let (prev, next) = (at(DVec3::ZERO), at(6.0e6 * v()));
            let targets = [a, b];
            let frames = body_frames(prev, &targets, &previous, DVec3::ZERO);
            let stopped = deflect_then_stop(&frames, next);
            if unsettled_contact(stopped, &frames).is_some() {
                failures.push(case);
            }
            stopped_count += usize::from(frames.len() == 2 && stopped != next);
        }
        assert!(stopped_count > 2000, "tirages utiles : {stopped_count}");
        assert!(
            failures.len() <= 4,
            "{} tirages, premiers : {:?}",
            failures.len(),
            &failures[..failures.len().min(5)]
        );
    }

    /// Tirage 21427 du test précédent (un des 9 échecs sur 40 000) : l'arrêt sur un corps rentre dans la sphère de
    /// l'autre (B, déplacé de 6 rho), que le segment unique d'arrêt ne revérifiait pas.
    #[test]
    fn the_stop_on_one_body_is_checked_against_the_other() {
        let a = sphere(
            1,
            DVec3::new(
                -1_113_321.162_231_445,
                15_781.154_907_226_563,
                1_172_513.429_199_219,
            ),
        );
        let b = sphere(
            2,
            DVec3::new(
                330_923.114_132_903_6,
                794_330.579_101_562_5,
                -388_069.811_852_130_86,
            ),
        );
        let shift = DVec3::new(
            2_666_396.982_885_704_4,
            5_015_843.888_140_834,
            -1_922_472.845_677_893,
        );
        let previous = [(a.id, a.position), moved_by(&b, shift)];
        let next = at(DVec3::new(
            -1_205_435.532_897_949_2,
            -1_241_264.800_590_576_2,
            643_072.168_091_796_9,
        ));
        let targets = [a, b];
        let frames = body_frames(at(DVec3::ZERO), &targets, &previous, DVec3::ZERO);
        let stopped = deflect_then_stop(&frames, next);
        assert!(unsettled_contact(stopped, &frames).is_none());
    }

    /// m2 : un corps déplacé de 100 rho en une image n'arrête pas la caméra (son segment n'a pas de sens), ni un corps
    /// absent de l'image précédente ; sous le seuil, le segment du repère du corps s'applique.
    #[test]
    fn a_body_that_jumped_or_appeared_does_not_stop_the_camera() {
        let body = sphere(1, DVec3::new(3.0e6, 0.0, 0.0));
        let (prev, next) = (at(DVec3::ZERO), at(DVec3::new(-1.0e6, 0.0, 0.0)));
        let stopped_for = |previous: &[(ObjectId, UniversePos)]| {
            clear_of_bodies(prev, next, &[body], previous, DVec3::ZERO, DVec3::X) != next
        };
        // Repère du corps : la caméra part de `prev + déplacement du corps` et traverse la sphère vers `next`.
        let jump = |rho: f64| [moved_by(&body, DVec3::new(rho * 1.0e6, 0.0, 0.0))];
        assert!(stopped_for(&jump(5.0)), "5 rho : le segment s'applique");
        assert!(!stopped_for(&jump(100.0)), "100 rho : pas de segment");
        assert!(!stopped_for(&[]), "corps absent de l'image précédente");
        // Sans mouvement, un segment qui traverse la sphère s'arrête.
        let across = at(DVec3::new(6.0e6, 0.0, 0.0));
        let still = [(body.id, body.position)];
        assert_ne!(
            clear_of_bodies(prev, across, &[body], &still, DVec3::ZERO, DVec3::X),
            across
        );
    }

    /// m2b : un corps qui avance autant que la cible du vol (la caméra la suit) garde son segment, quelle que soit
    /// la vitesse du temps ; avec une référence nulle (cible figée) le comportement est celui de m2 (même résultat).
    #[test]
    fn a_body_moving_with_the_target_keeps_its_segment() {
        let body = sphere(1, DVec3::new(3.0e6, 0.0, 0.0));
        let shift = DVec3::new(0.0, 1.0e9, 0.0); // 1000 rho par image, comme la Terre à 1 an/s
        // `prev` portée dans le repère du corps (prev + shift) est à l'origine, la sphère est à 3e6 m sur x.
        let (prev, across) = (at(-shift), at(DVec3::new(6.0e6, 0.0, 0.0)));
        let previous = [moved_by(&body, shift)];
        let stopped = |reference: DVec3| {
            clear_of_bodies(prev, across, &[body], &previous, reference, DVec3::X) != across
        };
        assert!(
            stopped(shift),
            "corps et cible avancent ensemble : le segment s'applique"
        );
        assert!(
            !stopped(DVec3::ZERO),
            "référence figée : 1000 rho, pas de segment"
        );
        let half = shift * 0.5;
        assert!(
            !stopped(half),
            "mouvement relatif de 500 rho : pas de segment"
        );
        let still = [(body.id, body.position)];
        let bodies = [body];
        let frames = body_frames(prev, &bodies, &still, DVec3::ZERO);
        assert_eq!(frames.len(), 1, "cible figée : inchangé");
        assert_eq!(frames[0].prev, prev, "cible figée : prev non translatée");
    }
}
