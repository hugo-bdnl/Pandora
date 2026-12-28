//! Événement `impact` (lot P6c2 ; EF-24, EF-25, EF-26 à EF-29b ; ADR-0021 règle 8, ADR-0023 point 4) : la fusion
//! parfaite de deux corps en contact et son rapport. Origine `Simulation` : le monde l'insère quand la région rend un
//! contact confirmé (jamais saisi par l'utilisateur) ; la charge utile ne porte que les deux identifiants.
//!
//! ```json
//! { "target": 3, "projectile": 4294967300 }
//! ```
//!
//! `target` est le SURVIVANT (rôle de survie, impacts.md § Rôles et masse d'impact : primaire, puis massif devant
//! masse-test, puis `μ` le plus grand, puis plus petit `ObjectId`), `projectile` le corps absorbé. La cible des LOIS
//! (cratère, régime, débris) est choisie par [`crate::impact::report::impact_report`].
//!
//! # Fusion (impacts.md § Fusion parfaite)
//! `μ = μ_t + μ_p` (masses d'impact, A5), position au barycentre `(μ_t r_t + μ_p r_p) / μ`, vitesse
//! `(μ_t v_t + μ_p v_p) / μ`. Identité, catégorie et règle de rayon : celles du survivant. Rayon : non stellaire,
//! volumes additifs `(R_t³ + R_p³)^{1/3}` (un rayon absorbé inconnu n'ajoute rien) ; étoile, relation stellaire,
//! luminosité et température ([`super::mass_laws::derived_changes`]). Un `SetProperty` ou `SetState` n'est émis que si
//! ses bits changent. Changements, dans l'ordre : `gm`, `radius` (puis `luminosity`, `effective_temperature`),
//! `SetState` du survivant, `RemoveObject` de l'absorbé.
//!
//! # Absorption sans transfert
//! Masse d'impact inconnue d'un des deux corps (D62) ou résultat hors des bornes de la catégorie du survivant : le seul
//! changement est `RemoveObject` de l'absorbé, le survivant est inchangé. Le rapport garde ce qui se calcule
//! (vitesse, angle) et la mention `impact-mass-unknown` quand la masse manque.
//!
//! `apply` est pur (ADR-0005) : il ne lit que la charge utile et le contexte (états à `t_e`, repère local de la région).

use pandora_events::{
    BodyFate, Change, EventContext, EventError, EventKind, EventOutcome, EventType, Report,
    SystemMarks,
};
use pandora_model::{
    DerivedInput, DynamicsRole, ModelError, ModelId, Object, ObjectId, PropertyKey, Provenance,
    Quantity, QuantityRef, StateVector, Unit, keys,
};
use pandora_sim::constants::GRAVITATIONAL_CONSTANT_M3_PER_KG_S2 as G;
use pandora_sim::det_math;
use serde::{Deserialize, Serialize};

use super::mass_laws;
use crate::bounds;
use crate::categories::star::STAR_ID;
use crate::creator::is_creator_body;
use crate::creator::values::{Update, recompute};
use crate::impact::report::{ImpactInputs, impact_mass_m3_per_s2, impact_report};

/// `EventKind` du type.
pub const KIND: &str = "impact";
/// Version du schéma de la charge utile.
pub const SCHEMA_VERSION: u32 = 1;
/// Modèle des provenances des grandeurs écrites par la fusion (ADR-0012).
const MODEL_MERGE: &str = "impact-perfect-merge";

#[derive(Debug, Clone, Copy, Default)]
pub struct Impact;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Payload {
    /// Survivant (identité, catégorie, règle de rayon).
    pub target: u64,
    /// Corps absorbé.
    pub projectile: u64,
}

fn invalid(reason: &str) -> EventError {
    EventError::InvalidPayload(reason.to_owned())
}

fn parse(payload: &serde_json::Value) -> Result<Payload, EventError> {
    let p: Payload = serde_json::from_value(payload.clone())
        .map_err(|e| EventError::InvalidPayload(e.to_string()))?;
    if p.target == p.projectile {
        return Err(invalid("un corps ne s'impacte pas lui-même"));
    }
    Ok(p)
}

/// Un corps de l'impact : objet, état à `t_e`, masse d'impact (`None` : inconnue).
struct Party<'a> {
    object: &'a Object,
    state: StateVector,
    mu: Option<f64>,
}

fn party<'a>(ctx: &EventContext<'a>, id: u64) -> Result<Party<'a>, EventError> {
    let id = ObjectId(id);
    let unknown = || EventError::Model(ModelError::UnknownObject(id));
    let object = ctx.objects.get(id).ok_or_else(unknown)?;
    let state = ctx.states.state(id).ok_or_else(unknown)?;
    Ok(Party {
        object,
        state,
        mu: impact_mass_m3_per_s2(object).filter(|m| m.is_finite() && *m > 0.0),
    })
}

