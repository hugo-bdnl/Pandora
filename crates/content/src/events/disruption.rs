//! Événement `disruption` (lot A3a d'E2.2a ; EF-65, EF-59, EF-56 (7) ; `docs/physics/evenements-astres.md` § 2,
//! « EVA ») : une planète ou une lune devient un ou deux amas de débris.
//!
//! ```json
//! { "object": 3, "cause": "forced" }
//! ```
//!
//! | `cause` | Origine | `primary` | « hors modèle » |
//! |---|---|---|---|
//! | `tide` | `Simulation`, inséré par le monde au franchissement | requis | jamais |
//! | `forced` | utilisateur, « Forcer la rupture » | lu à `t_e` (`creation-astres.md` § 6) | ssi `d > a_fluide` |
//! | `destroy` | utilisateur, « Détruire » | lu à `t_e` | toujours |
//!
//! `validate` sert aussi à la relecture d'une partie, événements de simulation compris : il accepte `tide` (avec son
//! `primary`). Aucun chemin ne contourne pour autant la marque « hors modèle » : `apply` refuse une marée dont l'astre
//! n'est pas sous `a_fluide` à `t_e`.
//!
//! `record` (données de `docs/physics/effets-visuels.md` § 7) est écrit par le monde dans la charge utile à
//! l'application : les lecteurs la lisent sans recalcul. `apply` l'ignore.

use pandora_events::{
    BodyFate, Change, DEBRIS_PROPERTY, EventContext, EventError, EventKind, EventOutcome,
    EventType, OFF_MODEL_PROPERTY, Report, SystemCause, SystemMarks, TidalAction, TidalPolicy,
};
use pandora_model::{
    Category, CategoryId, DerivedInput, DynamicsRole, Fidelity, MessageKey, ModelError, ModelId,
    Object, ObjectId, ObjectStore, PropertyKey, Provenance, Quantity, QuantityRef, StateVector,
    Unit, keys,
};
use pandora_sim::disruption::{Cluster, DWARF_PLANET_MIN_RADIUS_M, TwoClusters, tidal_breakup};
use pandora_sim::tidal::fluid_roche_limit_m;
use serde::{Deserialize, Serialize};

use crate::bounds;
use crate::categories::debris_cluster::DEBRIS_CLUSTER_ID;
use crate::categories::{DwarfPlanet, Moon, Planet, is_remnant};
use crate::creator::{Host, SystemBody, hosts};
use crate::impact::report::MODEL_ROCHE;

/// `EventKind` du type.
pub const KIND: &str = "disruption";
/// Version du schéma de la charge utile.
pub const SCHEMA_VERSION: u32 = 1;
/// Titre du rapport.
pub const REPORT_TITLE: &str = "event-report-disruption";
/// Mention de tout amas (TX-41).
pub const DISPERSAL_MENTION: &str = "event-warning-disruption-dispersal";
/// Mention des deux amas (TX-42).
pub const TWO_CLUSTERS_MENTION: &str = "event-warning-disruption-two-clusters";
/// Mention « hors modèle » (TX-45).
pub const OFF_MODEL_MENTION: &str = "event-warning-disruption-off-model";
/// Modèle des grandeurs des amas.
const MODEL_BREAKUP: &str = "disruption-mp20";
const MODEL_GEOMETRY: &str = "tidal-entry-geometry";
/// Écart relatif admis au-dessus de `a_fluide` à `t_e` : la distance du franchissement est lue sur le pas, l'événement
/// sur sa coupe (mesuré : 6e-10).
const TIDE_SLACK: f64 = 1.0e-6;
/// Identifiants des seconds amas : sous le premier identifiant d'exécution, au-dessus des jeux de données. Déduit de
/// l'astre rompu (qui ne l'est qu'une fois) : un retour arrière puis le rejeu rendent le même.
const FRAGMENT_ID_BASE: u64 = 1 << 31;
const FRAGMENT_ID_SPAN: u64 = 1 << 30;

