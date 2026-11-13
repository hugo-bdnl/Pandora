//! Mode libre (lot U1b, EF-09b) : regarder autour de soi, se déplacer latéralement, avancer au clavier ou à la
//! molette, sans jamais entrer dans un corps.
//!
//! La vitesse est proportionnelle à l'altitude `h` au-dessus de la **surface** du corps le plus proche (celle que
//! l'on affiche) : on avance vite dans le vide, lentement près d'un corps. Après le déplacement, un test
//! segment-sphère (`first_contact`) arrête la caméra sur la sphère d'exclusion (aucun passage « à travers » entre deux
//! images), puis `push_out_hard` et `clamp_outer` tiennent les bornes dures.

use glam::{DQuat, DVec3};
use pandora_coords::UniversePos;

use crate::input::SafeInput;
use crate::limits::{
    clamp_outer, first_contact, nearest_surface_altitude_m, origin_distance_m, point_along,
    push_out_hard,
};
use crate::orbit::{ROLL_RATE_RAD_PER_S, ZOOM_STEP, ZOOM_TAU_S};
use crate::rig::{KeyState, ModeState, NavTarget, Pose, Scene, Step};

/// Vitesse de déplacement par seconde murale, en altitudes (plan § 2.1 : `v = 1,0 × h`).
pub(crate) const FREE_SPEED_PER_S: f64 = 1.0;
/// Facteur de la touche Maj.
pub(crate) const FAST_FACTOR: f64 = 10.0;
/// Glisser de la hauteur de l'écran avec le bouton droit : déplacement latéral de cette fraction de `h` (le champ
/// de vision n'est pas connu du mode libre ; 1,0 correspond à un champ vertical d'environ 53°).
pub(crate) const PAN_ALTITUDES_PER_SCREEN_HEIGHT: f64 = 1.0;
/// Rotation du regard par hauteur d'écran glissée (rad), comme l'orbite (π par hauteur).
const LOOK_RAD_PER_SCREEN_HEIGHT: f64 = std::f64::consts::PI;
/// Avance de la molette par image au plus, en altitudes : borne `|Δ ln h|` à 0,14 par image (critère b6 : 0,15).
const MAX_WHEEL_STEP_ALTITUDES: f64 = 0.13;
/// L'avance restante demandée ne dépasse pas ce nombre d'altitudes (une rafale de 50 crans ne s'accumule pas).
const MAX_TRAVEL_GOAL_ALTITUDES: f64 = 4.0;
/// Sous cette avance restante (m), la consigne est considérée comme atteinte.
const WHEEL_SNAP_M: f64 = 1.0e-6;
/// Altitude de repli sans aucune cible : distance à l'origine, au moins 1 m.
const NO_TARGET_MIN_ALTITUDE_M: f64 = 1.0;
/// Peau de sécurité de la sphère d'exclusion, en fraction de son rayon : au-dessus de l'ulp des positions
/// (≤ 6 × 10^-5 m à 5 × 10^11 m) pour que la distance mesurée après arrondi reste ≥ ρ.
const EXCLUSION_SKIN_FRACTION: f64 = 1.0e-9;

/// État du mode libre : l'avance restante demandée à la molette.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct FreeState {
    /// Avance restante (m, `+` = vers l'avant), consommée par un filtre exponentiel en temps mural.
    pub travel_goal_m: f64,
}

impl FreeState {
    /// Libre, au repos : aucune avance en cours.
    pub(crate) fn at_rest() -> Self {
        Self { travel_goal_m: 0.0 }
    }
}

/// Altitude `h` (m) servant à la vitesse : au-dessus de la surface du corps le plus proche, sinon distance à l'origine.
fn speed_altitude_m(pos: UniversePos, scene: &Scene<'_>) -> f64 {
    nearest_surface_altitude_m(pos, scene.targets)
        .unwrap_or_else(|| origin_distance_m(pos))
        .max(NO_TARGET_MIN_ALTITUDE_M)
}

/// Rotation locale de l'image : lacet et tangage au glisser (le monde suit le pointeur), roulis à Q/E (même sens
/// que `orbit::apply_roll` : droite = rotation positive autour de l'axe de visée, soit `-Z` caméra).
fn local_rotation(input: &SafeInput, dt_s: f64) -> DQuat {
    let height = input.height_px();
    let [dx, dy] = input.drag_px;
    let (yaw, pitch) = if height > 0.0 {
        let unit = LOOK_RAD_PER_SCREEN_HEIGHT / height;
        (dx * unit, dy * unit)
    } else {
        (0.0, 0.0)
    };
    let roll_sign = f64::from(i8::from(input.keys.roll_right) - i8::from(input.keys.roll_left));
    let roll = roll_sign * ROLL_RATE_RAD_PER_S * dt_s;
    DQuat::from_axis_angle(DVec3::Y, yaw)
        * DQuat::from_axis_angle(DVec3::X, pitch)
        * DQuat::from_axis_angle(DVec3::NEG_Z, roll)
}

