//! Passage du suivi d'un astre absorbé à son survivant (CA-208) : la caméra garde sa place **dans le repère du
//! survivant**, puis s'en éloigne (ou s'en approche) le long du même rayon jusqu'à la distance d'arrivée d'un vol, où il
//! se voit en entier. La distance est interpolée en logarithme et le regard tourne progressivement : ni saut, ni bascule.
//! Le trajet est radial : il ne traverse pas le survivant.

use glam::{DQuat, DVec3};
use pandora_coords::UniversePos;
use pandora_model::ObjectId;

use crate::fly_to::arrival_distance_m;
use crate::free::FreeState;
use crate::input::SafeInput;
use crate::orbit::{enter_tracking, look_orientation};
use crate::rig::{CameraRig, ModeState, Pose, Scene, Step};
use crate::zoom_pan::smootherstep;

/// Durée du passage, secondes murales.
const DURATION_S: f64 = 2.5;
/// Le regard a fini de se tourner vers le survivant à cette fraction du passage.
const TURN_SHARE: f64 = 0.6;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Handover {
    pub target: ObjectId,
    /// Vrai : se termine en suivi ; faux : en orbite (le mode quitté).
    follow: bool,
    /// Direction survivant -> caméra (unitaire) et distances de départ et d'arrivée (m).
    back: DVec3,
    from_m: f64,
    to_m: f64,
    from_orientation: DQuat,
    elapsed_s: f64,
}

impl CameraRig {
    /// L'astre `lost` que la caméra suit (ou rejoint) a été absorbé par `survivor` : le suivi lui passe. Rig inchangé si
    /// la caméra ne visait pas `lost`, ou si `survivor` n'est pas dans l'image.
    pub fn hand_over(
        &self,
        lost: ObjectId,
        survivor: ObjectId,
        targets: &[crate::rig::NavTarget],
    ) -> Self {
        let follow = match &self.mode {
            ModeState::Tracking(t) if t.target == lost => t.follow,
            ModeState::Flight(f) if f.target == lost => true,
            ModeState::Handover(h) if h.target == lost => h.follow,
            _ => return self.clone(),
        };
        let Some(target) = targets.iter().find(|t| t.id == survivor) else {
            return self.clone();
        };
        // La place de la caméra à côté du survivant à l'image qu'elle montre (la sienne), portée à l'image courante.
        let seen = self
            .previous_positions
            .iter()
            .find(|(id, _)| *id == survivor)
            .map_or(target.position, |(_, position)| *position);
        let offset = UniversePos::delta_m(seen, self.pose.position);
        let distance = offset.length();
        let Some(back) = offset.try_normalize().filter(|_| distance.is_finite()) else {
            return self.clone();
        };
        Self {
            mode: ModeState::Handover(Handover {
                target: survivor,
                follow,
                back,
                from_m: distance.max(target.radius_m),
                to_m: arrival_distance_m(target, self.fov_y_rad),
                from_orientation: self.pose.orientation,
                elapsed_s: 0.0,
            }),
            last_target: Some(survivor),
            ..self.clone()
        }
    }
}

/// Un pas du passage. Toute action de l'utilisateur l'interrompt (libre), comme un vol.
pub(crate) fn step_handover(
    h: &Handover,
    pose: &Pose,
    input: &SafeInput,
    scene: &Scene<'_>,
    dt_s: f64,
) -> Step {
    let free = |pose: Pose| Step {
        pose,
        mode: ModeState::Free(FreeState::at_rest()),
        arrived: None,
    };
    let Some(target) = scene.get(h.target) else {
        return free(*pose);
    };
    if input.is_user_action() {
        return free(*pose);
    }
    let elapsed_s = h.elapsed_s + dt_s;
    let share = elapsed_s / DURATION_S;
    let s = smootherstep(share);
    let distance = (h.from_m.ln() * (1.0 - s) + h.to_m.ln() * s).exp();
    let Ok(position) = target.position.try_add(h.back * distance) else {
        return free(*pose);
    };
    let aimed = look_orientation(-h.back, h.from_orientation * DVec3::Y);
    let orientation = h
        .from_orientation
        .slerp(aimed, smootherstep(share / TURN_SHARE));
    let pose = Pose {
        position,
        orientation,
    };
    if share < 1.0 {
        return Step {
            pose,
            mode: ModeState::Handover(Handover {
                elapsed_s,
                ..h.clone()
            }),
            arrived: None,
        };
    }
    match enter_tracking(target, &pose, h.follow) {
        Some((tracking, pose)) => Step {
            pose,
            mode: ModeState::Tracking(tracking),
            arrived: Some(target.id),
        },
        None => free(pose),
    }
}