#[derive(Debug, Clone, Copy, Default)]
pub struct Disruption;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Cause {
    Tide,
    Forced,
    Destroy,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Payload {
    pub object: u64,
    pub cause: Cause,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub primary: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub record: Option<Record>,
    /// Un seul amas : posé par le monde, le temps de l'application, quand la région ne peut pas porter un corps de plus.
    /// Jamais gardé au journal.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub single: bool,
}

/// Le corps `P` à l'instant de la rupture, et l'astre par rapport à lui.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PrimaryRecord {
    /// Pour une paire d'étoiles : la plus lourde ; `mu` et l'état relatif sont ceux de la paire.
    pub id: u64,
    pub mu_m3_per_s2: f64,
    pub relative_position_m: [f64; 3],
    pub relative_velocity_m_per_s: [f64; 3],
}

/// Ce qui est enregistré à l'application (`effets-visuels.md` § 7) ; l'instant est celui de l'enveloppe.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Record {
    pub cause: Cause,
    pub off_model: bool,
    /// `μ` et rayon de l'astre juste avant.
    pub mu_m3_per_s2: f64,
    pub radius_m: f64,
    /// Catégorie d'avant ; les autres paramètres d'aspect restent sur l'amas.
    pub category: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub primary: Option<PrimaryRecord>,
    /// Les amas, celui qui garde l'identifiant d'abord.
    pub clusters: Vec<u64>,
}

/// Ce que l'écran lit avant de valider.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Forecast {
    /// 1 ou 2.
    pub clusters: u8,
    pub off_model: bool,
    pub primary: Option<ObjectId>,
    pub distance_m: Option<f64>,
    /// `a_fluide` face à `primary`.
    pub limit_m: Option<f64>,
}

fn invalid(reason: &str) -> EventError {
    EventError::InvalidPayload(reason.to_owned())
}

fn parse(payload: &serde_json::Value) -> Result<Payload, EventError> {
    serde_json::from_value(payload.clone()).map_err(|e| EventError::InvalidPayload(e.to_string()))
}

fn quantity(object: &Object, key: &str) -> Option<f64> {
    object
        .properties
        .get(&PropertyKey::new(key))
        .map(|q| q.value_si)
        .filter(|v| v.is_finite() && *v > 0.0)
}

/// « Forcer la rupture » et « Détruire » sont-ils offerts pour cet objet ? Planètes, lunes, et planètes naines d'au moins
/// 500 km de rayon (EVA § 2.1) : les autres sont averties, ou jamais rompues.
pub fn is_disruptable(object: &Object) -> bool {
    object.category == Planet.id()
        || object.category == Moon.id()
        || (object.category == DwarfPlanet.id()
            && quantity(object, keys::RADIUS).is_some_and(|r| r >= DWARF_PLANET_MIN_RADIUS_M))
}

/// « Forcer » et « Détruire » demandent une région N-corps. Sans régions connues (relecture, import) : rien à refuser.
fn check_dynamics(ctx: &EventContext<'_>, object: &Object) -> Result<(), EventError> {
    let elsewhere = ctx
        .states
        .regions()
        .iter()
        .any(|r| r.id == object.region && r.fidelity != Fidelity::NBody);
    if elsewhere {
        Err(EventError::RequiresNBody(object.id))
    } else {
        Ok(())
    }
}

/// Identifiant du second amas issu de `of`.
fn fragment_id(of: ObjectId, first_runtime_object_id: u64) -> Result<ObjectId, EventError> {
    let offset = match of.0.checked_sub(first_runtime_object_id) {
        Some(runtime) => runtime
            .checked_add(FRAGMENT_ID_SPAN)
            .filter(|_| runtime < FRAGMENT_ID_SPAN),
        None => Some(of.0).filter(|id| *id < FRAGMENT_ID_SPAN),
    };
    offset
        .map(|o| ObjectId(FRAGMENT_ID_BASE + o))
        .ok_or_else(|| invalid("rupture : identifiant d'astre hors de la plage des amas"))
}

/// Le corps face auquel l'astre se rompt.
struct Primary {
    id: ObjectId,
    mu: f64,
    state: StateVector,
}

