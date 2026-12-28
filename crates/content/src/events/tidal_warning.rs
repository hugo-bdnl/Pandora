//! Événement `tidal-warning` (lot P6e2 ; EF-29b ; ADR-0021 règle 8, ADR-0023 points 4 et 6 ; impacts.md § Limite de
//! Roche et § Règle sans état) : avertissement « sous la limite de marée d'un corps fluide » (petits corps ; les planètes et les lunes sont rompues, `disruption.rs`) quand un corps entre sous la limite de
//! Roche fluide d'un autre sans contact prévu. Origine `Simulation` : le monde l'insère quand une région rend une
//! entrée (jamais saisi par l'utilisateur) ; la charge utile ne porte que les deux identifiants.
//!
//! ```json
//! { "primary": 3, "secondary": 4294967300 }
//! ```
//!
//! `primary` est `P` (le corps massif face à une masse-test, sinon le plus grand GM), `secondary` est `S` (R-1).
//!
//! Aucun `Change` (classe `Aucune`) : la rupture n'est pas calculée, aucune trajectoire ne change. Le rapport
//! `event-report-tidal` porte la distance centre à centre à `t_e`, `a_fluide = 2,456 R_S (mu_P / mu_S)^(1/3)` et la
//! mention `impact-tidal-disruption-not-simulated`. Une paire qui n'a pas de limite à `t_e` (rayon ou masse d'impact
//! inconnus, `mu_S > 0,1 mu_P`) est une erreur : l'événement est ignoré avec son motif (ADR-0021 règle 6).
//!
//! `apply` est pur (ADR-0005) : il ne lit que la charge utile et le contexte (états à `t_e`, repère local de la région).

use pandora_events::{EventContext, EventError, EventKind, EventOutcome, EventType, Report};
use pandora_model::{
    Category, MessageKey, ModelError, ModelId, Object, ObjectId, PropertyKey, Provenance, Quantity,
    StateVector, Unit, keys,
};
use pandora_sim::tidal::{fluid_roche_limit_m, roche_pair_eligible};
use serde::{Deserialize, Serialize};

use crate::categories::Star;
use crate::impact::report::{MODEL_ROCHE, impact_mass_m3_per_s2};

/// `EventKind` du type.
pub const KIND: &str = "tidal-warning";
/// Version du schéma de la charge utile.
pub const SCHEMA_VERSION: u32 = 1;
/// Titre du rapport (plan-p6.md § 10).
pub const REPORT_TITLE: &str = "event-report-tidal";
/// Mention du rapport (plan-p6.md § 10 ; la même que celle du rapport d'impact, R-4).
pub const MENTION: &str = "impact-tidal-disruption-not-simulated";
/// Mention d'une étoile sous la limite (EVA § 2.1) : jamais le texte des petits corps.
pub const STAR_MENTION: &str = "impact-tidal-star-mass-loss-not-computed";
/// Clé de `a_fluide` (plan-p6.md § 10, la même que dans le rapport d'impact).
pub const LIMIT_KEY: &str = "roche-fluid-limit";
/// Clé de la distance centre à centre à l'entrée.
pub const DISTANCE_KEY: &str = "tidal-distance";
/// Modèle de la provenance de la distance (différence des positions à `t_e`).
const MODEL_GEOMETRY: &str = "tidal-entry-geometry";

#[derive(Debug, Clone, Copy, Default)]
pub struct TidalWarning;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Payload {
    /// `P` : le corps dont la limite de Roche est franchie.
    pub primary: u64,
    /// `S` : le corps qui entre sous la limite.
    pub secondary: u64,
}

fn invalid(reason: &str) -> EventError {
    EventError::InvalidPayload(reason.to_owned())
}

fn parse(payload: &serde_json::Value) -> Result<Payload, EventError> {
    let p: Payload = serde_json::from_value(payload.clone())
        .map_err(|e| EventError::InvalidPayload(e.to_string()))?;
    if p.primary == p.secondary {
        return Err(invalid(
            "un corps n'entre pas sous sa propre limite de Roche",
        ));
    }
    Ok(p)
}

fn body<'a>(ctx: &EventContext<'a>, id: u64) -> Result<(&'a Object, StateVector), EventError> {
    let id = ObjectId(id);
    let unknown = || EventError::Model(ModelError::UnknownObject(id));
    let object = ctx.objects.get(id).ok_or_else(unknown)?;
    let state = ctx.states.state(id).ok_or_else(unknown)?;
    Ok((object, state))
}

/// Rayon de l'objet, m ; absent : 0 (aucune limite, R-1).
fn radius_m(object: &Object) -> f64 {
    object
        .properties
        .get(&PropertyKey::new(keys::RADIUS))
        .map_or(0.0, |q| q.value_si)
}

fn distance_m(a: [f64; 3], b: [f64; 3]) -> f64 {
    let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

fn item(key: &'static str, value_si: f64, provenance: Provenance) -> (MessageKey, Quantity) {
    (
        MessageKey::from_static(key),
        Quantity {
            value_si,
            unit: Unit::M,
            provenance,
        },
    )
}

impl EventType for TidalWarning {
    fn kind(&self) -> EventKind {
        EventKind(KIND.to_owned())
    }

    fn schema_version(&self) -> u32 {
        SCHEMA_VERSION
    }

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
        let (primary, primary_state) = body(ctx, p.primary)?;
        let (secondary, secondary_state) = body(ctx, p.secondary)?;
        if primary.region != secondary.region {
            return Err(invalid(
                "les deux corps d'une entrée de Roche sont dans la même région",
            ));
        }
        let mu_p = impact_mass_m3_per_s2(primary).unwrap_or(0.0);
        let mu_s = impact_mass_m3_per_s2(secondary).unwrap_or(0.0);
        let r_s = radius_m(secondary);
        if !roche_pair_eligible(mu_p, mu_s, radius_m(primary), r_s) {
            return Err(invalid(
                "paire sans limite de Roche (rayon ou masse inconnus, ou mu_S > 0,1 mu_P)",
            ));
        }
        let limit_m = fluid_roche_limit_m(r_s, mu_p, mu_s);
        let distance = distance_m(secondary_state.position_m, primary_state.position_m);
        let report = Report {
            title: MessageKey::from_static(REPORT_TITLE),
            items: vec![
                item(
                    DISTANCE_KEY,
                    distance,
                    Provenance::Derived {
                        model: ModelId(MODEL_GEOMETRY.to_owned()),
                        inputs: Vec::new(),
                    },
                ),
                item(
                    LIMIT_KEY,
                    limit_m,
                    Provenance::Estimated {
                        model: ModelId(MODEL_ROCHE.to_owned()),
                    },
                ),
            ],
            warnings: vec![MessageKey::from_static(
                if secondary.category == Star.id() {
                    STAR_MENTION
                } else {
                    MENTION
                },
            )],
            system: None,
        };
        Ok(EventOutcome {
            changes: Vec::new(),
            report: Some(report),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_payload_with_the_same_body_twice_is_refused() {
        assert!(parse(&serde_json::json!({ "primary": 1, "secondary": 1 })).is_err());
        assert!(parse(&serde_json::json!({ "primary": 1, "secondary": 2 })).is_ok());
    }
}
