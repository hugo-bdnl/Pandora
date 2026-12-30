//! Catégories livrées (ADR-0011) ; une ligne d'enregistrement par catégorie dans `builtin.rs` (chaîne P7, P5, P6).

pub mod appearance;
pub mod asteroid;
pub mod black_hole;
pub mod debris_cluster;
pub mod dwarf_planet;
pub mod moon;
pub mod neutron_star;
pub mod planet;
pub mod star;
pub mod test_mass;

use std::sync::OnceLock;

use pandora_model::{Object, PropertyKey, PropertySpec, RenderHint, Unit, keys};

pub use asteroid::Asteroid;
pub use black_hole::BlackHole;
pub use debris_cluster::DebrisCluster;
pub use dwarf_planet::DwarfPlanet;
pub use moon::Moon;
pub use neutron_star::NeutronStar;
pub use planet::Planet;
pub use star::Star;
pub use test_mass::TestMass;

/// Reste d'une supernova : étoile à neutrons ou trou noir.
pub fn is_remnant(category: &pandora_model::CategoryId) -> bool {
    category.0 == neutron_star::NEUTRON_STAR_ID || category.0 == black_hole::BLACK_HOLE_ID
}

/// Étoile ou reste : ce à quoi les planètes sont liées (rapport de système).
pub fn is_stellar(category: &pandora_model::CategoryId) -> bool {
    category.0 == star::STAR_ID || is_remnant(category)
}

/// Grandeurs des catégories à corps massif (étoile, planète, lune, planète naine, astéroïde) : le GM est obligatoire (il
/// fait la gravité, EF-02), tout le reste est facultatif (un objet d'E1.2 reste valide). Bornes de [`crate::bounds`] : GM
/// dans `[G × 1 kg, 10²³]` m³/s² (un GM nul, donc une masse nulle, est refusé : decision O-1), rayon dans `]0, 10¹²]` m ;
/// grandeurs de la liste fermée d'ADR-0032 point 1 : voir `bounds`.
pub(crate) fn massive_specs() -> &'static [PropertySpec] {
    static SPECS: OnceLock<Vec<PropertySpec>> = OnceLock::new();
    SPECS.get_or_init(build_massive_specs)
}

fn build_massive_specs() -> Vec<PropertySpec> {
    use crate::bounds::*;
    let spec = |key: &str, unit, min_si, max_si| PropertySpec {
        key: PropertyKey::new(key),
        unit,
        required: false,
        editable: true,
        min_si,
        max_si,
    };
    let gm = PropertySpec {
        required: true,
        ..spec(
            keys::GM,
            Unit::M3PerS2,
            MASSIVE_GM_MIN_M3_PER_S2,
            GM_MAX_M3_PER_S2,
        )
    };
    let positive = |key, unit| spec(key, unit, f64::MIN_POSITIVE, f64::MAX);
    let fraction = |key| spec(key, Unit::Dimensionless, 0.0, 1.0);
    let angle = |key, min_si, max_si| spec(key, Unit::Rad, min_si, max_si);
    vec![
        gm,
        spec(keys::RADIUS, Unit::M, f64::MIN_POSITIVE, RADIUS_MAX_M),
        positive(keys::LUMINOSITY, Unit::W),
        positive(keys::EFFECTIVE_TEMPERATURE, Unit::K),
        fraction(keys::BOND_ALBEDO),
        fraction(keys::ICE_FRACTION),
        fraction(keys::GAS_FRACTION),
        spec(
            keys::ROTATION_PERIOD,
            Unit::S,
            ROTATION_PERIOD_MIN_S,
            f64::MAX,
        ),
        angle(keys::OBLIQUITY, 0.0, OBLIQUITY_MAX_RAD),
        angle(keys::POLE_RIGHT_ASCENSION, 0.0, FULL_TURN_RAD),
        angle(
            keys::POLE_DECLINATION,
            -POLE_DECLINATION_MAX_RAD,
            POLE_DECLINATION_MAX_RAD,
        ),
        angle(keys::PRIME_MERIDIAN_J2000, 0.0, FULL_TURN_RAD),
        // Surface générée : écrite à la création, jamais modifiée.
        PropertySpec {
            editable: false,
            ..spec(keys::SURFACE, Unit::K, 0.0, f64::MAX)
        },
    ]
}

/// Sphère d'un corps massif : la texture d'un corps réel vient de son `horizons_id`, jamais de son nom (ADR-0032
/// point 4). Sans `horizons_id` (corps créé) : aucune texture.
pub(crate) fn sphere_of(object: &Object) -> RenderHint {
    if let Some(hint) = crate::creator::surface::surface_hint(object) {
        return hint;
    }
    RenderHint::Sphere {
        texture: object
            .horizons_id
            .as_deref()
            .and_then(appearance::texture_key)
            .map(str::to_owned),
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
                $crate::categories::sphere_of(object)
            }
        }
    };
}
pub(crate) use massive_category;

