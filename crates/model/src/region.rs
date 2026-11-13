//! Régions et niveaux de fidélité (ADR-0013), lot P7.

use serde::{Deserialize, Serialize};

use crate::ids::{ObjectId, RegionId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fidelity {
    NBody,
    Analytic,
    Frozen,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Region {
    pub id: RegionId,
    pub name: String,
    pub origin: pandora_coords::UniversePos,
    pub fidelity: Fidelity,
    pub primary: Option<ObjectId>,
}

impl Region {
    /// Position universelle d'une position du repère local de la région (ADR-0013 : `origin.try_add(local)`).
    /// Erreur si la position locale n'est pas finie ou sort de la plage des cellules.
    pub fn universe_position(
        &self,
        local_m: [f64; 3],
    ) -> Result<pandora_coords::UniversePos, pandora_coords::PositionError> {
        self.origin
            .try_add(pandora_coords::glam::DVec3::from_array(local_m))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fidelity_levels_are_distinct() {
        assert_ne!(Fidelity::NBody, Fidelity::Analytic);
        assert_ne!(Fidelity::Analytic, Fidelity::Frozen);
    }
}