fn property<'a>(object: &'a Object, key: &str) -> Option<&'a Quantity> {
    object.properties.get(&PropertyKey::new(key))
}

/// Rayon d'un objet ; absent ou non fini : `NaN`, que le rapport traite comme inconnu (jamais un rayon nul).
fn radius_or_unknown(object: &Object) -> f64 {
    property(object, keys::RADIUS).map_or(f64::NAN, |q| q.value_si)
}

fn is_massive(ctx: &EventContext<'_>, object: &Object) -> bool {
    ctx.categories
        .get(&object.category)
        .is_some_and(|c| c.dynamics_role() == DynamicsRole::Massive)
}

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

/// Barycentre pondéré par les masses d'impact : `(μ_t x_t + μ_p x_p) / μ`.
fn weighted(mu_t: f64, a: [f64; 3], mu_p: f64, b: [f64; 3]) -> [f64; 3] {
    let mu = mu_t + mu_p;
    std::array::from_fn(|k| (mu_t * a[k] + mu_p * b[k]) / mu)
}

/// `δ_3` d'impacts.md § Bilan d'énergie : variation de l'énergie potentielle avec les AUTRES corps massifs de la région
/// quand les deux corps deviennent un seul au barycentre, `(1/G) Σ_k μ_k [μ_t/r_tk + μ_p/r_pk − μ/r_cm,k]`, J. Zéro si
/// une masse d'impact manque (le rapport ne le porte pas alors).
fn third_body_energy_j(ctx: &EventContext<'_>, t: &Party<'_>, p: &Party<'_>) -> f64 {
    let (Some(mu_t), Some(mu_p)) = (t.mu, p.mu) else {
        return 0.0;
    };
    let mu = mu_t + mu_p;
    let cm = weighted(mu_t, t.state.position_m, mu_p, p.state.position_m);
    let mut sum = 0.0;
    for other in ctx.objects.iter() {
        if other.id == t.object.id
            || other.id == p.object.id
            || other.region != t.object.region
            || !is_massive(ctx, other)
        {
            continue;
        }
        let (Some(mu_k), Some(state)) = (impact_mass_m3_per_s2(other), ctx.states.state(other.id))
        else {
            continue;
        };
        let at = state.position_m;
        sum += mu_k
            * (mu_t / distance(t.state.position_m, at) + mu_p / distance(p.state.position_m, at)
                - mu / distance(cm, at));
    }
    sum / G
}

fn gm_or_mass_ref(object: &Object) -> DerivedInput {
    let has_gm = property(object, keys::GM).is_some_and(|q| q.value_si > 0.0);
    DerivedInput::Quantity(QuantityRef {
        object: object.id,
        key: PropertyKey::new(if has_gm { keys::GM } else { keys::MASS }),
    })
}

fn merge_provenance(t: &Object, p: &Object) -> Provenance {
    Provenance::Derived {
        model: ModelId(MODEL_MERGE.to_owned()),
        inputs: vec![gm_or_mass_ref(t), gm_or_mass_ref(p)],
    }
}

/// `SetProperty` seulement si la valeur change de bit.
fn set_if_changed(
    object: &Object,
    key: &str,
    value_si: f64,
    unit: Unit,
    provenance: Provenance,
) -> Option<Change> {
    if property(object, key).is_some_and(|q| q.value_si.to_bits() == value_si.to_bits()) {
        return None;
    }
    Some(Change::SetProperty {
        id: object.id,
        key: PropertyKey::new(key),
        quantity: Quantity {
            value_si,
            unit,
            provenance,
        },
    })
}

