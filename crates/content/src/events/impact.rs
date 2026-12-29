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
    ADVANCED_PROPERTY, BodyFate, Change, EventContext, EventError, EventKind, EventOutcome,
    EventType, OFF_MODEL_PROPERTY, REMNANT_PROPERTY, Remnant, Report, SystemMarks,
};
use pandora_model::{
    Category, DerivedInput, DynamicsRole, MessageKey, ModelError, ModelId, Object, ObjectId,
    PropertyKey, Provenance, Quantity, QuantityRef, StateVector, Unit, keys,
};
use pandora_sim::constants::GRAVITATIONAL_CONSTANT_M3_PER_KG_S2 as G;
use pandora_sim::constants::SPEED_OF_LIGHT_M_PER_S;
use pandora_sim::det_math;
use serde::{Deserialize, Serialize};

use super::mass_laws;
use crate::bounds;
use crate::categories::star::STAR_ID;
use crate::categories::{BlackHole, is_remnant};
use crate::creator::is_creator_body;
use crate::creator::values::{Update, recompute};
use crate::end_of_life::{MAX_NEUTRON_STAR_SOLAR, Nature, remnant};
use crate::impact::report::{ImpactInputs, impact_mass_m3_per_s2, impact_report};
use crate::stellar;

/// `EventKind` du type.
pub const KIND: &str = "impact";
/// Version du schéma de la charge utile.
pub const SCHEMA_VERSION: u32 = 1;
/// Mention d'une fusion de deux étoiles ordinaires (TX-53).
pub const STAR_MERGER_MENTION: &str = "event-warning-star-merger";
/// Mention d'une fusion avec un reste (TX-66, EVA § 1.9).
pub const REMNANT_MERGER_MENTION: &str = "event-warning-remnant-merger";
const PN_OUT_OF_DOMAIN_MENTION: &str = "event-warning-1pn-out-of-domain";
/// `v²/c²` au-delà duquel le 1PN est hors domaine (EVA § 1.9).
const PN_DOMAIN_MAX_V2_OVER_C2: f64 = 1.0e-3;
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

/// Les seuls changements qui changent un bit.
fn changed_only(object: &Object, changes: Vec<Change>) -> Vec<Change> {
    changes
        .into_iter()
        .filter(|c| match c {
            Change::SetProperty { key, quantity, .. } => property(object, &key.0)
                .is_none_or(|q| q.value_si.to_bits() != quantity.value_si.to_bits()),
            _ => true,
        })
        .collect()
}

fn involves_remnant(t: &Object, p: &Object) -> bool {
    is_remnant(&t.category) || is_remnant(&p.category)
}

/// Nature du corps fusionné (EVA § 1.9), lue sur les DEUX corps ; `None` : aucun des deux n'est un reste.
fn remnant_nature(t: &Object, p: &Object, mu: f64) -> Option<Nature> {
    if !involves_remnant(t, p) {
        return None;
    }
    let black_hole = BlackHole.id();
    let black = t.category == black_hole
        || p.category == black_hole
        || stellar::to_solar_masses(mu) > MAX_NEUTRON_STAR_SOLAR;
    Some(if black {
        Nature::BlackHole
    } else {
        Nature::NeutronStar
    })
}

/// Catégorie, rayon, température et luminosité du reste à la masse totale, puis la propriété de reste et les marques
/// d'explosion du reste absorbé. `None` : hors bornes (absorption).
fn remnant_changes(
    ctx: &EventContext<'_>,
    t: &Object,
    p: &Object,
    nature: Nature,
    mu: f64,
) -> Option<Vec<Change>> {
    let mut out = changed_only(t, remnant::changes(t, nature, mu, false).ok()?);
    let mut put = |key: &str, quantity: Quantity| {
        if property(t, key).is_none() {
            out.push(Change::SetProperty {
                id: t.id,
                key: PropertyKey::new(key),
                quantity,
            });
        }
    };
    put(
        REMNANT_PROPERTY,
        Quantity {
            value_si: 1.0,
            unit: Unit::Dimensionless,
            provenance: Provenance::Created { event: ctx.event },
        },
    );
    if is_remnant(&p.category) {
        for key in [OFF_MODEL_PROPERTY, ADVANCED_PROPERTY] {
            if let Some(mark) = property(p, key) {
                put(key, mark.clone());
            }
        }
    }
    Some(out)
}