/// Corps massifs de la région de `target`, tels que la règle « autour de quoi tourne un corps » les lit.
fn massive_of_region(ctx: &EventContext<'_>, target: &Object) -> Vec<SystemBody> {
    ctx.objects
        .iter()
        .filter(|o| {
            o.region == target.region
                && ctx
                    .categories
                    .get(&o.category)
                    .is_some_and(|c| c.dynamics_role() == DynamicsRole::Massive)
        })
        .filter_map(|o| {
            Some(SystemBody {
                id: o.id,
                gm_m3_per_s2: quantity(o, keys::GM)?,
                radius_m: quantity(o, keys::RADIUS).unwrap_or(0.0),
                state: ctx.states.state(o.id)?,
                changed: false,
                centre: None,
            })
        })
        .collect()
}

fn primary_of(bodies: &[SystemBody], target: ObjectId, named: Option<u64>) -> Option<Primary> {
    let find = |id: ObjectId| bodies.iter().find(|b| b.id == id);
    let single = |b: &SystemBody| {
        Some(Primary {
            id: b.id,
            mu: b.gm_m3_per_s2,
            state: b.state,
        })
    };
    if let Some(id) = named {
        return find(ObjectId(id)).and_then(single);
    }
    let index = bodies.iter().position(|b| b.id == target)?;
    match hosts(bodies).get(index).copied().flatten()? {
        Host::Body(a) => find(a).and_then(single),
        Host::Pair(a, b) => {
            let (a, b) = (find(a)?, find(b)?);
            let (ma, mb) = (a.gm_m3_per_s2, b.gm_m3_per_s2);
            let mean = |x: [f64; 3], y: [f64; 3]| -> [f64; 3] {
                std::array::from_fn(|k| (ma * x[k] + mb * y[k]) / (ma + mb))
            };
            Some(Primary {
                id: if mb > ma { b.id } else { a.id },
                mu: ma + mb,
                state: StateVector {
                    position_m: mean(a.state.position_m, b.state.position_m),
                    velocity_m_per_s: mean(a.state.velocity_m_per_s, b.state.velocity_m_per_s),
                },
            })
        }
    }
}

/// La rupture calculée sur les états à `t_e`, partagée par `apply`, les marques et la prévision.
struct Plan<'a> {
    object: &'a Object,
    state: StateVector,
    mu: f64,
    radius_m: f64,
    record: Record,
    distance_m: Option<f64>,
    limit_m: Option<f64>,
    /// `(second amas, les deux)`.
    two: Option<(ObjectId, TwoClusters, f64)>,
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|k| a[k] - b[k])
}

fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|k| a[k] + b[k])
}

fn norm(a: [f64; 3]) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

fn cluster_state(body: StateVector, c: &Cluster) -> StateVector {
    StateVector {
        position_m: add(body.position_m, c.offset_m),
        velocity_m_per_s: add(body.velocity_m_per_s, c.velocity_change_m_per_s),
    }
}

/// Aucun des deux amas ne naît au contact de l'autre, de `P` ou d'un autre corps, et tous deux sont dans les bornes.
fn born_apart(
    bodies: &[SystemBody],
    target: ObjectId,
    state: StateVector,
    t: &TwoClusters,
) -> bool {
    let (a, b) = (
        cluster_state(state, &t.bound),
        cluster_state(state, &t.escaped),
    );
    let apart = norm(sub(a.position_m, b.position_m)) > t.bound.radius_m + t.escaped.radius_m;
    let clear = |s: &StateVector, radius_m: f64| {
        bodies
            .iter()
            .filter(|o| o.id != target)
            .all(|o| norm(sub(s.position_m, o.state.position_m)) > radius_m + o.radius_m)
    };
    let bounded = |s: &StateVector, gm: f64| {
        bounds::check_state(s).is_ok()
            && bounds::check_property_for(true, keys::GM, gm, Unit::M3PerS2).is_ok()
    };
    apart
        && clear(&a, t.bound.radius_m)
        && clear(&b, t.escaped.radius_m)
        && bounded(&a, t.bound.gm_m3_per_s2)
        && bounded(&b, t.escaped.gm_m3_per_s2)
}

