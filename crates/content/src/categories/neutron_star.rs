//! Catégorie `neutron_star` (lot A4a d'E2.2a, EF-56 (3)) : reste d'une supernova. Ses grandeurs ne suivent pas les lois
//! des étoiles (`end_of_life::remnant`). Aucune texture, quel que soit son `horizons_id`.

use pandora_model::{
    Category, CategoryId, DynamicsRole, MessageKey, Object, PropertySpec, RenderHint,
};

/// Identifiant de la catégorie.
pub const NEUTRON_STAR_ID: &str = "neutron_star";

#[derive(Debug, Clone, Copy, Default)]
pub struct NeutronStar;

impl Category for NeutronStar {
    fn id(&self) -> CategoryId {
        CategoryId::new(NEUTRON_STAR_ID)
    }

    fn label(&self) -> MessageKey {
        MessageKey::from_static("category-neutron-star")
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
