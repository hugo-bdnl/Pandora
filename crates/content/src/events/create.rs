//! Événement `create-body` v1 (ADR-0032 ; spec 005) : crée une étoile ou une planète de la liste fermée de D154.
//!
//! La charge utile est [`NewBody`] (champs inconnus refusés), par exemple :
//!
//! ```json
//! { "object": 4294967296, "region": 0, "name": "Alpha", "body": "planet", "mass_kg": 5.9722e24,
//!   "ice_fraction": 0.0, "gas_fraction": 0.0,
//!   "trajectory": { "frame": "orbital", "center": { "body": 1 }, "plane": "ecliptic_j2000",
//!     "elements": { "semi_major_axis_m": 3.0e11, "eccentricity": 0.0, "inclination_rad": 0.0,
//!       "ascending_node_rad": 0.0, "arg_periapsis_rad": 0.0, "mean_anomaly_rad": 0.0 } } }
//! ```
//!
//! `apply` appelle [`pose_new_body`], la fonction de l'aperçu (G-6).

use pandora_events::{
    Change, EventContext, EventError, EventKind, EventOutcome, EventType, Report,
};
use pandora_model::{MessageKey, keys};
use pandora_sim::constants::SPEED_OF_LIGHT_M_PER_S;

use crate::categories::star::STAR_ID;
use crate::creator::isolated::isolated_warnings;
use crate::creator::{NewBody, PosedBody, check_new_body, pose_new_body};
use crate::stellar::{self, Domain};

/// `EventKind` du type.
pub const KIND: &str = "create-body";
/// Version du schéma de la charge utile.
pub const SCHEMA_VERSION: u32 = 1;
/// Titre du rapport, celui d'une apparition.
const REPORT_TITLE: &str = "event-report-spawn";

#[derive(Debug, Clone, Copy, Default)]
pub struct CreateBody;

/// Lit la charge utile. Un `null` est refusé : un nombre non fini sérialisé le devient, et un champ facultatif l'avalerait
/// comme une valeur verrouillée.
fn parse(payload: &serde_json::Value) -> Result<NewBody, EventError> {
    if let Some((field, _)) = payload
        .as_object()
        .and_then(|o| o.iter().find(|(_, v)| v.is_null()))
    {
        return Err(EventError::InvalidPayload(format!(
            "{field} : valeur numérique attendue"
        )));
    }
    let input: NewBody = serde_json::from_value(payload.clone())
        .map_err(|e| EventError::InvalidPayload(e.to_string()))?;
    check_new_body(&input)?;
    Ok(input)
}

fn check_object_id(input: &NewBody, ctx: &EventContext<'_>) -> Result<(), EventError> {
    if input.object < ctx.first_runtime_object_id {
        return Err(EventError::InvalidPayload(
            "identifiant d'objet sous le premier identifiant d'exécution".to_owned(),
        ));
    }
    Ok(())
}

/// Avertissements qui ne dépendent que du corps créé (comme `spawn-body`, C8).
pub(super) fn body_warnings(posed: &PosedBody) -> Vec<MessageKey> {
    let value = |key: &str| {
        posed
            .object
            .properties
            .get(&pandora_model::PropertyKey::new(key))
            .map_or(0.0, |q| q.value_si)
    };
    let gm = value(keys::GM);
    let solar = stellar::to_solar_masses(gm);
    let mut out = Vec::new();
    if posed.object.category.0 == STAR_ID {
        if stellar::domain_of(solar) != Domain::Inside {
            out.push(MessageKey::from_static("event-warning-star-mass-range"));
        }
    } else if solar > stellar::DOMAIN_MIN_SOLAR {
        out.push(MessageKey::from_static("event-warning-nonstellar-giant"));
    }
    let c2 = SPEED_OF_LIGHT_M_PER_S * SPEED_OF_LIGHT_M_PER_S;
    if value(keys::RADIUS) < 2.0 * gm / c2 {
        out.push(MessageKey::from_static(
            "event-warning-radius-below-schwarzschild",
        ));
    }
    out
}

impl EventType for CreateBody {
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
        check_object_id(&parse(payload)?, ctx)
    }

    fn apply(
        &self,
        payload: &serde_json::Value,
        ctx: &EventContext<'_>,
    ) -> Result<EventOutcome, EventError> {
        let input = parse(payload)?;
        check_object_id(&input, ctx)?;
        let posed = pose_new_body(&input, ctx)?;
        let mut warnings = body_warnings(&posed);
        let changes = vec![Change::AddObject {
            object: posed.object,
            state: Some(posed.state),
        }];
        warnings.extend(isolated_warnings(ctx, &changes));
        Ok(EventOutcome {
            changes,
            report: Some(Report {
                title: MessageKey::from_static(REPORT_TITLE),
                items: Vec::new(),
                warnings,
                system: None,
            }),
        })
    }

    fn created_object_ids(&self, payload: &serde_json::Value) -> Vec<u64> {
        payload
            .get("object")
            .and_then(serde_json::Value::as_u64)
            .into_iter()
            .collect()
    }

    fn assign_object_ids(
        &self,
        mut payload: serde_json::Value,
        first_free: u64,
    ) -> Result<(serde_json::Value, u64), EventError> {
        let invalid = |reason: &str| EventError::InvalidPayload(reason.to_owned());
        let next = first_free
            .checked_add(1)
            .ok_or_else(|| invalid("compteur d'identifiants épuisé"))?;
        payload
            .as_object_mut()
            .ok_or_else(|| invalid("charge utile : objet JSON exigé"))?
            .insert("object".to_owned(), first_free.into());
        Ok((payload, next))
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
