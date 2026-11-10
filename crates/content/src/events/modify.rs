//! Événement `modify-body` (lots P5a et P5b) : change l'état dynamique et/ou des grandeurs d'un corps dynamique.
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
//! facultatif comme `state`, mais l'un des deux au moins est exigé. Le type produit `SetState` et `SetProperty`.
//!
//! - MASSE-TEST (ADR-0022) : changer sa masse ne lui donne AUCUNE gravité (EF-03, D55) ; la grandeur sert au bilan d'un
//!   impact.
//! - CORPS MASSIF (lot P5b, evenements-corps-massifs.md) : `mass` devient un `SetProperty` de GM, `mu = G m` (EF-16),
//!   sous le plancher de 1 kg (décision O-1) ; `gm` est admis tel quel (jamais nul) ; `radius` change le rayon seul
//!   (la loi de rayon après changement de masse, EF-17, relève du lot P5c). `mass` et `gm` ensemble : refusé.
//!   L'événement est de classe `Massif` : coupe exacte à `t_e`, nouvel état massif, masses-tests reconstruites.
//! - Un objet statique est refusé (`NotATestMass`).
//!
//! `apply` est pur (ADR-0005) : il ne lit que la charge utile et le contexte.

use std::collections::BTreeSet;
use std::sync::Arc;

use crate::bounds;
use pandora_events::{Change, EventContext, EventError, EventKind, EventOutcome, EventType};
use pandora_model::{
    DynamicsRole, ModelError, ObjectId, Original, PropertyKey, Provenance, Quantity, StateVector,
    Unit, keys,
};
use pandora_sim::constants::GRAVITATIONAL_CONSTANT_M3_PER_KG_S2;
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

/// Rôle dynamique de la cible : elle existe et n'est pas statique.
pub(crate) fn dynamic_role(
    ctx: &EventContext<'_>,
    id: ObjectId,
) -> Result<DynamicsRole, EventError> {
    let object = ctx
        .objects
        .get(id)
        .ok_or(EventError::Model(ModelError::UnknownObject(id)))?;
    let role = ctx
        .categories
        .get(&object.category)
        .ok_or_else(|| EventError::Model(ModelError::UnknownCategory(object.category.clone())))?
        .dynamics_role();
    if role == DynamicsRole::Static {
        Err(EventError::NotATestMass(id))
    } else {
        Ok(role)
    }
}

/// Grandeur à écrire sur un corps massif : `mass` devient le GM (`mu = G m`).
fn massive_property(prop: &PropertyChange) -> Result<(PropertyKey, f64, Unit), EventError> {
    bounds::check_property_for(true, &prop.key, prop.value_si, prop.unit)?;
    Ok(if prop.key == keys::MASS {
        (
            PropertyKey::new(keys::GM),
            GRAVITATIONAL_CONSTANT_M3_PER_KG_S2 * prop.value_si,
            Unit::M3PerS2,
        )
    } else {
        (PropertyKey::new(&prop.key), prop.value_si, prop.unit)
    })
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
        let role = dynamic_role(ctx, id)?;
        let object = ctx
            .objects
            .get(id)
            .ok_or(EventError::Model(ModelError::UnknownObject(id)))?;
        let mut changes = Vec::new();
        if let Some(state) = p.state {
            changes.push(Change::SetState { id, state });
        }
        if role == DynamicsRole::Massive
            && p.properties.iter().any(|q| q.key == keys::MASS)
            && p.properties.iter().any(|q| q.key == keys::GM)
        {
            return Err(EventError::InvalidPayload(
                "mass et gm désignent la même grandeur d'un corps massif".to_owned(),
            ));
        }
        for prop in p.properties {
            let (key, value_si, unit) = if role == DynamicsRole::Massive {
                massive_property(&prop)?
            } else {
                (PropertyKey::new(&prop.key), prop.value_si, prop.unit)
            };
            let provenance = match object.properties.get(&key) {
                Some(previous) => {
                    // L'unité de la clé est déjà contrôlée par `bounds::check_property` ; celle d'une grandeur
                    // existante d'une autre unité (donnée d'un autre auteur) est refusée aussi.
                    if previous.unit != unit {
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
                    value_si,
                    unit,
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
