//! Catégories livrées (ADR-0011) ; une ligne d'enregistrement par catégorie dans `builtin.rs` (chaîne P7, P5, P6).

pub mod asteroid;
pub mod dwarf_planet;
pub mod moon;
pub mod planet;
pub mod spawned;
pub mod star;
pub mod test_mass;

use std::sync::OnceLock;

use pandora_model::{Object, PropertyKey, PropertySpec, RenderHint, Unit, keys};

pub use asteroid::Asteroid;
pub use dwarf_planet::DwarfPlanet;
pub use moon::Moon;
pub use planet::Planet;
pub use spawned::Spawned;
pub use star::Star;
pub use test_mass::TestMass;

/// Grandeurs des catégories à corps massif (étoile, planète, lune, planète naine, astéroïde) : le GM est obligatoire (il
/// fait la gravité, EF-02), le rayon facultatif. Bornes de [`crate::bounds`] (lot P5b) : GM dans
/// `[G × 1 kg, 10²³]` m³/s² (un GM nul, donc une masse nulle, est refusé : decision O-1), rayon dans `]0, 10¹²]` m.
pub(crate) fn massive_specs() -> &'static [PropertySpec] {
    static SPECS: OnceLock<Vec<PropertySpec>> = OnceLock::new();
    SPECS.get_or_init(|| {
        vec![
            PropertySpec {
                key: PropertyKey::new(keys::GM),
                unit: Unit::M3PerS2,
                required: true,
                editable: true,
                min_si: crate::bounds::MASSIVE_GM_MIN_M3_PER_S2,
                max_si: crate::bounds::GM_MAX_M3_PER_S2,
            },
            PropertySpec {
                key: PropertyKey::new(keys::RADIUS),
                unit: Unit::M,
                required: false,
                editable: true,
                min_si: f64::MIN_POSITIVE,
                max_si: crate::bounds::RADIUS_MAX_M,
            },
        ]
    })
}

/// Sphère dont le matériau est le nom de l'objet en minuscules (clé de scène : `earth`, `sun`, `ceres`...).
pub(crate) fn sphere_named(object: &Object) -> RenderHint {
    RenderHint::Sphere {
        texture: Some(object.name.to_lowercase()),
    }
}

/// Déclare une catégorie à corps massif : identifiant, clé d'étiquette i18n.
macro_rules! massive_category {
    ($ty:ident, $id:literal, $label:literal) => {
        #[derive(Debug, Clone, Copy, Default)]
        pub struct $ty;

        impl pandora_model::Category for $ty {
            fn id(&self) -> pandora_model::CategoryId {
                pandora_model::CategoryId::new($id)
            }

            fn label(&self) -> pandora_model::MessageKey {
                pandora_model::MessageKey::from_static($label)
            }

            fn properties(&self) -> &[pandora_model::PropertySpec] {
                $crate::categories::massive_specs()
            }

            fn dynamics_role(&self) -> pandora_model::DynamicsRole {
                pandora_model::DynamicsRole::Massive
            }

            fn render_hint(&self, object: &pandora_model::Object) -> pandora_model::RenderHint {
                $crate::categories::sphere_named(object)
            }
        }
    };
}
pub(crate) use massive_category;

#[cfg(test)]
mod tests {
    use pandora_model::{Category, CategoryId, DynamicsRole, Object, Provenance};

    use super::*;

    fn named(name: &str) -> Object {
        Object {
            id: pandora_model::ObjectId(1),
            category: CategoryId::new("planet"),
            name: name.to_owned(),
            horizons_id: None,
            region: pandora_model::RegionId(0),
            provenance: Provenance::Created {
                event: pandora_model::EventId(0),
            },
            state_provenance: Provenance::Created {
                event: pandora_model::EventId(0),
            },
            properties: Default::default(),
        }
    }

    #[test]
    fn massive_categories_have_their_ids_the_role_and_the_gm_requirement() {
        let all: [(&dyn Category, &str); 5] = [
            (&Star, "star"),
            (&Planet, "planet"),
            (&Moon, "moon"),
            (&DwarfPlanet, "dwarf_planet"),
            (&Asteroid, "asteroid"),
        ];
        for (category, id) in all {
            assert_eq!(category.id(), CategoryId::new(id));
            assert_eq!(category.dynamics_role(), DynamicsRole::Massive);
            assert!(category.label().0.starts_with("category-"));
            let gm = category
                .properties()
                .iter()
                .find(|p| p.key.0 == keys::GM)
                .expect("GM déclaré");
            assert!(gm.required);
        }
    }

    #[test]
    fn massive_properties_share_the_bounds_of_the_event_checks() {
        use crate::bounds::{GM_MAX_M3_PER_S2, MASSIVE_GM_MIN_M3_PER_S2, RADIUS_MAX_M};
        let specs = massive_specs();
        let find = |k: &str| specs.iter().find(|p| p.key.0 == k).expect("grandeur");
        assert_eq!(find(keys::GM).min_si, MASSIVE_GM_MIN_M3_PER_S2);
        assert_eq!(find(keys::GM).max_si, GM_MAX_M3_PER_S2);
        assert!(find(keys::GM).min_si > 0.0, "GM nul refusé");
        assert_eq!(find(keys::RADIUS).min_si, f64::MIN_POSITIVE);
        assert_eq!(find(keys::RADIUS).max_si, RADIUS_MAX_M);
    }

    #[test]
    fn a_massive_sphere_is_keyed_by_its_lowercase_name() {
        assert_eq!(
            Planet.render_hint(&named("Earth")),
            RenderHint::Sphere {
                texture: Some("earth".into())
            }
        );
    }
}
