//! Mode libre (lot U1b ; bouchon posé par U1a : l'état est rendu inchangé).

use crate::input::SafeInput;
use crate::rig::{ModeState, Pose, Scene, Step};

/// État du mode libre : l'avance restante demandée à la molette.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct FreeState {
    #[allow(dead_code)] // lu par U1b (step_free) ; l'attribut est à retirer à ce moment
    pub travel_goal_m: f64,
}

impl FreeState {
    /// Libre, au repos : aucune avance en cours.
    pub(crate) fn at_rest() -> Self {
        Self { travel_goal_m: 0.0 }
    }
}

/// Un pas du mode libre (rotation, déplacement latéral, clavier, avance à la molette, non-traversée) : U1b.
/// Bouchon : pose et état inchangés.
pub(crate) fn step_free(
    f: &FreeState,
    pose: &Pose,
    _input: &SafeInput,
    _scene: &Scene<'_>,
    _dt_s: f64,
) -> Step {
    Step {
        pose: *pose,
        mode: ModeState::Free(*f),
        arrived: None,
    }
}
