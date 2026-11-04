//! Événement `modify-body` (lot P5a) : change l'état dynamique et/ou des grandeurs d'une MASSE-TEST.
//!
//! Charge utile (version 1, champs inconnus refusés) :
//!
//! ```json
//! { "object": 4294967296,
//!   "state": { "position_m": [x, y, z], "velocity_m_per_s": [vx, vy, vz] },
//!   "properties": [ { "key": "mass", "value_si": 1.0e12, "unit": "Kg" } ] }
//! ```
//!
//! Les bornes (position, vitesse, masse, rayon, GM, unités, clés) sont celles de [`crate::bounds`].
//! `state` est dans le repère local de la région de l'objet (celui de `StateVector` du monde), `properties` est
//! facultatif comme `state`, mais l'un des deux au moins est exigé. Le type se limite aux masses-tests (ADR-0022) :
//! `SetState` et `SetProperty`. Changer la masse d'une masse-test ne lui donne AUCUNE gravité (EF-03, D55) ; la grandeur
//! sert au bilan d'un impact. Un corps massif est refusé (`NotATestMass`) : ses événements sont ceux du lot P5b.
//!
//! `apply` est pur (ADR-0005) : il ne lit que la charge utile et le contexte.

use std::collections::BTreeSet;
use std::sync::Arc;

use crate::bounds;
use pandora_events::{Change, EventContext, EventError, EventKind, EventOutcome, EventType};
use pandora_model::{
    DynamicsRole, ModelError, ObjectId, Original, PropertyKey, Provenance, Quantity, StateVector,
    Unit,
};
use serde::{Deserialize, Serialize};

/// `EventKind` du type.
pub const KIND: &str = "modify-body";
/// Version du schéma de la charge utile.
pub const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, Default)]
pub struct ModifyBody;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PropertyChange {
    pub key: String,
    pub value_si: f64,
    pub unit: Unit,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Payload {
    pub object: u64,
    #[serde(default)]
    pub state: Option<StateVector>,
    #[serde(default)]
    pub properties: Vec<PropertyChange>,
}

/// Lit et contrôle la forme de la charge utile (sans lire le monde).
pub(crate) fn parse(payload: &serde_json::Value) -> Result<Payload, EventError> {
    let p: Payload = serde_json::from_value(payload.clone())
        .map_err(|e| EventError::InvalidPayload(e.to_string()))?;
    if p.state.is_none() && p.properties.is_empty() {
        return Err(EventError::InvalidPayload(
            "ni état ni grandeur à modifier".to_owned(),
        ));
    }
    // Bornes physiques (EF-16, ENF-19), indépendantes de la cible : refusées à la saisie.
    if let Some(s) = &p.state {
        bounds::check_state(s)?;
    }
    let mut seen = BTreeSet::new();
    for prop in &p.properties {
        bounds::check_property(&prop.key, prop.value_si, prop.unit)?;
        if !seen.insert(prop.key.as_str()) {
            return Err(EventError::InvalidPayload(format!(
                "grandeur {} en double",
                prop.key
            )));
        }
    }
    Ok(p)
}

/// La cible existe et a le rôle de masse-test.
pub(crate) fn require_test_mass(ctx: &EventContext<'_>, id: ObjectId) -> Result<(), EventError> {
    let object = ctx
        .objects
        .get(id)
        .ok_or(EventError::Model(ModelError::UnknownObject(id)))?;
    let role = ctx
        .categories
        .get(&object.category)
        .ok_or_else(|| EventError::Model(ModelError::UnknownCategory(object.category.clone())))?
        .dynamics_role();
    if role == DynamicsRole::TestMass {
        Ok(())
    } else {
        Err(EventError::NotATestMass(id))
    }
}

impl EventType for ModifyBody {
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
        let p = parse(payload)?;
        let id = ObjectId(p.object);
        require_test_mass(ctx, id)?;
        let object = ctx
            .objects
            .get(id)
            .ok_or(EventError::Model(ModelError::UnknownObject(id)))?;
        let mut changes = Vec::new();
        if let Some(state) = p.state {
            changes.push(Change::SetState { id, state });
        }
        for prop in p.properties {
            let key = PropertyKey::new(&prop.key);
            let provenance = match object.properties.get(&key) {
                Some(previous) => {
                    // L'unité de la clé est déjà contrôlée par `bounds::check_property` ; celle d'une grandeur
                    // existante d'une autre unité (donnée d'un autre auteur) est refusée aussi.
                    if previous.unit != prop.unit {
                        return Err(EventError::Model(ModelError::UnitMismatch(key)));
                    }
                    Provenance::Modified {
                        event: ctx.event,
                        original: Arc::new(Original::Quantity(previous.clone())),
                    }
                }
                // Grandeur nouvelle : rien à restituer, la valeur est créée par l'événement.
                None => Provenance::Created { event: ctx.event },
            };
            changes.push(Change::SetProperty {
                id,
                key,
                quantity: Quantity {
                    value_si: prop.value_si,
                    unit: prop.unit,
                    provenance,
                },
            });
        }
        Ok(EventOutcome {
            changes,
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
