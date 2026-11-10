//! Événement `remove-body` (lots P5a et P5b) : retire un corps dynamique, masse-test ou corps massif.
//!
//! Charge utile (version 1) : `{ "object": 4294967296 }`. Une masse-test part sans coupe (ADR-0022) ; un corps massif
//! part par le chemin unique d'evenements-corps-massifs.md § 2 (Soleil compris : la région n'a plus de primaire). Le
//! retrait du dernier corps massif est refusé par le monde, qui connaît la région. Un objet statique est refusé
//! (`NotATestMass`). `apply` est pur (ADR-0005).

use pandora_events::{Change, EventContext, EventError, EventKind, EventOutcome, EventType};
use pandora_model::ObjectId;
use serde::{Deserialize, Serialize};

use super::modify::dynamic_role;

/// `EventKind` du type.
pub const KIND: &str = "remove-body";
/// Version du schéma de la charge utile.
pub const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, Default)]
pub struct RemoveBody;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Payload {
    pub object: u64,
}

fn parse(payload: &serde_json::Value) -> Result<Payload, EventError> {
    serde_json::from_value(payload.clone()).map_err(|e| EventError::InvalidPayload(e.to_string()))
}

impl EventType for RemoveBody {
    fn kind(&self) -> EventKind {
        EventKind(KIND.to_owned())
    }

    fn schema_version(&self) -> u32 {
        SCHEMA_VERSION
    }

    /// Forme seulement : la cible peut n'exister qu'après un événement antérieur du journal (`apply` la contrôle).
    fn validate(
        &self,
        payload: &serde_json::Value,
        _ctx: &EventContext<'_>,
    ) -> Result<(), EventError> {
        parse(payload).map(|_| ())
    }

    fn apply(
        &self,
        payload: &serde_json::Value,
        ctx: &EventContext<'_>,
    ) -> Result<EventOutcome, EventError> {
        let id = ObjectId(parse(payload)?.object);
        dynamic_role(ctx, id)?;
        Ok(EventOutcome {
            changes: vec![Change::RemoveObject { id }],
            report: None,
        })
    }

    fn created_object_ids(&self, _payload: &serde_json::Value) -> Vec<u64> {
        Vec::new()
    }

    fn migrate(
        &self,
        from_version: u32,
        payload: serde_json::Value,
    ) -> Result<serde_json::Value, EventError> {
        if from_version == SCHEMA_VERSION {
            Ok(payload)
        } else {
            Err(EventError::UnsupportedVersion {
                kind: self.kind(),
                version: from_version,
            })
        }
    }
}