/// Direction des touches de mouvement dans le repère de la caméra (norme ≤ 1 : la diagonale n'est pas plus rapide).
fn key_direction(keys: &KeyState) -> DVec3 {
    let axis = |positive: bool, negative: bool| f64::from(i8::from(positive) - i8::from(negative));
    let local = DVec3::new(
        axis(keys.right, keys.left),
        axis(keys.up, keys.down),
        -axis(keys.forward, keys.back),
    );
    if local.length_squared() > 1.0 {
        local.normalize()
    } else {
        local
    }
}

/// Avance de la molette pour cet `dt` : met à jour la consigne puis en consomme une part, bornée à `h × 0,13`.
/// Rend `(avance signée en m, avance restante en m)`.
fn wheel_travel(goal_m: f64, notches: f64, h_m: f64, dt_s: f64) -> (f64, f64) {
    let per_notch = h_m * (1.0 - ZOOM_STEP.powf(-notches));
    let limit = MAX_TRAVEL_GOAL_ALTITUDES * h_m;
    let goal = (goal_m + per_notch).clamp(-limit, limit);
    let share = goal * (1.0 - (-dt_s / ZOOM_TAU_S).exp());
    let step = share.clamp(
        -MAX_WHEEL_STEP_ALTITUDES * h_m,
        MAX_WHEEL_STEP_ALTITUDES * h_m,
    );
    let remaining = goal - step;
    (
        step,
        if remaining.abs() < WHEEL_SNAP_M {
            0.0
        } else {
            remaining
        },
    )
}

/// Déplacement de l'image (repère ICRF, m) et avance restante : clavier (vitesse ∝ `h`), glisser droit (le monde suit
/// le pointeur) et molette (le long du regard).
fn displacement_m(
    f: &FreeState,
    orientation: DQuat,
    input: &SafeInput,
    h_m: f64,
    dt_s: f64,
) -> (DVec3, f64) {
    let speed = FREE_SPEED_PER_S * h_m * if input.keys.fast { FAST_FACTOR } else { 1.0 };
    let keyed = orientation * (key_direction(&input.keys) * speed * dt_s);
    let height = input.height_px();
    let [px, py] = input.pan_px;
    let panned = if height > 0.0 {
        let unit = PAN_ALTITUDES_PER_SCREEN_HEIGHT * h_m / height;
        orientation * DVec3::new(-px * unit, py * unit, 0.0)
    } else {
        DVec3::ZERO
    };
    let (advance, remaining) = wheel_travel(f.travel_goal_m, input.scroll_notches, h_m, dt_s);
    (
        keyed + panned + orientation * (DVec3::NEG_Z * advance),
        remaining,
    )
}

/// Les cibles avec une peau de `EXCLUSION_SKIN_FRACTION` sur la sphère d'exclusion.
fn skinned(targets: &[NavTarget]) -> Vec<NavTarget> {
    targets
        .iter()
        .map(|t| {
            let rho = t.radius_m + t.min_altitude_m;
            NavTarget {
                min_altitude_m: t.min_altitude_m + EXCLUSION_SKIN_FRACTION * rho,
                ..*t
            }
        })
        .collect()
}

/// Vrai si `pos` coïncide exactement avec le centre d'une cible.
fn at_a_centre(pos: UniversePos, targets: &[NavTarget]) -> bool {
    targets
        .iter()
        .any(|t| UniversePos::delta_m(t.position, pos) == DVec3::ZERO)
}

/// Position suivante : segment `prev -> prev + move` arrêté au premier contact, hors de toute sphère, dans la sphère
/// de 10^5 au. Rend aussi si un contact a eu lieu. Erreur de position : `prev`.
fn constrained(
    prev: UniversePos,
    move_m: DVec3,
    targets: &[NavTarget],
    back: DVec3,
) -> (UniversePos, bool) {
    let Ok(next) = prev.try_add(move_m) else {
        return (prev, false);
    };
    if move_m == DVec3::ZERO && at_a_centre(prev, targets) {
        // Immobile exactement au centre d'un corps : direction d'éjection indéfinie (test de `rig.rs`), la pose reste.
        return (prev, false);
    }
    let skin = skinned(targets);
    let contact = first_contact(prev, next, &skin);
    let stopped = contact.map_or(next, |c| point_along(prev, next, c.fraction));
    let outside = push_out_hard(stopped, &skin, back);
    (clamp_outer(outside), contact.is_some())
}

/// Un pas du mode libre : rotation, déplacement (clavier, glisser droit, molette), non-traversée, borne extérieure.
pub(crate) fn step_free(
    f: &FreeState,
    pose: &Pose,
    input: &SafeInput,
    scene: &Scene<'_>,
    dt_s: f64,
) -> Step {
    let rotation = local_rotation(input, dt_s);
    let orientation = if rotation == DQuat::IDENTITY {
        pose.orientation
    } else {
        (pose.orientation * rotation).normalize()
    };
    let h_m = speed_altitude_m(pose.position, scene);
    let (move_m, remaining_m) = displacement_m(f, orientation, input, h_m, dt_s);
    let back = orientation * DVec3::Z;
    let (position, touched) = constrained(pose.position, move_m, scene.targets, back);
    let travel_goal_m = if touched { 0.0 } else { remaining_m };
    Step {
        pose: Pose {
            position,
            orientation,
        },
        mode: ModeState::Free(FreeState { travel_goal_m }),
        arrived: None,
    }
}
