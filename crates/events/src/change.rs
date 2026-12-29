//! Primitives fermées appliquées par le noyau ; tout type d'événement s'y ramène (ENF-09), lot P5.

use pandora_model::{
    CategoryId, Fidelity, Object, ObjectId, PropertyKey, Quantity, Region, RegionId, StateVector,
};

use crate::report::Report;

/// Régions créées au plus dans une partie (ADR-0030 point 2).
pub const MAX_CREATED_REGIONS: usize = 4;

#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    /// Crée une région (ADR-0030 point 1) : suivie, dans le même événement, de l'`AddObject` de son primaire. Jamais de
    /// région vide.
    AddRegion {
        region: Region,
    },
    AddObject {
        object: Object,
        state: Option<StateVector>,
    },
    RemoveObject {
        id: ObjectId,
    },
    SetProperty {
        id: ObjectId,
        key: PropertyKey,
        quantity: Quantity,
    },
    /// Le noyau écrit aussi `state_provenance = Modified { event, Original::State à t_e }`.
    SetState {
        id: ObjectId,
        state: StateVector,
    },
    /// La vitesse de l'objet augmente de `velocity_change_m_per_s` ; sa position ne change pas. L'addition porte sur
    /// l'état exact de la coupe à `t_e` (impulsion d'un reste). Même provenance écrite que [`Change::SetState`].
    Kick {
        id: ObjectId,
        velocity_change_m_per_s: [f64; 3],
    },
    /// L'objet change de catégorie et devient un point massif sans aplatissement (amas de débris, EF-65) : même
    /// identifiant, mêmes grandeurs (un changement de GM, de rayon ou d'état est écrit à part).
    SetCategory {
        id: ObjectId,
        category: CategoryId,
    },
    SetFidelity {
        region: RegionId,
        level: Fidelity,
    },
    /// Avance longue (ADR-0033 § 3) : jusqu'à `until_tdb_s`, les astéroïdes du catalogue liés au primaire de `region` ne sont
    /// pas suivis et, sauf `follow_moons`, ses systèmes de lunes intacts restent figés.
    Suspend {
        region: RegionId,
        until_tdb_s: f64,
        follow_moons: bool,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct EventOutcome {
    pub changes: Vec<Change>,
    pub report: Option<Report>,
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
