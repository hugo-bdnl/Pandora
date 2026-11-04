//! Vecteur d'état et état sélectionné (lot P7).

use serde::{Deserialize, Serialize};

use crate::ids::ModelId;
use crate::provenance::Provenance;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct StateVector {
    pub position_m: [f64; 3],
    pub velocity_m_per_s: [f64; 3],
}

/// EF-10 : panneau de l'objet sélectionné (produit par `world`).
#[derive(Debug, Clone, PartialEq)]
pub struct SelectedState {
    pub position: pandora_coords::UniversePos,
    pub heliocentric: StateVector,
    pub distance_to_sun_m: f64,
    /// = `object.state_provenance` (état à l'ancre).
    pub provenance: Provenance,
    /// Instant TDB (s) de l'ancre de l'état : nœud de la grille Horizons des corps massifs (`grid_epoch_tdb_s`),
    /// jamais T0 (ADR-0020). L'époque E d'un état dérivé est dans `provenance`.
    pub state_anchor_tdb_s: f64,
    /// Modèle de propagation de la région (badge « dérivé »).
    pub model: ModelId,
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
