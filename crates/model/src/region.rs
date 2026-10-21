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
pub struct Region {
    pub id: RegionId,
    pub name: String,
    pub origin: pandora_coords::UniversePos,
    pub fidelity: Fidelity,
    pub primary: Option<ObjectId>,
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
