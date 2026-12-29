//! Catégorie `black_hole` (lot A4a d'E2.2a, EF-56 (3)) : reste d'une supernova. Température et luminosité nulles : aucune
//! émission, même pour le Soleil. Aucune texture.

use std::sync::OnceLock;

use pandora_model::{
    Category, CategoryId, DynamicsRole, MessageKey, Object, PropertySpec, RenderHint, keys,
};

/// Identifiant de la catégorie.
pub const BLACK_HOLE_ID: &str = "black_hole";

#[derive(Debug, Clone, Copy, Default)]
pub struct BlackHole;

/// Les grandeurs d'un corps massif, température et luminosité pouvant être nulles.
fn specs() -> &'static [PropertySpec] {
    static SPECS: OnceLock<Vec<PropertySpec>> = OnceLock::new();
    SPECS.get_or_init(|| {
        let mut specs = super::massive_specs().to_vec();
        for spec in &mut specs {
            if spec.key.0 == keys::LUMINOSITY || spec.key.0 == keys::EFFECTIVE_TEMPERATURE {
                spec.min_si = 0.0;
                spec.editable = false;
            }
        }
        specs
    })
}

impl Category for BlackHole {
    fn id(&self) -> CategoryId {
        CategoryId::new(BLACK_HOLE_ID)
    }

    fn label(&self) -> MessageKey {
        MessageKey::from_static("category-black-hole")
    }

    fn properties(&self) -> &[PropertySpec] {
        specs()
    }

    fn dynamics_role(&self) -> DynamicsRole {
        DynamicsRole::Massive
    }

    fn render_hint(&self, _object: &Object) -> RenderHint {
        RenderHint::Sphere { texture: None }
    }
}
