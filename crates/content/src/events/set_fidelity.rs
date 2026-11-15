//! Événement `set-fidelity` (lot P5d) : change le niveau de fidélité d'une région (ADR-0013 points 3 à 5, ENF-22).
//!
//! Charge utile (version 1, champs inconnus refusés) :
//!
//! ```json
//! { "region": 0, "level": "Analytic" }
//! ```
//!
//! `level` s'écrit comme `serde_json` écrit [`pandora_model::Fidelity`] : `"NBody"`, `"Analytic"` ou `"Frozen"`.
//!
//! `validate` ne juge que la forme : `EventContext` ne porte pas les régions, c'est le monde qui juge la région et le
//! niveau à l'application (région inconnue, niveau déjà en vigueur, orbite non liée vers l'analytique, etc. : l'événement
//! est alors ignoré avec son motif). `apply` est pur (ADR-0005) : un seul `Change::SetFidelity`, aucun objet créé. Le
//! monde classe l'événement `Massif` (synchronisation dure de la région avant le changement, ADR-0022 point 1).

use pandora_events::{Change, EventContext, EventError, EventKind, EventOutcome, EventType};
use pandora_model::{Fidelity, RegionId};
use serde::{Deserialize, Serialize};

/// `EventKind` du type.
pub const KIND: &str = "set-fidelity";
/// Version du schéma de la charge utile.
pub const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, Default)]
pub struct SetFidelity;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Payload {
    /// Identifiant de la région (`RegionId`).
    pub region: u32,
    /// Niveau demandé, sous la forme serde de `Fidelity`.
    pub level: Fidelity,
}

fn parse(payload: &serde_json::Value) -> Result<Payload, EventError> {
    // `serde` lit aussi une structure dans un tableau : la forme documentée est l'objet, et lui seul.
    if !payload.is_object() {
        return Err(EventError::InvalidPayload(
            "charge utile : un objet est attendu".to_owned(),
        ));
    }
    serde_json::from_value(payload.clone()).map_err(|e| EventError::InvalidPayload(e.to_string()))
}

impl EventType for SetFidelity {
    fn kind(&self) -> EventKind {
        EventKind(KIND.to_owned())
    }

    fn schema_version(&self) -> u32 {
        SCHEMA_VERSION
    }

    /// Forme seulement (voir l'en-tête du module).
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
        _ctx: &EventContext<'_>,
    ) -> Result<EventOutcome, EventError> {
        let p = parse(payload)?;
        Ok(EventOutcome {
            changes: vec![Change::SetFidelity {
                region: RegionId(p.region),
                level: p.level,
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
