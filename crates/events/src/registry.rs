//! Registre des types d'événements et contexte d'application (ADR-0005), lot P5.
#![expect(unused_variables, dead_code)]

use std::collections::BTreeMap;
use std::sync::Arc;

use pandora_model::{CategoryRegistry, ObjectId, ObjectStore, StateVector};

use crate::change::EventOutcome;
use crate::envelope::EventKind;
use crate::error::EventError;

pub struct EventContext<'a> {
    pub t_tdb_s: f64,
    pub event: pandora_model::EventId,
    pub objects: &'a ObjectStore,
    pub states: &'a dyn StateLookup,
    pub categories: &'a CategoryRegistry,
    pub first_runtime_object_id: u64,
    pub known_message_keys: &'a [&'a str],
}

pub trait StateLookup {
    fn state(&self, id: ObjectId) -> Option<StateVector>;
}

pub trait EventType: Send + Sync {
    fn kind(&self) -> EventKind;
    fn schema_version(&self) -> u32;
    /// À l'import : `ObjectId` créés >= `FIRST_RUNTIME_OBJECT_ID`, `MessageKey` connues.
    fn validate(
        &self,
        payload: &serde_json::Value,
        ctx: &EventContext<'_>,
    ) -> Result<(), EventError>;
    /// Pur.
    fn apply(
        &self,
        payload: &serde_json::Value,
        ctx: &EventContext<'_>,
    ) -> Result<EventOutcome, EventError>;
    fn migrate(
        &self,
        from_version: u32,
        payload: serde_json::Value,
    ) -> Result<serde_json::Value, EventError>;
}

pub struct EventRegistry {
    types: BTreeMap<EventKind, Arc<dyn EventType>>,
}

impl EventRegistry {
    #[allow(clippy::new_without_default)] // squelette L0 : `Default` à décider par P5
    pub fn new() -> Self {
        unimplemented!("lot P5")
    }

    pub fn register(self, t: Arc<dyn EventType>) -> Result<Self, EventError> {
        unimplemented!("lot P5")
    }

    pub fn get(&self, k: &EventKind) -> Option<&dyn EventType> {
        unimplemented!("lot P5")
    }
}

pub struct Registries {
    pub categories: CategoryRegistry,
    pub events: EventRegistry,
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
