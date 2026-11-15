//! Enveloppe sérialisée d'un événement (journal, scénario), lot P5.

use pandora_model::EventId;
use serde::{Deserialize, Serialize};

/// Ex. `"modify-body"`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct EventKind(pub String);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EventOrigin {
    User,
    Simulation,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventEnvelope {
    pub id: EventId,
    pub seq: u64,
    pub epoch_tdb_s: f64,
    pub kind: EventKind,
    pub schema_version: u32,
    pub origin: EventOrigin,
    pub payload: serde_json::Value,
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