fn speed_squared(a: &StateVector, b: &StateVector) -> f64 {
    let d: [f64; 3] = std::array::from_fn(|k| a.velocity_m_per_s[k] - b.velocity_m_per_s[k]);
    d[0] * d[0] + d[1] * d[1] + d[2] * d[2]
}

/// Rayon du survivant après la fusion (règle de la cible) ; `Ok(None)` : résultat hors bornes (absorption).
fn radius_changes(
    ctx: &EventContext<'_>,
    t: &Party<'_>,
    p: &Party<'_>,
    mu: f64,
) -> Result<Option<Vec<Change>>, EventError> {
    // EVA § 1.9 : avec un reste, le corps fusionné est un reste, quel que soit le survivant.
    if let Some(nature) = remnant_nature(t.object, p.object, mu) {
        return Ok(remnant_changes(ctx, t.object, p.object, nature, mu));
    }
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
        return Ok(Some(changed_only(t.object, changes)));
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
    // Position calculée, non saisie : seule la vitesse est bornée (EF-25, la masse absorbée est gardée).
    if bounds::check_velocity(&state.velocity_m_per_s).is_err() {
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

/// Le survivant qui devient un reste d'une autre nature par cette fusion.
fn new_remnant(ctx: &EventContext<'_>, payload: &Payload) -> Option<(ObjectId, BodyFate)> {
    let t = party(ctx, payload.target).ok()?;
    let p = party(ctx, payload.projectile).ok()?;
    let changes = merge_changes(ctx, &t, &p, t.mu?, p.mu?).ok()??;
    let category = changes.iter().find_map(|c| match c {
        Change::SetCategory { category, .. } => Some(category),
        _ => None,
    })?;
    let remnant = if *category == BlackHole.id() {
        Remnant::BlackHole
    } else {
        Remnant::NeutronStar
    };
    Some((t.object.id, BodyFate::Remnant(remnant)))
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
        let mut report: Report = impact_report(&ImpactInputs {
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
        // Deux étoiles ordinaires : pas d'explosion (EVA § 1.1, TX-53).
        if merged.is_some()
            && [&survivor, &absorbed]
                .iter()
                .all(|b| b.object.category.0 == STAR_ID)
        {
            report
                .warnings
                .push(MessageKey::from_static(STAR_MERGER_MENTION));
        }
        if involves_remnant(survivor.object, absorbed.object) {
            // La mention parle de la matière d'une étoile : une planète qui tombe sur un reste n'en porte pas.
            let stellar = |o: &Object| o.category.0 == STAR_ID || is_remnant(&o.category);
            if merged.is_some() && stellar(survivor.object) && stellar(absorbed.object) {
                report
                    .warnings
                    .push(MessageKey::from_static(REMNANT_MERGER_MENTION));
            }
            let limit = PN_DOMAIN_MAX_V2_OVER_C2 * SPEED_OF_LIGHT_M_PER_S * SPEED_OF_LIGHT_M_PER_S;
            if speed_squared(&survivor.state, &absorbed.state) > limit {
                report
                    .warnings
                    .push(MessageKey::from_static(PN_OUT_OF_DOMAIN_MENTION));
            }
        }
        Ok(EventOutcome {
            changes: merged.unwrap_or_else(|| absorb(&absorbed)),
            report: Some(report),
        })
    }

    /// Le projectile est l'astre absorbé, avec ou sans transfert (EF-66, verdict « absorbé ») ; le survivant qui
    /// change de nature au contact d'un reste est marqué reste (EVA § 1.9).
    fn system_marks(&self, payload: &serde_json::Value, ctx: &EventContext<'_>) -> SystemMarks {
        let Ok(p) = parse(payload) else {
            return SystemMarks::default();
        };
        let mut fates = vec![(ObjectId(p.projectile), BodyFate::Absorbed)];
        fates.extend(new_remnant(ctx, &p));
        SystemMarks { cause: None, fates }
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