fn plan<'a>(ctx: &EventContext<'a>, p: &Payload) -> Result<Plan<'a>, EventError> {
    let id = ObjectId(p.object);
    let unknown = || EventError::Model(ModelError::UnknownObject(id));
    let object = ctx.objects.get(id).ok_or_else(unknown)?;
    if !is_disruptable(object) {
        return Err(invalid(
            "rupture : planètes, lunes et grandes planètes naines seulement",
        ));
    }
    if p.cause != Cause::Tide {
        check_dynamics(ctx, object)?;
    }
    let state = ctx.states.state(id).ok_or_else(unknown)?;
    let (Some(mu), Some(radius_m)) = (quantity(object, keys::GM), quantity(object, keys::RADIUS))
    else {
        return Err(invalid("rupture : GM et rayon de l'astre requis"));
    };
    let bodies = massive_of_region(ctx, object);
    let primary = primary_of(&bodies, id, p.primary);
    if p.cause == Cause::Tide && primary.is_none() {
        return Err(invalid("rupture par marée : corps primaire absent"));
    }
    let relative = primary.as_ref().map(|q| {
        (
            sub(state.position_m, q.state.position_m),
            sub(state.velocity_m_per_s, q.state.velocity_m_per_s),
        )
    });
    let distance_m = relative.map(|(r, _)| norm(r));
    let limit_m = primary
        .as_ref()
        .map(|q| fluid_roche_limit_m(radius_m, q.mu, mu));
    // Une marée ne se décrète pas : l'astre est sous la limite (à l'écart entre pas et coupe près).
    if p.cause == Cause::Tide
        && !matches!((distance_m, limit_m), (Some(d), Some(a)) if d <= a * (1.0 + TIDE_SLACK))
    {
        return Err(invalid("rupture par marée : astre au-dessus de la limite"));
    }
    let off_model = match p.cause {
        Cause::Tide => false,
        Cause::Destroy => true,
        // Sans corps autour duquel tourner, aucune limite : le modèle ne prévoit rien.
        Cause::Forced => !matches!((distance_m, limit_m), (Some(d), Some(a)) if d <= a),
    };
    let breakup = match (&primary, relative) {
        (Some(q), Some((r, v))) if p.cause != Cause::Destroy => {
            Some(tidal_breakup(q.mu, mu, radius_m, r, v))
        }
        _ => None,
    };
    let two = match breakup.and_then(|b| b.clusters.map(|t| (t, b.escaped_fraction))) {
        // Sans identifiant pour le second amas, ou sans place dans la région : un seul amas, la rupture a lieu.
        Some((t, f)) if !p.single && born_apart(&bodies, id, state, &t) => {
            fragment_id(id, ctx.first_runtime_object_id)
                .ok()
                .map(|fragment| (fragment, t, f))
        }
        _ => None,
    };
    let record = Record {
        cause: p.cause,
        off_model,
        mu_m3_per_s2: mu,
        radius_m,
        category: object.category.0.clone(),
        primary: primary.zip(relative).map(|(q, (r, v))| PrimaryRecord {
            id: q.id.0,
            mu_m3_per_s2: q.mu,
            relative_position_m: r,
            relative_velocity_m_per_s: v,
        }),
        clusters: std::iter::once(id.0)
            .chain(two.as_ref().map(|(f, ..)| f.0))
            .collect(),
    };
    Ok(Plan {
        object,
        state,
        mu,
        radius_m,
        record,
        distance_m,
        limit_m,
        two,
    })
}

/// Prévision avant validation de « Forcer la rupture » ou « Détruire » : la même fonction que l'application.
///
/// # Errors
/// Astre inconnu, qui n'est ni une planète ni une lune, ou sans GM ni rayon.
pub fn forecast(
    ctx: &EventContext<'_>,
    object: ObjectId,
    cause: Cause,
) -> Result<Forecast, EventError> {
    let plan = plan(
        ctx,
        &Payload {
            object: object.0,
            cause,
            primary: None,
            record: None,
            single: false,
        },
    )?;
    Ok(Forecast {
        clusters: if plan.two.is_some() { 2 } else { 1 },
        off_model: plan.record.off_model,
        primary: plan.record.primary.as_ref().map(|q| ObjectId(q.id)),
        distance_m: plan.distance_m,
        limit_m: plan.limit_m,
    })
}

