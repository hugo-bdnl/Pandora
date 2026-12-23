//! Modes orbite et suivi (lot U1a).
//!
//! La position de la caméra n'est jamais intégrée : à chaque image elle est recalculée depuis la position de la
//! cible **de la même image** (`target.position.try_add(offset_m)`), donc la distance vaut `|offset_m|` quelle que
//! soit la vitesse de la cible. Orbite : le décalage est fixe dans l'ICRF (les étoiles ne bougent pas). Suivi
//! (D66, Q1 A) : le décalage tourne avec la direction cible -> source de lumière (le Soleil reste fixe à l'écran).

use std::f64::consts::PI;

use glam::{DQuat, DVec3};
use pandora_coords::{CameraView, UniversePos};
use pandora_model::ObjectId;

use crate::free::FreeState;
use crate::input::SafeInput;
use crate::limits::{
    exclusion_radius_m, is_oblate, max_zoom_distance_m, min_radial_limit_m, radial_limit_m,
};
use crate::rig::{ModeState, NavTarget, Pose, Scene, Step};

/// Nord de l'écliptique en ICRF : `(0, -sin ε, cos ε)`, ε = 84 381,406″ (obliquité moyenne J2000, IAU 2006 ;
/// Capitaine, Wallace et Chapront 2003, A&A 412, 567 ; `docs/physics/constantes.md`). Constante d'affichage : axe
/// vertical de la caméra, sans effet sur la physique. `sin ε` et `cos ε` sont les valeurs f64 les plus proches
/// (le test `ecliptic_north_matches_the_obliquity` les recalcule).
pub const ECLIPTIC_NORTH_ICRF: DVec3 =
    DVec3::new(0.0, -0.397_776_969_112_605_96, 0.917_482_143_065_241_9);
/// Pas de zoom par cran de molette (rapport de distances).
pub(crate) const ZOOM_STEP: f64 = 1.25;
/// Constante de temps du filtre de zoom (s, temps mural).
pub(crate) const ZOOM_TAU_S: f64 = 0.12;
/// Vitesse de roulis (rad/s, temps mural) : Q/E, autour de l'axe de visée (plan § 2.3). Partagée avec la caméra libre.
pub(crate) const ROLL_RATE_RAD_PER_S: f64 = 1.0;
/// Sous `-1 + ` cette valeur, le produit scalaire de deux directions les dit opposées (arc indéfini).
const OPPOSITE_DIRECTIONS_EPS: f64 = 1.0e-6;
/// Inclinaison maximale de l'orbite par rapport à l'équateur de l'écliptique : 89°.
pub(crate) const MAX_ELEVATION_RAD: f64 = 89.0 * PI / 180.0;
/// Sous cet écart de `ln d` à la consigne, la distance n'est pas retouchée (évite le bruit d'arrondi).
const ZOOM_SNAP_LN: f64 = 1.0e-12;
/// Sous cette fraction de la sphère d'exclusion, la direction caméra-cible est indéfinie.
const UNDEFINED_DIRECTION_FRACTION: f64 = 1.0e-9;
/// Sous cette longueur, la composante horizontale d'une direction est jugée nulle (pôle).
const POLE_HORIZONTAL_EPS: f64 = 1.0e-9;

/// État de l'orbite ou du suivi d'une cible.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Tracking {
    pub target: ObjectId,
    /// Vrai : suivi (Soleil fixe) ; faux : orbite (étoiles fixes).
    pub follow: bool,
    /// Caméra - cible, axes ICRF (m).
    pub offset_m: DVec3,
    /// `ln` de la distance visée (consigne de zoom, avant filtrage).
    pub log_distance_goal: f64,
    /// Suivi : direction cible -> source de lumière à l'image précédente.
    pub light_dir: Option<DVec3>,
}

/// Orientation qui regarde vers `forward` avec `up_hint` pour haut de référence (remplacé si parallèle).
pub(crate) fn look_orientation(forward: DVec3, up_hint: DVec3) -> DQuat {
    CameraView::looking_along(UniversePos::ORIGIN, forward, up_hint, 1.0).orientation
}

