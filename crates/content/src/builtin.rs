//! Seul endroit où l'on enregistre : une ligne par catégorie / type d'événement (lots P7, P5, P6 en chaîne).

use std::sync::Arc;

use pandora_events::{EventError, EventRegistry, Registries};
use pandora_model::CategoryRegistry;

use crate::categories::{Asteroid, DwarfPlanet, Moon, Planet, Star, TestMass};
use crate::events::{ModifyBody, RemoveBody, SetFidelity};

/// Registres livrés.
///
/// Catégories : celles du système solaire de `data/bodies/` (étoile, planète, lune, planète naine, astéroïde) et la
/// masse-test. `Spawned` (apparition, lot P6) n'est pas encore enregistrée. Événements : `modify-body` et `remove-body`
/// (lots P5a à P5c) et `set-fidelity` (lot P5d) ; `impact` et `spawn-body` restent à venir (lot P6).
///
/// # Errors
/// Un doublon d'identifiant (jamais, par construction).
pub fn builtin() -> Result<Registries, EventError> {
    let categories = CategoryRegistry::new()
        .register(Arc::new(Star))
        .and_then(|r| r.register(Arc::new(Planet)))
        .and_then(|r| r.register(Arc::new(Moon)))
        .and_then(|r| r.register(Arc::new(DwarfPlanet)))
        .and_then(|r| r.register(Arc::new(Asteroid)))
        .and_then(|r| r.register(Arc::new(TestMass)))
        .map_err(EventError::Model)?;
    let events = EventRegistry::new()
        .register(Arc::new(ModifyBody))?
        .register(Arc::new(RemoveBody))?
        .register(Arc::new(SetFidelity))?;
    Ok(Registries { categories, events })
}

#[cfg(test)]
mod tests {
    use pandora_events::EventKind;
    use pandora_model::{CategoryId, DynamicsRole};

    use super::*;

    #[test]
    fn the_builtin_registries_hold_the_solar_categories_and_the_test_mass_events() {
        let r = builtin().expect("registres");
        let roles: Vec<(String, DynamicsRole)> = r
            .categories
            .iter()
            .map(|c| (c.id().0, c.dynamics_role()))
            .collect();
        assert_eq!(roles.len(), 6);
        assert!(roles.contains(&("test_mass".to_owned(), DynamicsRole::TestMass)));
        assert!(roles.contains(&("star".to_owned(), DynamicsRole::Massive)));
        assert!(r.categories.get(&CategoryId::new("spawned")).is_none());
        for kind in ["modify-body", "remove-body", "set-fidelity"] {
            assert!(
                r.events.get(&EventKind(kind.to_owned())).is_some(),
                "{kind}"
            );
        }
        assert_eq!(r.events.kinds().count(), 3);
    }
}
