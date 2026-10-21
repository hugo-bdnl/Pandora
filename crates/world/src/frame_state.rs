//! Seule sortie vers `app` et le rendu ; constructible hors de `World` (lab, ADR-0017). Contrat figé en L0.

use pandora_coords::UniversePos;
use pandora_model::{CategoryId, Fidelity, ObjectId, RegionId, RenderHint};

#[derive(Debug, Clone, PartialEq)]
pub struct ObjectSample {
    pub id: ObjectId,
    pub position: UniversePos,
    pub radius_m: f64,
    pub orientation: glam::DQuat,
    pub category: CategoryId,
    pub horizons_id: Option<String>,
    pub hint: RenderHint,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FrameState {
    pub t_tdb_s: f64,
    pub objects: Vec<ObjectSample>,
    pub test_mass_positions: Vec<UniversePos>,
    pub fidelity_by_region: Vec<(RegionId, Fidelity)>,
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