/// Direction unitaire cible -> source de lumière la plus proche (étoile autre que la cible), si elle existe.
pub(crate) fn light_direction(target: &NavTarget, scene: &Scene<'_>) -> Option<DVec3> {
    scene
        .targets
        .iter()
        .filter(|t| t.is_light_source && t.id != target.id)
        .map(|t| (UniversePos::delta_m(target.position, t.position), t.id))
        .filter(|(v, _)| v.is_finite() && v.length() > 0.0)
        .min_by(|(a, ia), (b, ib)| a.length().total_cmp(&b.length()).then(ia.cmp(ib)))
        .map(|(v, _)| v.normalize())
}

/// Entre en orbite ou en suivi de `target` depuis `pose` : distance gardée dans `[ρ ; d_max]`, orientation tournée
/// vers la cible (haut précédent comme référence). `None` si la position n'est pas représentable.
pub(crate) fn enter_tracking(
    target: &NavTarget,
    pose: &Pose,
    follow: bool,
) -> Option<(Tracking, Pose)> {
    let rho = exclusion_radius_m(target);
    let rel = UniversePos::delta_m(target.position, pose.position);
    let d = rel.length();
    if !d.is_finite() {
        return None;
    }
    let dir = if d > UNDEFINED_DIRECTION_FRACTION * rho {
        rel / d
    } else {
        pose.orientation * DVec3::Z
    };
    // Frontière de la zone d'exclusion dans CETTE direction (aplati : plus basse au pôle qu'à l'équateur).
    let distance_m = d
        .max(radial_limit_m(target, dir))
        .min(max_zoom_distance_m(target));
    let offset_m = dir * distance_m;
    let position = target.position.try_add(offset_m).ok()?;
    let orientation = look_orientation(-dir, pose.orientation * DVec3::Y);
    let tracking = Tracking {
        target: target.id,
        follow,
        offset_m,
        log_distance_goal: distance_m.ln(),
        light_dir: None,
    };
    Some((
        tracking,
        Pose {
            position,
            orientation,
        },
    ))
}

/// Cible absente de l'image : navigation libre à la dernière pose, sans saut.
fn lost_target(pose: &Pose) -> Step {
    Step {
        pose: *pose,
        mode: ModeState::Free(FreeState::at_rest()),
        arrived: None,
    }
}

/// Consigne de zoom après la molette, bornée **avant** filtrage : `ln ρ ≤ consigne ≤ ln d_max`.
fn next_zoom_goal(goal: f64, scroll_notches: f64, target: &NavTarget) -> f64 {
    let lowest = min_radial_limit_m(target).ln();
    let highest = max_zoom_distance_m(target).ln();
    (goal - scroll_notches * ZOOM_STEP.ln())
        .max(lowest)
        .min(highest)
}

/// Ramène `offset` sur la frontière de la zone d'exclusion de `target` s'il la franchit, et relève la consigne `goal` au
/// moins à cette distance.
fn keep_outside_zone(offset: DVec3, goal: f64, target: &NavTarget) -> (DVec3, f64) {
    let d = offset.length();
    // Une sphère garde son comportement : sa borne est la consigne seule (la caméra peut y être ramenée par la borne extérieure).
    if !is_oblate(target) || !(d.is_finite() && d > 0.0) {
        return (offset, goal);
    }
    let limit = radial_limit_m(target, offset / d);
    (offset * (d.max(limit) / d), goal.max(limit.ln()))
}

/// Rapproche `ln |offset|` de la consigne par un filtre exponentiel en temps mural.
fn apply_zoom(offset: DVec3, goal: f64, dt_s: f64) -> DVec3 {
    let d = offset.length();
    let ln_d = d.ln();
    let gap = goal - ln_d;
    if gap.is_nan() || gap.abs() <= ZOOM_SNAP_LN {
        return offset;
    }
    let k = 1.0 - (-dt_s / ZOOM_TAU_S).exp();
    offset * ((ln_d + gap * k).exp() / d)
}