#[cfg(test)]
mod tests {
    use pandora_model::{Category, CategoryId, DynamicsRole, ModelError, Object, Provenance};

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
    fn a_massive_sphere_is_keyed_by_its_horizons_id_never_by_its_name() {
        assert_eq!(
            Planet.render_hint(&named("Earth")),
            RenderHint::Sphere { texture: None }
        );
        let real = Object {
            horizons_id: Some("399".to_owned()),
            ..named("Renamed")
        };
        assert_eq!(
            Planet.render_hint(&real),
            RenderHint::Sphere {
                texture: Some("earth".into())
            }
        );
    }

    /// Un astre réel rompu ou explosé garde son `horizons_id` : il ne doit pas garder sa texture.
    #[test]
    fn debris_and_remnants_never_keep_the_texture_of_the_real_body() {
        let real = Object {
            horizons_id: Some("399".to_owned()),
            ..named("Earth")
        };
        let all: [(&dyn Category, &str); 3] = [
            (&DebrisCluster, "category-debris-cluster"),
            (&NeutronStar, "category-neutron-star"),
            (&BlackHole, "category-black-hole"),
        ];
        for (category, label) in all {
            assert_eq!(category.label().0, label);
            assert_eq!(category.dynamics_role(), DynamicsRole::Massive);
            assert_eq!(
                category.render_hint(&real),
                RenderHint::Sphere { texture: None },
                "{label}"
            );
        }
    }

    /// Un trou noir n'émet rien : température et luminosité peuvent être nulles, et ne se modifient pas.
    #[test]
    fn only_a_black_hole_may_have_no_temperature_and_no_luminosity() {
        for key in [keys::LUMINOSITY, keys::EFFECTIVE_TEMPERATURE] {
            let find = |c: &dyn Category| {
                let spec = c.properties().iter().find(|p| p.key.0 == key);
                spec.map(|p| (p.min_si, p.editable)).expect("grandeur")
            };
            assert_eq!(find(&BlackHole), (0.0, false), "{key}");
            for other in [&NeutronStar as &dyn Category, &DebrisCluster] {
                assert!(find(other).0 > 0.0, "{key}");
            }
        }
    }

    fn with(values: &[(&str, f64, Unit)]) -> Object {
        let mut object = named("p");
        let provenance = object.provenance.clone();
        for (key, value_si, unit) in [(keys::GM, 4.0e14, Unit::M3PerS2)].iter().chain(values) {
            let quantity = pandora_model::Quantity {
                value_si: *value_si,
                unit: *unit,
                provenance: provenance.clone(),
            };
            object.properties.insert(PropertyKey::new(key), quantity);
        }
        object
    }

    #[test]
    fn an_e12_object_without_the_e21_quantities_is_valid() {
        assert_eq!(Planet.validate(&with(&[])), Ok(()));
    }

    #[test]
    fn the_e21_quantities_are_accepted_at_their_bounds_and_refused_beyond() {
        use std::f64::consts::{FRAC_PI_2, PI, TAU};
        const D: Unit = Unit::Dimensionless;
        let accepted: [(&str, f64, Unit); 17] = [
            (keys::BOND_ALBEDO, 0.0, D),
            (keys::BOND_ALBEDO, 1.0, D),
            (keys::ICE_FRACTION, 1.0, D),
            (keys::GAS_FRACTION, 1.0, D),
            (keys::ROTATION_PERIOD, 1.0, Unit::S),
            (keys::OBLIQUITY, 0.0, Unit::Rad),
            (keys::OBLIQUITY, PI, Unit::Rad),
            (keys::POLE_RIGHT_ASCENSION, 0.0, Unit::Rad),
            (keys::POLE_RIGHT_ASCENSION, TAU, Unit::Rad),
            (keys::POLE_DECLINATION, -FRAC_PI_2, Unit::Rad),
            (keys::POLE_DECLINATION, FRAC_PI_2, Unit::Rad),
            (keys::PRIME_MERIDIAN_J2000, 0.0, Unit::Rad),
            (keys::PRIME_MERIDIAN_J2000, TAU, Unit::Rad),
            (keys::LUMINOSITY, 1.0e-30, Unit::W),
            (keys::EFFECTIVE_TEMPERATURE, 3000.0, Unit::K),
            (keys::RADIUS, 6.0e6, Unit::M),
            (keys::ROTATION_PERIOD, 1.0e9, Unit::S),
        ];
        for value in accepted {
            assert_eq!(Planet.validate(&with(&[value])), Ok(()), "{value:?}");
        }
        for value in [
            (keys::BOND_ALBEDO, -0.01, D),
            (keys::BOND_ALBEDO, 1.01, D),
            (keys::ICE_FRACTION, -0.01, D),
            (keys::GAS_FRACTION, 1.01, D),
            (keys::ROTATION_PERIOD, 0.0, Unit::S),
            (keys::ROTATION_PERIOD, 0.999, Unit::S),
            (keys::OBLIQUITY, -0.01, Unit::Rad),
            (keys::OBLIQUITY, 3.15, Unit::Rad),
            (keys::POLE_RIGHT_ASCENSION, -0.01, Unit::Rad),
            (keys::POLE_DECLINATION, 1.58, Unit::Rad),
            (keys::PRIME_MERIDIAN_J2000, 6.29, Unit::Rad),
            (keys::EFFECTIVE_TEMPERATURE, 0.0, Unit::K),
        ] {
            assert!(
                matches!(
                    Planet.validate(&with(&[value])),
                    Err(ModelError::OutOfRange { .. })
                ),
                "{value:?}"
            );
        }
        assert!(matches!(
            Planet.validate(&with(&[(keys::OBLIQUITY, 0.1, D)])),
            Err(ModelError::UnitMismatch(_))
        ));
    }

