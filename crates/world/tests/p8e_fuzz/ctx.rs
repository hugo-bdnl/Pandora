//! Contexte d'import du fuzz : registres livrés, limites, clés d'erreur.

use std::sync::Arc;

use pandora_data::FIRST_RUNTIME_OBJECT_ID;
use pandora_events::{
    EventContext, EventError, EventKind, EventOutcome, EventRegistry, EventType, Registries,
};
use pandora_scenario::ImportLimits;
use pandora_world::time::{SIM_MAX_TDB_S, T0_MAX_TDB_S, T0_MIN_TDB_S};
use serde_json::Value;

pub const T0_S: f64 = 820_497_600.0;
pub const BUILD: &str = "fuzz-build";
/// Variantes d'`ImportError` hors de portée de `parse` sur des octets : `Io` (lecture de fichier), `UnknownMessageKey`
/// (aucune charge utile qui en porte) et `NonFinite` (défense sans chemin depuis des octets : JSON sans NaN ni
/// Infinity, une valeur hors de f64 est refusée par `serde_json` en `Syntax`). `Model` a été retirée (revue P8, m5).
pub const UNREACHABLE_FROM_BYTES: [&str; 3] = [
    "scenario-io",
    "scenario-unknown-message-key",
    "scenario-non-finite",
];
pub const ALL_IMPORT_KEYS: [&str; 16] = [
    "scenario-too-large",
    "scenario-io",
    "scenario-syntax",
    "scenario-unknown-format",
    "scenario-unsupported-version",
    "scenario-pre-moons",
    "scenario-invalid",
    "scenario-duplicate-id",
    "scenario-id-collision",
    "scenario-epoch-out-of-range",
    "scenario-unknown-message-key",
    "scenario-event-invalid",
    "scenario-limit-exceeded",
    "scenario-non-finite",
    "scenario-simulation-event",
    "scenario-unknown-generator",
];

// ------------------------------------------------------------------------------------------------ Contexte d'import

pub struct Ctx {
    pub reg: Registries,
}

/// Type d'essai (schéma 1) dont la charge utile `{ "objects": [..] }` crée des objets sans les contrôler dans
/// `validate` : seul moyen d'atteindre `IdCollision`, car `spawn-body` refuse un identifiant bas dès `validate`.
struct SpawnDummy;

pub const DUMMY_KIND: &str = "spawn-dummy";

impl EventType for SpawnDummy {
    fn kind(&self) -> EventKind {
        EventKind(DUMMY_KIND.into())
    }
    fn schema_version(&self) -> u32 {
        1
    }
    fn validate(&self, _: &Value, _: &EventContext<'_>) -> Result<(), EventError> {
        Ok(())
    }
    fn apply(&self, _: &Value, _: &EventContext<'_>) -> Result<EventOutcome, EventError> {
        Ok(EventOutcome {
            changes: Vec::new(),
            report: None,
        })
    }
    fn migrate(&self, _: u32, payload: Value) -> Result<Value, EventError> {
        Ok(payload)
    }
    fn created_object_ids(&self, payload: &Value) -> Vec<u64> {
        payload["objects"]
            .as_array()
            .map(|a| a.iter().filter_map(Value::as_u64).collect())
            .unwrap_or_default()
    }
}

impl Ctx {
    /// Registres livrés (catégories et six types d'événements) plus [`SpawnDummy`].
    pub fn new() -> Self {
        use pandora_content::events::{
            Impact, ModifyBody, RemoveBody, SetFidelity, SpawnBody, TidalWarning,
        };
        let categories = pandora_content::builtin()
            .expect("registres livrés")
            .categories;
        let events = EventRegistry::new()
            .register(Arc::new(ModifyBody))
            .and_then(|r| r.register(Arc::new(RemoveBody)))
            .and_then(|r| r.register(Arc::new(SetFidelity)))
            .and_then(|r| r.register(Arc::new(SpawnBody)))
            .and_then(|r| r.register(Arc::new(Impact)))
            .and_then(|r| r.register(Arc::new(TidalWarning)))
            .and_then(|r| r.register(Arc::new(SpawnDummy)))
            .expect("types distincts");
        Self {
            reg: Registries { categories, events },
        }
    }
}

pub fn limits() -> ImportLimits<'static> {
    ImportLimits {
        t_min_tdb_s: T0_MIN_TDB_S,
        t0_max_tdb_s: T0_MAX_TDB_S,
        t_max_tdb_s: SIM_MAX_TDB_S,
        first_runtime_object_id: FIRST_RUNTIME_OBJECT_ID,
        known_message_keys: &[],
        known_generators: &[(
            pandora_procgen::GENERATOR_ID,
            pandora_procgen::GENERATOR_VERSION,
        )],
        current_build_id: BUILD,
    }
}
