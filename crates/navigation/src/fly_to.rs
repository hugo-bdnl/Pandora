//! Vol animé vers une cible (lot U1c, EF-09, CA-71) : chemin zoom-pan de van Wijk et Nuij (`zoom_pan.rs`).
//!
//! Le chemin est calculé une fois au départ. À chaque image, la fraction de longueur parcourue `s = ease(t / T)`
//! donne l'avancement `u` du point visé `c = S + u (T - S)` (positions **de l'image courante** de `S` et de `T`) et la
//! largeur `w` de la vue ; la caméra est à `c + back(s) w / (2 tan(fov/2))` et regarde `c`. À `s = 1` elle est à
//! `T + back1 d_arrivée` : passage en suivi (D66) sans saut.

use glam::{DQuat, DVec3};
use pandora_coords::UniversePos;
use pandora_model::ObjectId;

use crate::free::FreeState;
use crate::input::SafeInput;
use crate::limits::{max_zoom_distance_m, nearest_body, push_out_soft};
use crate::orbit::{ECLIPTIC_NORTH_ICRF, enter_tracking, look_orientation};
use crate::rig::{CameraRig, ModeState, NavTarget, Pose, Scene, Step};
use crate::zoom_pan::ZoomPanPath;

/// Durée d'un vol : `FLIGHT_BASE_S + FLIGHT_S_PER_UNIT S`, bornée à `[FLIGHT_MIN_S ; FLIGHT_MAX_S]` (plan § 3.2).
const FLIGHT_BASE_S: f64 = 2.0;
const FLIGHT_S_PER_UNIT: f64 = 0.2;
const FLIGHT_MIN_S: f64 = 2.0;
const FLIGHT_MAX_S: f64 = 6.0;
/// À l'arrivée, le disque de la cible occupe `1 / ARRIVAL_SCREEN_RATIO` du champ vertical : `d = R / tan(fov / 6)`.
const ARRIVAL_SCREEN_RATIO: f64 = 3.0;
/// Distance de repli (m) entre la caméra libre et le point visé quand aucun corps n'est connu.
const FALLBACK_AIM_DISTANCE_M: f64 = 1.0e7;
/// Sous cette fraction de la distance d'arrivée, le point visé et la cible sont confondus (`back1 = back0`).
const SAME_POINT_FRACTION: f64 = 1.0e-9;
/// Sous ce sinus, deux directions unitaires sont jugées colinéaires.
const COLLINEAR_SIN_EPS: f64 = 1.0e-6;
/// Sous cette norme, un vecteur est jugé nul.
const NEGLIGIBLE_NORM: f64 = 1.0e-9;

/// État d'un vol en cours. `target` est lu par `CameraRig::mode`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Flight {
    pub target: ObjectId,
    /// Corps visé au départ (suivi : la cible suivie), mobile ; sinon le point fixe `aim_fixed`.
    aim_body: Option<ObjectId>,
    aim_fixed: UniversePos,
    /// Corps de départ : sa sphère d'exclusion n'est qu'une frontière dure (le chemin s'en écarte seul).
    departure_body: Option<ObjectId>,
    path: ZoomPanPath,
    duration_s: f64,
    elapsed_s: f64,
    /// Direction point visé -> caméra au départ, et cible -> point visé à l'arrivée (unitaires).
    back0: DVec3,
    back1: DVec3,
    up0: DVec3,
    arrival_distance_m: f64,
}