    fn fraction(value_si: f64) -> pandora_model::Quantity {
        pandora_model::Quantity {
            value_si,
            unit: Unit::Dimensionless,
            provenance: named("p").provenance,
        }
    }

    /// Passer de glace 0,9 / gaz 0 à glace 0 / gaz 0,95 : les états intermédiaires d'un événement ne sont pas contrôlés,
    /// l'ordre des écritures est indifférent.
    #[test]
    fn the_two_fractions_can_be_rewritten_in_either_order() {
        const D: Unit = Unit::Dimensionless;
        let categories = crate::builtin().expect("registres").categories;
        let start = with(&[(keys::ICE_FRACTION, 0.9, D), (keys::GAS_FRACTION, 0.0, D)]);
        let id = start.id;
        let store = pandora_model::ObjectStore::empty()
            .with_object(start, &categories)
            .expect("objet");
        let ice = (keys::ICE_FRACTION, 0.0);
        let gas = (keys::GAS_FRACTION, 0.95);
        for order in [[ice, gas], [gas, ice]] {
            let mut next = store.clone();
            for (key, value) in order {
                next = next
                    .with_property(id, PropertyKey::new(key), fraction(value), &categories)
                    .unwrap_or_else(|e| panic!("{order:?} : {e:?}"));
            }
            let object = next.get(id).expect("objet");
            assert_eq!(pandora_model::Composition::check_object(object), Ok(()));
        }
    }

    /// L'état final d'un événement et un objet entier (ajout, chargement) sont contrôlés, à quelques ulp près.
    #[test]
    fn a_whole_object_whose_fractions_exceed_one_is_refused() {
        const D: Unit = Unit::Dimensionless;
        let categories = crate::builtin().expect("registres").categories;
        let add = |ice, gas| {
            let object = with(&[(keys::ICE_FRACTION, ice, D), (keys::GAS_FRACTION, gas, D)]);
            pandora_model::ObjectStore::empty().with_object(object, &categories)
        };
        assert!(matches!(add(0.6, 0.5), Err(ModelError::OutOfRange { .. })));
        assert!(matches!(
            add(0.5, 0.5 + 1.0e-12),
            Err(ModelError::OutOfRange { .. })
        ));
        // 0,71 % de glace et 99,29 % de gaz font 1,0000000000000002 : saisie légitime, sans roche négative.
        let (ice, gas) = (0.71 / 100.0, 99.29 / 100.0);
        assert!(ice + gas > 1.0);
        assert!(add(ice, gas).is_ok());
        let composition = pandora_model::Composition::new(ice, gas).expect("composition");
        assert_eq!(composition.rock_fraction(), 0.0);
    }

    /// `atan2` rend ]-pi ; pi] : l'ascension droite du cas sans inclinaison (CRA § 5) vaut -90 degrés, refusée telle quelle,
    /// acceptée une fois ramenée dans [0 ; 2 pi[.
    #[test]
    fn a_right_ascension_from_atan2_is_normalised_before_it_is_stored() {
        use std::f64::consts::{FRAC_PI_2, PI};
        let raw = -FRAC_PI_2;
        let key = |v| with(&[(keys::POLE_RIGHT_ASCENSION, v, Unit::Rad)]);
        assert!(Planet.validate(&key(raw)).is_err());
        let stored = pandora_sim::kepler::wrap_two_pi(raw);
        assert_eq!(stored, PI + FRAC_PI_2);
        assert_eq!(Planet.validate(&key(stored)), Ok(()));
    }
}