/// Rotation en inclinaison qui porte la direction unitaire `u` à l'inclinaison `elevation + delta`, bornée.
fn pitch_rotation(u: DVec3, delta_elevation_rad: f64, up_camera: DVec3) -> DQuat {
    let north = ECLIPTIC_NORTH_ICRF;
    let sin_el = u.dot(north).clamp(-1.0, 1.0);
    let elevation = sin_el.asin();
    let wanted = (elevation + delta_elevation_rad).clamp(-MAX_ELEVATION_RAD, MAX_ELEVATION_RAD);
    if delta_elevation_rad == 0.0 || wanted == elevation {
        return DQuat::IDENTITY;
    }
    let horizontal = u - north * sin_el;
    let horizontal_dir = if horizontal.length() > POLE_HORIZONTAL_EPS {
        horizontal.normalize()
    } else {
        let up_h = up_camera - north * up_camera.dot(north);
        up_h.try_normalize().unwrap_or(DVec3::X)
    };
    let to = horizontal_dir * wanted.cos() + north * wanted.sin();
    DQuat::from_rotation_arc(u, to)
}

/// Glisser bouton gauche : azimut autour du nord de l'écliptique, puis inclinaison bornée à ± 89°. `π` rad par
/// hauteur d'écran (le monde suit le pointeur). Décalage et orientation tournent ensemble.
fn apply_drag(offset: DVec3, orientation: DQuat, input: &SafeInput) -> (DVec3, DQuat) {
    let [dx, dy] = input.drag_px;
    if dx == 0.0 && dy == 0.0 {
        return (offset, orientation);
    }
    let height = input.height_px();
    let azimuth = DQuat::from_axis_angle(ECLIPTIC_NORTH_ICRF, -PI * dx / height);
    let turned = azimuth * offset;
    let up_camera = azimuth * (orientation * DVec3::Y);
    let pitch = pitch_rotation(turned.normalize(), PI * dy / height, up_camera);
    let q = (pitch * azimuth).normalize();
    (q * offset, (q * orientation).normalize())
}

/// Suivi : rotation d'arc minimal qui porte la direction cible -> lumière précédente sur la nouvelle.
fn follow_rotation(
    t: &Tracking,
    light: Option<DVec3>,
    offset: DVec3,
    orientation: DQuat,
) -> (DVec3, DQuat) {
    match (t.follow, t.light_dir, light) {
        (true, Some(prev), Some(new)) => {
            let q = if prev.dot(new) < -1.0 + OPPOSITE_DIRECTIONS_EPS {
                // Lumière opposée : l'arc de 180° est indéfini ; un demi-tour autour du nord de l'écliptique
                // garde la caméra du même côté de l'écliptique et la tête à l'endroit.
                DQuat::from_axis_angle(ECLIPTIC_NORTH_ICRF, PI)
            } else {
                DQuat::from_rotation_arc(prev, new)
            };
            (q * offset, (q * orientation).normalize())
        }
        _ => (offset, orientation),
    }
}

/// Roulis Q/E : tourne l'orientation autour de l'axe de visée (`-offset`), sans toucher au décalage. Droite =
/// rotation positive autour de l'axe de visée (la caméra tourne dans le sens horaire vu de derrière).
fn apply_roll(offset: DVec3, orientation: DQuat, input: &SafeInput, dt_s: f64) -> DQuat {
    let keys = &input.keys;
    let direction = f64::from(i8::from(keys.roll_right) - i8::from(keys.roll_left));
    let Some(forward) = (-offset).try_normalize() else {
        return orientation;
    };
    if direction == 0.0 {
        return orientation;
    }
    let roll = DQuat::from_axis_angle(forward, direction * ROLL_RATE_RAD_PER_S * dt_s);
    (roll * orientation).normalize()
}

