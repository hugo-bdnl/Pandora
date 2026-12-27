//! Événement `long-advance` (lot A1.4 d'E2.2a, ADR-0033 § 3) : avance de plus de 100 ans. Événement de l'utilisateur.
//!
//! Charge utile (version 1) : `{ "until_tdb_s": 1.0e10, "follow_moons": false }`. `apply` rend la seule primitive
//! `Change::Suspend` sur la région du système solaire ; le monde fait le reste. Le seuil de 100 ans est celui de l'hôte.

use pandora_events::{Change, EventContext, EventError, EventKind, EventOutcome, EventType};
use pandora_model::RegionId;
use serde::{Deserialize, Serialize};

/// `EventKind` du type.
pub const KIND: &str = "long-advance";
/// Version du schéma de la charge utile.
pub const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, Default)]
pub struct LongAdvance;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Payload {
    pub until_tdb_s: f64,
    pub follow_moons: bool,
}

fn parse(payload: &serde_json::Value, t_tdb_s: f64) -> Result<Payload, EventError> {
    let p: Payload = serde_json::from_value(payload.clone())
        .map_err(|e| EventError::InvalidPayload(e.to_string()))?;
    if p.until_tdb_s.is_finite() && p.until_tdb_s > t_tdb_s {
        Ok(p)
    } else {
        Err(EventError::InvalidPayload(format!(
            "long-advance : fin {} non postérieure au départ {t_tdb_s}",
            p.until_tdb_s
        )))
    }
}

impl EventType for LongAdvance {
    fn kind(&self) -> EventKind {
        EventKind(KIND.to_owned())
    }

    fn schema_version(&self) -> u32 {
        SCHEMA_VERSION
    }

    fn validate(
        &self,
        payload: &serde_json::Value,
        ctx: &EventContext<'_>,
    ) -> Result<(), EventError> {
        parse(payload, ctx.t_tdb_s).map(|_| ())
    }

    fn apply(
        &self,
        payload: &serde_json::Value,
        ctx: &EventContext<'_>,
    ) -> Result<EventOutcome, EventError> {
        let p = parse(payload, ctx.t_tdb_s)?;
        Ok(EventOutcome {
            changes: vec![Change::Suspend {
                region: RegionId(0),
                until_tdb_s: p.until_tdb_s,
                follow_moons: p.follow_moons,
            }],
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
