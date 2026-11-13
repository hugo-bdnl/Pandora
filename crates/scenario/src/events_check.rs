//! Validation des événements d'un fichier (plan P8 § 2.4, étape 6), en O(n log n) : unicité des identifiants par
//! `BTreeSet`, origine, type connu, migration de schéma, `EventType::validate` avec un contexte d'import, objets créés.

use std::collections::BTreeSet;

use pandora_events::{
    EventContext, EventEnvelope, EventError, EventOrigin, EventType, Registries, StateLookup,
};
use pandora_model::{ObjectId, ObjectStore, StateVector};

use crate::error::ImportError;
use crate::format::{ImportLimits, Scenario};
use crate::validate::check_identifier;

/// Contexte d'import : aucun objet n'existe, donc aucun état (le monde valide les références au rejeu, ADR-0021).
struct NoStates;

impl StateLookup for NoStates {
    fn state(&self, _: ObjectId) -> Option<StateVector> {
        None
    }
}

/// `EventId` et `seq` bornés et uniques sur tout le fichier.
fn check_unique(events: &[EventEnvelope]) -> Result<(), ImportError> {
    let mut ids = BTreeSet::new();
    let mut seqs = BTreeSet::new();
    for e in events {
        check_identifier("event-id", e.id.0)?;
        check_identifier("event-seq", e.seq)?;
        if !ids.insert(e.id) {
            return Err(ImportError::DuplicateId(format!("event:{}", e.id.0)));
        }
        if !seqs.insert(e.seq) {
            return Err(ImportError::DuplicateId(format!("seq:{}", e.seq)));
        }
    }
    Ok(())
}

/// Migre la charge utile vers le schéma courant du type (ADR-0005) ; l'enveloppe rendue porte la version courante.
fn migrate_payload<'r>(
    e: &mut EventEnvelope,
    reg: &'r Registries,
) -> Result<&'r dyn EventType, ImportError> {
    let t = reg
        .events
        .get(&e.kind)
        .ok_or_else(|| EventError::UnknownKind(e.kind.clone()))?;
    let current = t.schema_version();
    if e.schema_version > current {
        return Err(EventError::UnsupportedVersion {
            kind: e.kind.clone(),
            version: e.schema_version,
        }
        .into());
    }
    if e.schema_version < current {
        e.payload = t.migrate(e.schema_version, std::mem::take(&mut e.payload))?;
        e.schema_version = current;
    }
    Ok(t)
}

/// Les `ObjectId` créés par l'événement : uniques dans le fichier, au-dessus du plancher des identifiants d'exécution.
fn check_created(
    t: &dyn EventType,
    e: &EventEnvelope,
    lim: &ImportLimits<'_>,
    created: &mut BTreeSet<u64>,
) -> Result<(), ImportError> {
    for id in t.created_object_ids(&e.payload) {
        check_identifier("object-id", id)?;
        if !created.insert(id) {
            return Err(ImportError::DuplicateId(format!("object:{id}")));
        }
        if id < lim.first_runtime_object_id {
            return Err(ImportError::IdCollision(id));
        }
    }
    Ok(())
}

fn check_one(
    e: &mut EventEnvelope,
    reg: &Registries,
    lim: &ImportLimits<'_>,
    store: &ObjectStore,
    created: &mut BTreeSet<u64>,
) -> Result<(), ImportError> {
    if e.origin == EventOrigin::Simulation {
        return Err(ImportError::SimulationEvent(e.id.0));
    }
    let t = migrate_payload(e, reg)?;
    let ctx = EventContext {
        t_tdb_s: e.epoch_tdb_s,
        event: e.id,
        objects: store,
        states: &NoStates,
        categories: &reg.categories,
        first_runtime_object_id: lim.first_runtime_object_id,
        known_message_keys: lim.known_message_keys,
    };
    t.validate(&e.payload, &ctx)?;
    check_created(t, e, lim, created)
}

/// Étape 6 pour tout le fichier. Les événements migrés remplacent ceux du scénario.
pub(crate) fn check_events(
    s: &mut Scenario,
    reg: &Registries,
    lim: &ImportLimits<'_>,
) -> Result<(), ImportError> {
    check_unique(&s.events)?;
    let store = ObjectStore::empty().with_min_next_id(lim.first_runtime_object_id);
    let mut created = BTreeSet::new();
    for e in &mut s.events {
        check_one(e, reg, lim, &store, &mut created)?;
    }
    Ok(())
}