/// Rayon du survivant après la fusion (règle de la cible) ; `Ok(None)` : résultat hors bornes (absorption).
fn radius_changes(
    ctx: &EventContext<'_>,
    t: &Party<'_>,
    p: &Party<'_>,
    mu: f64,
) -> Result<Option<Vec<Change>>, EventError> {
    // G-11 : le survivant créé garde sa composition et ses valeurs déverrouillées ; les autres suivent sa nouvelle masse.
    if is_creator_body(t.object) {
        let update = Update {
            gm: Some(mu),
            ..Update::default()
        };
        return Ok(recompute(t.object, &update, None, ctx.t_tdb_s, ctx.event).ok());
    }
    if t.object.category.0 == STAR_ID {
        let derived = mass_laws::derived_changes(t.object, mu, None, false);
        let Ok(changes) = derived else {
            return Ok(None);
        };
        return Ok(Some(
            changes
                .into_iter()
                .filter(|c| match c {
                    Change::SetProperty { key, quantity, .. } => property(t.object, &key.0)
                        .is_none_or(|q| q.value_si.to_bits() != quantity.value_si.to_bits()),
                    _ => true,
                })
                .collect(),
        ));
    }
    let Some(r_t) = property(t.object, keys::RADIUS).map(|q| q.value_si) else {
        return Ok(Some(Vec::new()));
    };
    let r_p = radius_or_unknown(p.object);
    let r_p3 = if r_p.is_finite() && r_p > 0.0 {
        r_p * r_p * r_p
    } else {
        0.0
    };
    let radius = det_math::cbrt(r_t * r_t * r_t + r_p3);
    if bounds::check_property(keys::RADIUS, radius, Unit::M).is_err() {
        return Ok(None);
    }
    Ok(Some(
        set_if_changed(
            t.object,
            keys::RADIUS,
            radius,
            Unit::M,
            merge_provenance(t.object, p.object),
        )
        .into_iter()
        .collect(),
    ))
}

/// Les changements de la fusion ; `Ok(None)` : résultat hors des bornes de la catégorie, l'appelant absorbe.
fn merge_changes(
    ctx: &EventContext<'_>,
    t: &Party<'_>,
    p: &Party<'_>,
    mu_t: f64,
    mu_p: f64,
) -> Result<Option<Vec<Change>>, EventError> {
    let mu = mu_t + mu_p;
    if bounds::check_property_for(true, keys::GM, mu, Unit::M3PerS2).is_err() {
        return Ok(None);
    }
    let state = StateVector {
        position_m: weighted(mu_t, t.state.position_m, mu_p, p.state.position_m),
        velocity_m_per_s: weighted(
            mu_t,
            t.state.velocity_m_per_s,
            mu_p,
            p.state.velocity_m_per_s,
        ),
    };
    if bounds::check_state(&state).is_err() {
        return Ok(None);
    }
    let Some(radius) = radius_changes(ctx, t, p, mu)? else {
        return Ok(None);
    };
    let mut changes: Vec<Change> = set_if_changed(
        t.object,
        keys::GM,
        mu,
        Unit::M3PerS2,
        merge_provenance(t.object, p.object),
    )
    .into_iter()
    .collect();
    changes.extend(radius);
    if state != t.state {
        changes.push(Change::SetState {
            id: t.object.id,
            state,
        });
    }
    changes.push(Change::RemoveObject { id: p.object.id });
    Ok(Some(changes))
}

fn absorb(p: &Party<'_>) -> Vec<Change> {
    vec![Change::RemoveObject { id: p.object.id }]
}

impl EventType for Impact {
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
        let survivor = party(ctx, p.target)?;
        let absorbed = party(ctx, p.projectile)?;
        if survivor.object.region != absorbed.object.region {
            return Err(invalid(
                "les deux corps d'un impact sont dans la même région",
            ));
        }
        let report: Report = impact_report(&ImpactInputs {
            survivor: survivor.object,
            absorbed: absorbed.object,
            survivor_state: survivor.state,
            absorbed_state: absorbed.state,
            mu_survivor_m3_per_s2: survivor.mu,
            mu_absorbed_m3_per_s2: absorbed.mu,
            r_survivor_m: radius_or_unknown(survivor.object),
            r_absorbed_m: radius_or_unknown(absorbed.object),
            third_body_energy_j: third_body_energy_j(ctx, &survivor, &absorbed),
            event: ctx.event,
        });
        let merged = match (survivor.mu, absorbed.mu) {
            (Some(mu_t), Some(mu_p)) => merge_changes(ctx, &survivor, &absorbed, mu_t, mu_p)?,
            _ => None,
        };
        Ok(EventOutcome {
            changes: merged.unwrap_or_else(|| absorb(&absorbed)),
            report: Some(report),
        })
    }

    /// Le projectile est l'astre absorbé, avec ou sans transfert (EF-66, verdict « absorbé »).
    fn system_marks(&self, payload: &serde_json::Value, _ctx: &EventContext<'_>) -> SystemMarks {
        SystemMarks {
            cause: None,
            fates: parse(payload)
                .map(|p| vec![(ObjectId(p.projectile), BodyFate::Absorbed)])
                .unwrap_or_default(),
        }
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
        assert!(parse(&serde_json::json!({ "target": 1, "projectile": 1 })).is_err());
        assert!(parse(&serde_json::json!({ "target": 1, "projectile": 2 })).is_ok());
    }
}