fn flag(provenance: &Provenance) -> Quantity {
    Quantity {
        value_si: 1.0,
        unit: Unit::Dimensionless,
        provenance: provenance.clone(),
    }
}

fn derived(object: ObjectId, value_si: f64, unit: Unit) -> Quantity {
    Quantity {
        value_si,
        unit,
        provenance: Provenance::Derived {
            model: ModelId(MODEL_BREAKUP.to_owned()),
            inputs: vec![DerivedInput::Quantity(QuantityRef {
                object,
                key: PropertyKey::new(keys::GM),
            })],
        },
    }
}

fn changes(ctx: &EventContext<'_>, plan: &Plan<'_>) -> Vec<Change> {
    let id = plan.object.id;
    let created = Provenance::Created { event: ctx.event };
    let property = |key: &str, quantity: Quantity| Change::SetProperty {
        id,
        key: PropertyKey::new(key),
        quantity,
    };
    let mut flags = vec![DEBRIS_PROPERTY];
    if plan.record.off_model {
        flags.push(OFF_MODEL_PROPERTY);
    }
    let mut out = vec![Change::SetCategory {
        id,
        category: CategoryId::new(DEBRIS_CLUSTER_ID),
    }];
    out.extend(flags.iter().map(|k| property(k, flag(&created))));
    let Some((fragment, two, escaped_fraction)) = &plan.two else {
        return out;
    };
    // Le plus lourd garde l'identifiant ; à égalité, l'amas lié (EVA § 2.4).
    let (kept, other) = if *escaped_fraction > 0.5 {
        (&two.escaped, &two.bound)
    } else {
        (&two.bound, &two.escaped)
    };
    out.push(property(
        keys::GM,
        derived(id, kept.gm_m3_per_s2, Unit::M3PerS2),
    ));
    out.push(property(keys::RADIUS, derived(id, kept.radius_m, Unit::M)));
    out.push(Change::SetState {
        id,
        state: cluster_state(plan.state, kept),
    });
    let mut properties: std::collections::BTreeMap<_, _> = [
        (keys::GM, other.gm_m3_per_s2, Unit::M3PerS2),
        (keys::RADIUS, other.radius_m, Unit::M),
    ]
    .into_iter()
    .map(|(k, v, u)| (PropertyKey::new(k), derived(id, v, u)))
    .collect();
    properties.extend(flags.iter().map(|k| (PropertyKey::new(k), flag(&created))));
    out.push(Change::AddObject {
        object: Object {
            id: *fragment,
            category: CategoryId::new(DEBRIS_CLUSTER_ID),
            name: plan.object.name.clone(),
            horizons_id: None,
            region: plan.object.region,
            provenance: created.clone(),
            state_provenance: created,
            properties,
        },
        state: Some(cluster_state(plan.state, other)),
    });
    out
}

fn report(plan: &Plan<'_>) -> Report {
    let mut items = Vec::new();
    let mut item = |key: &'static str, value_si: f64, provenance: Provenance| {
        items.push((
            MessageKey::from_static(key),
            Quantity {
                value_si,
                unit: Unit::M,
                provenance,
            },
        ));
    };
    if let Some(d) = plan.distance_m {
        let provenance = Provenance::Derived {
            model: ModelId(MODEL_GEOMETRY.to_owned()),
            inputs: Vec::new(),
        };
        item(super::tidal_warning::DISTANCE_KEY, d, provenance);
    }
    if let Some(a) = plan.limit_m {
        let provenance = Provenance::Estimated {
            model: ModelId(MODEL_ROCHE.to_owned()),
        };
        item(super::tidal_warning::LIMIT_KEY, a, provenance);
    }
    let mut warnings = vec![MessageKey::from_static(DISPERSAL_MENTION)];
    if plan.two.is_some() {
        warnings.push(MessageKey::from_static(TWO_CLUSTERS_MENTION));
    }
    if plan.record.off_model {
        warnings.push(MessageKey::from_static(OFF_MODEL_MENTION));
    }
    Report {
        title: MessageKey::from_static(REPORT_TITLE),
        items,
        warnings,
        system: None,
    }
}

