//! Catégorie `debris_cluster` (lot A3a d'E2.2a, EF-65 (4)) : amas de débris, point massif qui remplace une planète ou
//! une lune rompue. Sa dispersion n'est pas calculée. Aucune texture, quel que soit son `horizons_id`.

use pandora_model::{
    Category, CategoryId, DynamicsRole, MessageKey, Object, PropertySpec, RenderHint,
};

/// Identifiant de la catégorie.
pub const DEBRIS_CLUSTER_ID: &str = "debris_cluster";

#[derive(Debug, Clone, Copy, Default)]
pub struct DebrisCluster;

impl Category for DebrisCluster {
    fn id(&self) -> CategoryId {
        CategoryId::new(DEBRIS_CLUSTER_ID)
    }

    fn label(&self) -> MessageKey {
        MessageKey::from_static("category-debris-cluster")
    }

    fn properties(&self) -> &[PropertySpec] {
        super::massive_specs()
    }

    fn dynamics_role(&self) -> DynamicsRole {
        DynamicsRole::Massive
    }

    fn render_hint(&self, _object: &Object) -> RenderHint {
        RenderHint::Sphere { texture: None }
    }
}
