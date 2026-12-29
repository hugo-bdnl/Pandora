//! Seul endroit où l'on enregistre : une ligne par catégorie / type d'événement (lots P7, P5, P6 en chaîne).

use std::sync::Arc;

use pandora_events::{EventError, EventRegistry, Registries};
use pandora_model::CategoryRegistry;

use crate::categories::{
    Asteroid, BlackHole, DebrisCluster, DwarfPlanet, Moon, NeutronStar, Planet, Star, TestMass,
};
use crate::events::{
    CreateBody, CreateSystem, Disruption, Impact, LongAdvance, ModifyBody, RemoveBody, SetFidelity,
    SpawnBody, Supernova, TidalRules, TidalWarning,
};

/// Registres livrés.
///
/// Catégories : celles du système solaire de `data/bodies/` (étoile, planète, lune, planète naine, astéroïde) et la
/// masse-test ; il n'y a pas de catégorie `spawned` (C2 du plan P6 : un corps créé prend une catégorie existante).
/// Événements : `modify-body` et `remove-body` (lots P5a à P5c), `set-fidelity` (lot P5d), `spawn-body` (lot P6d1),
/// `create-body` (lot 1b-2 d'E2.1), `create-system` (lot 5) et `impact` (lot P6c2, origine `Simulation`), `tidal-warning` (lot P6e2, origine `Simulation`), `long-advance` (lot A1.4 d'E2.2a), `disruption` (lot A3a), `supernova` (lot A4a).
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
        .and_then(|r| r.register(Arc::new(DebrisCluster)))
        .and_then(|r| r.register(Arc::new(NeutronStar)))
        .and_then(|r| r.register(Arc::new(BlackHole)))
        .map_err(EventError::Model)?;
    let events = EventRegistry::new()
        .register(Arc::new(ModifyBody))?
        .register(Arc::new(RemoveBody))?
        .register(Arc::new(SetFidelity))?
        .register(Arc::new(SpawnBody))?
        .register(Arc::new(CreateBody))?
        .register(Arc::new(CreateSystem))?
        .register(Arc::new(Impact))?
        .register(Arc::new(TidalWarning))?
        .register(Arc::new(LongAdvance))?
        .register(Arc::new(Disruption))?
        .register(Arc::new(Supernova))?
        .with_tidal_policy(Arc::new(TidalRules))
        .with_system_reporter(Arc::new(crate::system_report::Reporter));
    Ok(Registries { categories, events })
}

#[cfg(test)]
mod tests {
    use pandora_events::EventKind;
    use pandora_model::{CategoryId, DynamicsRole};

    use super::*;

    #[test]
    fn the_builtin_registries_hold_the_solar_categories_and_the_body_events() {
        let r = builtin().expect("registres");
        let roles: Vec<(String, DynamicsRole)> = r
            .categories
            .iter()
            .map(|c| (c.id().0, c.dynamics_role()))
            .collect();
        assert_eq!(roles.len(), 9);
        assert!(roles.contains(&("test_mass".to_owned(), DynamicsRole::TestMass)));
        assert!(roles.contains(&("star".to_owned(), DynamicsRole::Massive)));
        assert!(r.categories.get(&CategoryId::new("spawned")).is_none());
        for kind in [
            "modify-body",
            "remove-body",
            "set-fidelity",
            "spawn-body",
            "create-body",
            "create-system",
            "impact",
            "tidal-warning",
            "long-advance",
            "disruption",
            "supernova",
        ] {
            assert!(
                r.events.get(&EventKind(kind.to_owned())).is_some(),
                "{kind}"
            );
        }
        assert_eq!(r.events.kinds().count(), 11);
    }
}
