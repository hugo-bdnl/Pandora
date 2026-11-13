//! Vol vers une cible (lot U1c ; bouchon posé par U1a : aucun vol n'est jamais démarré).

use pandora_model::ObjectId;

use crate::input::SafeInput;
use crate::rig::{CameraRig, ModeState, Pose, Scene, Step};

/// État d'un vol en cours. U1c ajoute ses champs ; `target` est lu par `CameraRig::mode`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Flight {
    pub target: ObjectId,
}

impl Flight {
    /// Vol fictif vers `target`, pour les tests de `rig.rs` (que U1c ne modifie pas) : U1c le garde à jour.
    #[cfg(test)]
    pub(crate) fn test_stub(target: ObjectId) -> Self {
        Self { target }
    }
}

/// Démarre un vol de `from` (mode et pose courants, demande déjà retirée) vers `target` : U1c.
/// Bouchon : `None` (demande abandonnée, mode inchangé).
pub(crate) fn start_flight(
    _target: ObjectId,
    _from: &CameraRig,
    _scene: &Scene<'_>,
) -> Option<Flight> {
    None
}

/// Un pas du vol : U1c. Bouchon : pose et état inchangés.
pub(crate) fn step_flight(
    f: &Flight,
    pose: &Pose,
    _fov_y_rad: f64,
    _input: &SafeInput,
    _scene: &Scene<'_>,
    _dt_s: f64,
) -> Step {
    Step {
        pose: *pose,
        mode: ModeState::Flight(f.clone()),
        arrived: None,
    }
}