/// Un pas d'orbite ou de suivi : molette -> consigne, glisser -> rotation, suivi -> rotation de la lumière, zoom
/// filtré, puis position recalculée depuis la cible de l'image. Erreur de position : pose et état gardés.
pub(crate) fn step_tracking(
    t: &Tracking,
    pose: &Pose,
    _fov_y_rad: f64,
    input: &SafeInput,
    scene: &Scene<'_>,
    dt_s: f64,
) -> Step {
    let Some(target) = scene.get(t.target) else {
        return lost_target(pose);
    };
    let goal = next_zoom_goal(t.log_distance_goal, input.scroll_notches, target);
    let (offset, orientation) = apply_drag(t.offset_m, pose.orientation, input);
    let light = t.follow.then(|| light_direction(target, scene)).flatten();
    let (offset, orientation) = follow_rotation(t, light, offset, orientation);
    let offset = apply_zoom(offset, goal, dt_s);
    // Hors de la zone d'exclusion dans la direction courante (frontière continue en latitude pour un corps aplati) ; la
    // consigne suit, pour que la molette ressorte tout de suite après un glissé vers l'équateur.
    let (offset, goal) = keep_outside_zone(offset, goal, target);
    let orientation = apply_roll(offset, orientation, input, dt_s);
    let next = Tracking {
        offset_m: offset,
        log_distance_goal: goal,
        light_dir: light,
        ..*t
    };
    match target.position.try_add(offset) {
        Ok(position) => Step {
            pose: Pose {
                position,
                orientation,
            },
            mode: ModeState::Tracking(next),
            arrived: None,
        },
        Err(_) => Step {
            pose: *pose,
            mode: ModeState::Tracking(*t),
            arrived: None,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OBLIQUITY_ARCSEC: f64 = 84_381.406;

    #[test]
    fn ecliptic_north_matches_the_obliquity() {
        let eps = OBLIQUITY_ARCSEC / 3600.0 * PI / 180.0;
        let expected = DVec3::new(0.0, -eps.sin(), eps.cos());
        assert!((ECLIPTIC_NORTH_ICRF - expected).length() < 1.0e-16);
        assert!((ECLIPTIC_NORTH_ICRF.length() - 1.0).abs() < 1.0e-15);
    }

    #[test]
    fn zoom_filter_converges_without_overshoot() {
        let offset = DVec3::new(1.0e7, 0.0, 0.0);
        let goal = (4.0e6_f64).ln();
        let mut current = offset;
        let mut previous = current.length();
        for _ in 0..200 {
            current = apply_zoom(current, goal, 1.0 / 60.0);
            assert!(current.length() <= previous && current.length() >= 4.0e6 * (1.0 - 1.0e-12));
            previous = current.length();
        }
        assert!((previous / 4.0e6 - 1.0).abs() < 1.0e-6);
        assert_eq!(apply_zoom(offset, offset.length().ln(), 0.016), offset);
    }

    #[test]
    fn a_position_error_keeps_the_pose_and_the_state() {
        // Cible hors plage : `valid_targets` l'écarte avant, donc la branche n'est atteinte que par ce montage.
        let target = NavTarget {
            id: ObjectId(1),
            position: UniversePos {
                cell: [i64::MAX - 1, 0, 0],
                offset_m: DVec3::ZERO,
            },
            radius_m: 1.0e6,
            min_altitude_m: 1.0e5,
            is_light_source: false,
            shape: None,
        };
        let t = Tracking {
            target: target.id,
            follow: false,
            offset_m: DVec3::new(5.0e13, 0.0, 0.0),
            log_distance_goal: 5.0e13_f64.ln(),
            light_dir: None,
        };
        let pose = Pose {
            position: UniversePos::ORIGIN,
            orientation: DQuat::IDENTITY,
        };
        let input = SafeInput::from(&crate::rig::NavInput {
            drag_px: [0.0; 2],
            pan_px: [0.0; 2],
            scroll: 0.0,
            keys: crate::rig::KeyState::default(),
            click_px: None,
            viewport_px: [1920, 1080],
            cancel: false,
        });
        let targets = [target];
        let scene = Scene { targets: &targets };
        let step = step_tracking(&t, &pose, 1.0, &input, &scene, 0.016);
        assert_eq!(step.pose, pose);
        assert!(matches!(step.mode, ModeState::Tracking(kept) if kept == t));
    }

    #[test]
    fn pitch_stops_at_the_limit_and_keeps_the_azimuth() {
        let u = DVec3::new(1.0, 0.0, 0.0);
        let q = pitch_rotation(u, 10.0, DVec3::Y);
        let v = q * u;
        let elevation = v.dot(ECLIPTIC_NORTH_ICRF).asin();
        assert!((elevation - MAX_ELEVATION_RAD).abs() < 1.0e-12);
        assert!(
            v.cross(ECLIPTIC_NORTH_ICRF)
                .dot(u.cross(ECLIPTIC_NORTH_ICRF))
                > 0.0
        );
        assert_eq!(pitch_rotation(u, 0.0, DVec3::Y), DQuat::IDENTITY);
    }
}
