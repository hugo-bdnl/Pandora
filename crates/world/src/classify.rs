//! Classe d'un événement, décidée par le noyau sur les primitives `Change` (ADR-0022 point 1, lot P5a).
//!
//! La classification est un `match` exhaustif sans bras par défaut : un nouveau `Change` ou un nouveau rôle ne compile
//! pas tant qu'il n'est pas classé. Aucun `EventType` ne déclare sa classe (ENF-09).

use pandora_events::Change;
use pandora_model::{DynamicsRole, Fidelity, ModelError, Object, ObjectId};

use crate::error::WorldError;
use crate::world::World;

/// Classe d'un événement : la plus forte de ses changements (`Aucune < MasseTest < Massif`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EventClass {
    /// Aucun changement : journal et rapport seulement.
    None,
    /// Masse-test seule (ou région sans blocs ni coupe, `Analytic` et `Frozen`, dont l'`apply` s'applique tel quel) : le
    /// propagateur ou le magasin, sans coupe ni ré-ancrage, aucune autre trajectoire touchée.
    TestMass,
    /// Touche le corps massif ou la région : synchronisation dure (lot P5b ; en P5a l'événement est ignoré).
    Massive,
}

/// Rôle de la cible d'un changement, dans le cas où sa région est N-corps.
fn class_of_role(role: DynamicsRole) -> EventClass {
    match role {
        DynamicsRole::TestMass => EventClass::TestMass,
        // Un objet statique n'a pas de place dans une région N-corps : traité comme un changement du massif.
        DynamicsRole::Massive | DynamicsRole::Static => EventClass::Massive,
    }
}

/// Classe d'un seul changement ; erreur si sa cible ou sa catégorie est inconnue (l'événement est alors ignoré).
fn class_of_change(
    world: &World,
    change: &Change,
    added: &[&Object],
) -> Result<EventClass, WorldError> {
    let by_target = |id: ObjectId| -> Result<EventClass, WorldError> {
        // La cible est dans le monde ou, sinon, ajoutée plus tôt par le même événement.
        let (object, fidelity) = match (world.index.get(&id), world.store.get(id)) {
            (Some(&(rank, _)), Some(object)) => (object, world.regions[rank].fidelity),
            _ => {
                let object = added
                    .iter()
                    .find(|o| o.id == id)
                    .ok_or(WorldError::Model(ModelError::UnknownObject(id)))?;
                let fidelity = world
                    .regions
                    .iter()
                    .find(|r| r.id == object.region)
                    .map_or(Fidelity::NBody, |r| r.fidelity);
                (*object, fidelity)
            }
        };
        let role = world
            .categories
            .get(&object.category)
            .ok_or_else(|| WorldError::Model(ModelError::UnknownCategory(object.category.clone())))?
            .dynamics_role();
        Ok(if fidelity == Fidelity::NBody {
            class_of_role(role)
        } else {
            EventClass::TestMass
        })
    };
    match change {
        Change::AddObject { object, .. } => {
            let role = world
                .categories
                .get(&object.category)
                .ok_or_else(|| {
                    WorldError::Model(ModelError::UnknownCategory(object.category.clone()))
                })?
                .dynamics_role();
            let region = world.regions.iter().find(|r| r.id == object.region);
            Ok(match region {
                Some(r) if r.fidelity == Fidelity::NBody => class_of_role(role),
                Some(_) => EventClass::TestMass,
                // Région inconnue : l'application échouera avec son motif.
                None => EventClass::TestMass,
            })
        }
        Change::RemoveObject { id }
        | Change::SetState { id, .. }
        | Change::Kick { id, .. }
        | Change::SetProperty { id, .. }
        | Change::SetCategory { id, .. } => by_target(*id),
        Change::SetFidelity { .. } | Change::AddRegion { .. } | Change::Suspend { .. } => {
            Ok(EventClass::Massive)
        }
    }
}

/// Classe de l'événement : la plus forte de ses changements ; `Aucune` s'il n'y en a pas.
///
/// # Errors
/// Une cible ou une catégorie inconnue.
pub(crate) fn classify(world: &World, changes: &[Change]) -> Result<EventClass, WorldError> {
    let added: Vec<&Object> = changes
        .iter()
        .filter_map(|c| match c {
            Change::AddObject { object, .. } => Some(object),
            _ => None,
        })
        .collect();
    changes.iter().try_fold(EventClass::None, |class, change| {
        Ok(class.max(class_of_change(world, change, &added)?))
    })
}