impl Flight {
    /// Vol fictif vers `target`, pour les tests de `rig.rs` (que U1c ne modifie pas) : U1c le garde à jour.
    #[cfg(test)]
    pub(crate) fn test_stub(target: ObjectId) -> Self {
        Self {
            target,
            aim_body: None,
            aim_fixed: UniversePos::ORIGIN,
            departure_body: None,
            path: ZoomPanPath::new(1.0, 1.0, 0.0),
            duration_s: FLIGHT_MIN_S,
            elapsed_s: 0.0,
            back0: DVec3::Z,
            back1: DVec3::Z,
            up0: DVec3::Y,
            arrival_distance_m: 1.0,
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
    body: Option<ObjectId>,
}

/// Smootherstep `6t⁵ - 15t⁴ + 10t³` : vitesse et accélération nulles aux deux bouts.
fn smootherstep(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * t * (t * (6.0 * t - 15.0) + 10.0)
}

/// Durée du vol (s) pour un chemin de longueur `path_length`.
fn flight_duration_s(path_length: f64) -> f64 {
    (FLIGHT_BASE_S + FLIGHT_S_PER_UNIT * path_length).clamp(FLIGHT_MIN_S, FLIGHT_MAX_S)
}

/// Largeur de la vue (m) à la distance `distance_m` : `2 d tan(fov/2)`.
fn window_m(distance_m: f64, fov_y_rad: f64) -> f64 {
    2.0 * distance_m * (fov_y_rad / 2.0).tan()
}

/// Distance d'arrivée : le disque occupe le tiers de la hauteur (`R / tan(fov/6)`), au moins `2ρ`.
fn arrival_distance_m(target: &NavTarget, fov_y_rad: f64) -> f64 {
    let disk = target.radius_m / (fov_y_rad / (2.0 * ARRIVAL_SCREEN_RATIO)).tan();
    let floor = 2.0 * crate::limits::exclusion_radius_m(target);
    disk.max(floor).min(max_zoom_distance_m(target))
}

/// Vol suivi en orbite ou en suivi : le point visé est la cible suivie (mobile).
fn tracking_departure(body: &NavTarget, pose: &Pose) -> Option<Departure> {
    let rel = UniversePos::delta_m(body.position, pose.position);
    let distance_m = rel.length();
    if !distance_m.is_finite() {
        return None;
    }
    Some(Departure {
        aim_body: Some(body.id),
        aim: body.position,
        distance_m,
        back0: rel.try_normalize().unwrap_or(pose.orientation * DVec3::Z),
        body: Some(body.id),
    })
}

/// Vol depuis la navigation libre (ou un vol en cours) : point fixe devant la caméra, à la distance du corps le
/// plus proche (repli `FALLBACK_AIM_DISTANCE_M` sans corps).
fn free_departure(pose: &Pose, scene: &Scene<'_>) -> Option<Departure> {
    let nearest = nearest_body(pose.position, scene.targets);
    let distance_m = nearest
        .map(|b| UniversePos::delta_m(b.position, pose.position).length())
        .filter(|d| d.is_finite() && *d > 0.0)
        .unwrap_or(FALLBACK_AIM_DISTANCE_M);
    let forward = pose.orientation * DVec3::NEG_Z;
    Some(Departure {
        aim_body: None,
        aim: pose.position.try_add(forward * distance_m).ok()?,
        distance_m,
        back0: -forward,
        body: nearest.map(|b| b.id),
    })
}

fn departure(from: &CameraRig, scene: &Scene<'_>) -> Option<Departure> {
    match &from.mode {
        ModeState::Tracking(t) => match scene.get(t.target) {
            Some(body) => tracking_departure(body, &from.pose),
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
        departure_body: start.body,
        duration_s: flight_duration_s(path.length),
        path,
        elapsed_s: 0.0,
        back0: start.back0,
        back1,
        up0: from.pose.orientation * DVec3::Y,
        arrival_distance_m: arrival_m,
    })
}

/// Axe unitaire perpendiculaire à `a` : `nord × a`, repli `X × a` si `a` est le nord.
fn perpendicular_axis(a: DVec3) -> DVec3 {
    let north = ECLIPTIC_NORTH_ICRF.cross(a);
    if north.length() > COLLINEAR_SIN_EPS {
        north.normalize()
    } else {
        DVec3::X.cross(a).normalize()
    }
}

/// Direction unitaire à la fraction `t` de la rotation de `a` vers `b` (unitaires). Directions opposées : rotation
/// autour de `nord × a` (repli `X`), par le haut.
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

impl Flight {
    /// Haut de référence : le haut de départ mélangé au nord de l'écliptique.
    fn up_hint(&self, eased: f64) -> DVec3 {
        let mixed = self.up0 * (1.0 - eased) + ECLIPTIC_NORTH_ICRF * eased;
        if mixed.length() > NEGLIGIBLE_NORM {
            mixed
        } else {
            ECLIPTIC_NORTH_ICRF
        }
    }

    /// Corps dont la sphère d'exclusion n'est qu'une frontière dure : départ, point visé, cible.
    fn hard_bodies(&self) -> Vec<ObjectId> {
        [self.departure_body, self.aim_body, Some(self.target)]
            .into_iter()
            .flatten()
            .collect()
    }

    /// Pose à la fraction de longueur `eased` (0 à 1), ou `None` si la position n'est pas représentable.
    fn pose_at(
        &self,
        eased: f64,
        fov_y_rad: f64,
        target: &NavTarget,
        scene: &Scene<'_>,
    ) -> Option<Pose> {
        let (u, w_m) = self.path.at(eased);
        let aim = self
            .aim_body
            .and_then(|id| scene.get(id))
            .map_or(self.aim_fixed, |b| b.position);
        let back = blend_directions(self.back0, self.back1, eased);
        let distance_m = if eased >= 1.0 {
            self.arrival_distance_m
        } else {
            w_m / (2.0 * (fov_y_rad / 2.0).tan())
        };
        let to_aim = UniversePos::delta_m(target.position, aim);
        let raw = target
            .position
            .try_add(to_aim * (1.0 - u) + back * distance_m)
            .ok()?;
        let position = push_out_soft(raw, scene.targets, &self.hard_bodies(), back);
        Some(Pose {
            position,
            orientation: look_orientation(-back, self.up_hint(eased)),
        })
    }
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
    let next = f.pose_at(smootherstep(fraction), fov_y_rad, target, scene);
    match (next, fraction >= 1.0) {
        (Some(arrival), true) => arrive(target, &arrival),
        (None, true) => dropped(pose),
        (reached, false) => Step {
            pose: reached.unwrap_or(*pose),
            mode: ModeState::Flight(Flight {
                elapsed_s,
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
    fn smootherstep_is_flat_at_both_ends_and_symmetric() {
        assert_eq!((smootherstep(0.0), smootherstep(1.0)), (0.0, 1.0));
        assert!((smootherstep(0.5) - 0.5).abs() < 1.0e-15);
        assert!(smootherstep(1.0e-3) < 1.0e-8 && 1.0 - smootherstep(1.0 - 1.0e-3) < 1.0e-8);
        assert_eq!(smootherstep(-1.0), 0.0);
    }

    #[test]
    fn opposite_directions_turn_over_the_north_without_nan() {
        let a = DVec3::new(1.0, 0.0, 0.0);
        let mid = blend_directions(a, -a, 0.5);
        assert!((mid.length() - 1.0).abs() < 1.0e-12);
        assert!(mid.dot(a).abs() < 1.0e-12);
        assert!(mid.dot(ECLIPTIC_NORTH_ICRF).abs() > 0.99);
        assert!((blend_directions(a, -a, 1.0) + a).length() < 1.0e-12);
        assert_eq!(blend_directions(a, a, 0.7), a);
    }

    #[test]
    fn flight_duration_is_bounded() {
        assert_eq!(flight_duration_s(0.0), 2.0);
        assert!((flight_duration_s(5.0) - 3.0).abs() < 1.0e-12);
        assert_eq!(flight_duration_s(1.0e3), 6.0);
    }
}