impl EventType for Disruption {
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
        let p = parse(payload)?;
        if p.primary.is_some() != (p.cause == Cause::Tide) {
            return Err(invalid(
                "rupture : `primary` accompagne la marée, et elle seule",
            ));
        }
        if p.cause != Cause::Tide
            && let Some(object) = ctx.objects.get(ObjectId(p.object))
        {
            check_dynamics(ctx, object)?;
        }
        // `single` est posé par le monde le temps d'une application, jamais saisi.
        if p.single {
            return Err(invalid("rupture : `single` ne se saisit pas"));
        }
        Ok(())
    }

    fn apply(
        &self,
        payload: &serde_json::Value,
        ctx: &EventContext<'_>,
    ) -> Result<EventOutcome, EventError> {
        let p = parse(payload)?;
        let plan = plan(ctx, &p)?;
        debug_assert!(plan.mu > 0.0 && plan.radius_m > 0.0);
        Ok(EventOutcome {
            changes: changes(ctx, &plan),
            report: Some(report(&plan)),
        })
    }

    fn record(
        &self,
        payload: &serde_json::Value,
        ctx: &EventContext<'_>,
    ) -> Option<serde_json::Value> {
        let mut p = parse(payload).ok()?;
        p.record = Some(plan(ctx, &p).ok()?.record);
        p.single = false;
        serde_json::to_value(p).ok()
    }

    fn discard_record(&self, payload: &serde_json::Value) -> Option<serde_json::Value> {
        let mut p = parse(payload).ok()?;
        p.record.take()?;
        serde_json::to_value(p).ok()
    }

    fn with_fewer_bodies(&self, payload: &serde_json::Value) -> Option<serde_json::Value> {
        let mut p = parse(payload).ok()?;
        p.single = true;
        serde_json::to_value(p).ok()
    }

    fn system_marks(&self, payload: &serde_json::Value, ctx: &EventContext<'_>) -> SystemMarks {
        let Ok(plan) = parse(payload).and_then(|p| plan(ctx, &p)) else {
            return SystemMarks::default();
        };
        let of = plan.object.id;
        let mut fates = vec![(of, BodyFate::Disrupted)];
        if let Some((fragment, ..)) = &plan.two {
            fates.push((*fragment, BodyFate::Fragment { of }));
        }
        SystemMarks {
            cause: Some(SystemCause::Disruption),
            fates,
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

/// Qui est rompu, qui est averti (EVA § 2.1).
#[derive(Debug, Clone, Copy, Default)]
pub struct TidalRules;

impl TidalPolicy for TidalRules {
    fn on_entry(
        &self,
        objects: &ObjectStore,
        primary: ObjectId,
        secondary: ObjectId,
    ) -> TidalAction {
        match objects.get(secondary) {
            // Un reste n'est ni rompu ni averti (EVA § 2.1).
            Some(o) if o.category.0 == DEBRIS_CLUSTER_ID || is_remnant(&o.category) => {
                TidalAction::Ignore
            }
            Some(o) if is_disruptable(o) => TidalAction::Replace {
                kind: EventKind(KIND.to_owned()),
                payload: serde_json::json!({
                    "object": secondary.0,
                    "cause": Cause::Tide,
                    "primary": primary.0,
                }),
            },
            _ => TidalAction::Warn,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_cluster_id_is_stable_and_below_the_runtime_identifiers() {
        let first = 1 << 32;
        assert_eq!(fragment_id(ObjectId(3), first).unwrap().0, (1 << 31) + 3);
        assert_eq!(
            fragment_id(ObjectId(first + 3), first).unwrap().0,
            (1 << 31) + (1 << 30) + 3
        );
        assert!(fragment_id(ObjectId(1 << 30), first).is_err());
        assert!(fragment_id(ObjectId(first + (1 << 30)), first).is_err());
    }

    #[test]
    fn a_payload_keeps_its_cause_and_refuses_unknown_fields() {
        let p = serde_json::json!({ "object": 3, "cause": "tide", "primary": 0 });
        assert_eq!(parse(&p).unwrap().cause, Cause::Tide);
        assert!(parse(&serde_json::json!({ "object": 3, "cause": "forced", "x": 1 })).is_err());
    }
}
