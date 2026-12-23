//! Seule sortie vers `app` et le rendu ; constructible hors de `World` (lab, ADR-0017). Contrat figé en L0.

use pandora_coords::UniversePos;
use pandora_model::{CategoryId, Emission, Fidelity, ObjectId, RegionId, RenderHint, UniformTint};

#[derive(Debug, Clone, PartialEq)]
pub struct ObjectSample {
    pub id: ObjectId,
    pub position: UniversePos,
    pub radius_m: f64,
    pub orientation: glam::DQuat,
    pub category: CategoryId,
    pub horizons_id: Option<String>,
    pub hint: RenderHint,
    /// Ce que le corps émet à `t_tdb_s` (ADR-0031) ; `None` : il n'éclaire pas. Ni le nom ni la catégorie n'y changent rien.
    pub emission: Option<Emission>,
    /// Teinte unie d'un corps créé qui a une composition et un albédo de Bond (ADR-0032 point 4) ; `None` sinon.
    pub tint: Option<UniformTint>,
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
