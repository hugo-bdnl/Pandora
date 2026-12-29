//! Catégorie `test_mass` (lot P5a) : masse-test du système solaire (astéroïdes, comètes), sans gravité (EF-03).
//!
//! Aucune grandeur n'est REQUISE : le constructeur de production (`solar_build::test_mass_object`) crée ces objets sans
//! propriétés. Trois sont facultatives (masse, rayon, GM), aux bornes de [`crate::bounds`]. Une masse ajoutée plus tard (`modify-body`) n'est qu'une grandeur du magasin, au service des contacts
//! (lot P6), jamais des forces (ADR-0022, O4). L'identifiant est celui de `pandora_data::testmasses::TEST_MASS_CATEGORY`
//! (`content` ne dépend pas de `data` : l'égalité est un test de `world`).

use std::sync::OnceLock;

use pandora_events::visitor::VISITOR_PROPERTIES;
use pandora_model::{
    Category, CategoryId, DynamicsRole, MessageKey, Object, PropertyKey, PropertySpec, RenderHint,
    Unit, keys,
};

use crate::bounds::{GM_MAX_M3_PER_S2, MASS_MAX_KG, RADIUS_MAX_M};

/// Identifiant de la catégorie des masses-tests.
pub const TEST_MASS_ID: &str = "test_mass";

#[derive(Debug, Clone, Copy, Default)]
pub struct TestMass;

impl Category for TestMass {
    fn id(&self) -> CategoryId {
        CategoryId::new(TEST_MASS_ID)
    }

    fn label(&self) -> MessageKey {
        MessageKey::from_static("category-test-mass")
    }

    fn properties(&self) -> &[PropertySpec] {
        static SPECS: OnceLock<Vec<PropertySpec>> = OnceLock::new();
        SPECS.get_or_init(|| {
            let optional = |key: &str, unit, min_si, max_si| PropertySpec {
                key: PropertyKey::new(key),
                unit,
                required: false,
                editable: true,
                min_si,
                max_si,
            };
            let mut specs = vec![
                optional(keys::MASS, Unit::Kg, f64::MIN_POSITIVE, MASS_MAX_KG),
                optional(keys::RADIUS, Unit::M, f64::MIN_POSITIVE, RADIUS_MAX_M),
                optional(keys::GM, Unit::M3PerS2, 0.0, GM_MAX_M3_PER_S2),
            ];
            // Visiteur interstellaire réel (EF-38) : grandeurs publiées, jamais modifiables.
            specs.extend(VISITOR_PROPERTIES.iter().map(|&(key, unit)| PropertySpec {
                editable: false,
                ..optional(key, unit, f64::MIN, f64::MAX)
            }));
            specs
        })
    }

    fn dynamics_role(&self) -> DynamicsRole {
        DynamicsRole::TestMass
    }

    fn render_hint(&self, _object: &Object) -> RenderHint {
        RenderHint::Point
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_test_mass_requires_no_property_and_is_drawn_as_a_point() {
        let c = TestMass;
        assert_eq!(c.id(), CategoryId::new("test_mass"));
        assert_eq!(c.dynamics_role(), DynamicsRole::TestMass);
        let keys: Vec<_> = c.properties().iter().map(|p| p.key.0.as_str()).collect();
        assert_eq!(keys[..3], ["mass", "radius", "gm"]);
        assert_eq!(keys.len(), 3 + VISITOR_PROPERTIES.len());
        assert!(c.properties().iter().all(|p| !p.required));
        // Seules les trois premières sont modifiables : les grandeurs d'un visiteur réel sont publiées.
        assert!(
            c.properties()
                .iter()
                .enumerate()
                .all(|(i, p)| p.editable == (i < 3))
        );
    }
}
