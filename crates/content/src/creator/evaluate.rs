//! Évaluation d'une saisie AVANT validation (spec 005 P1 à P3, EF-49, EF-50, EF-53) : des données, aucun texte. Elle part
//! de l'état courant du monde (le [`EventContext`]) et de la fonction de pose du produit (G-6). Rien n'est modifié.

use pandora_events::{Change, EventContext, EventError, EventType};
use pandora_model::{DynamicsRole, EmissionModel, ObjectId, PropertyKey, keys};

use super::dissolution::dissolution_of;
use super::input::{CentreRef, NewBody};
use super::pose::{PosedBody, pose_new_body};
use super::scene::system_bodies;
use super::values::{Laws, defaults, is_creator_body, value_of};
use super::visitor::VisitorPose;
use super::{
    Host, Stability, SystemBody, ThroughputInput, assess_stability, equilibrium_temperature_k,
    estimate_years_per_s, exceeds_cohesion_limit, is_moon, warns_slowdown,
};
use crate::categories::is_stellar;
use crate::events::ModifyBody;
use crate::events::modify;
use crate::events::spawn;

/// Bornes de la table mesurée de D160 (CRA § 7), K : hors d'elles, l'éclat d'une étoile est extrapolé (TX-14).
pub const PHOTOMETRY_TABLE_MIN_K: f64 = 2_800.0;
pub const PHOTOMETRY_TABLE_MAX_K: f64 = 44_900.0;

/// Ce que le formulaire affiche avant validation.
#[derive(Debug, Clone, PartialEq)]
pub struct Evaluation {
    /// L'astre tel qu'il serait : grandeurs, provenances (marques), état, plan, défauts.
    pub body: PosedBody,
    /// Température d'équilibre, K (TX-15) ; `None` : étoile, ou aucune étoile dans la région.
    pub equilibrium_temperature_k: Option<f64>,
    /// Avertissements S-1 à S-7 (TX-07) et astres non évalués (TX-08).
    pub stability: Stability,
    /// Débit estimé, années simulées par seconde (TX-09).
    pub years_per_s: f64,
    pub warns_slowdown: bool,
    pub is_moon: bool,
    /// Planètes dont le système de lunes serait dissous à `t_e` (TX-10).
    pub intruded_systems: Vec<ObjectId>,
    /// Rotation plus rapide que la limite de cohésion (TX-18).
    pub exceeds_cohesion_limit: bool,
    /// Température d'étoile hors de la table d'éclat (TX-14).
    pub temperature_outside_photometry_table: bool,
}

/// Température d'équilibre d'un corps d'albédo `bond_albedo` à `position_m`, éclairé par les étoiles de sa région.
pub(super) fn equilibrium_at(
    ctx: &EventContext<'_>,
    skip: ObjectId,
    region: pandora_model::RegionId,
    bond_albedo: f64,
    position_m: [f64; 3],
) -> Option<f64> {
    let stars: Vec<_> = ctx
        .objects
        .iter()
        .filter(|o| o.id != skip && o.region == region)
        .filter_map(|o| {
            let emission = EmissionModel::of(o)?.at(ctx.t_tdb_s);
            let at = ctx.states.state(o.id)?.position_m;
            let d: [f64; 3] = std::array::from_fn(|k| at[k] - position_m[k]);
            Some((emission, (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()))
        })
        .collect();
    equilibrium_temperature_k(bond_albedo, &stars)
}

/// Température d'équilibre d'un corps existant à `ctx.t_tdb_s` (panneau) ; `None` sans albédo de Bond ou sans étoile.
pub fn equilibrium_temperature_of(id: ObjectId, ctx: &EventContext<'_>) -> Option<f64> {
    let object = ctx.objects.get(id)?;
    let albedo = value_of(object, keys::BOND_ALBEDO)?;
    let position = ctx.states.state(id)?.position_m;
    equilibrium_at(ctx, id, object.region, albedo, position)
}

fn test_mass_count(ctx: &EventContext<'_>) -> usize {
    ctx.objects
        .iter()
        .filter(|o| {
            ctx.categories
                .get(&o.category)
                .is_some_and(|c| c.dynamics_role() == DynamicsRole::TestMass)
        })
        .count()
}

/// `creates` : la saisie ajoute un corps.
fn evaluate(body: PosedBody, ctx: &EventContext<'_>, creates: bool) -> Evaluation {
    let object = &body.object;
    let value = |key: &str| value_of(object, key).unwrap_or(0.0);
    let posed = SystemBody {
        id: object.id,
        gm_m3_per_s2: value(keys::GM),
        radius_m: value(keys::RADIUS),
        state: body.state,
        changed: true,
        centre: body.centre,
    };
    let massive = ctx
        .categories
        .get(&object.category)
        .is_some_and(|c| c.dynamics_role() == DynamicsRole::Massive);
    let mut system = if massive {
        system_bodies(ctx, &posed, object.region)
    } else {
        Vec::new()
    };
    let live = if massive {
        ctx.states.live_moon_systems()
    } else {
        Vec::new()
    };
    let dissolution = dissolution_of(&system, &live, ctx.states.primary(object.region));
    // Les lunes d'un système dissous entrent dans le calcul d'un seul bloc ; celles d'un système qui reste n'y sont pas.
    for b in &mut system {
        b.changed |= dissolution.released.contains(&b.id);
    }
    let block: Vec<SystemBody> = system
        .iter()
        .filter(|b| !dissolution.kept.contains(&b.id))
        .copied()
        .collect();
    let added_bodies = system
        .iter()
        .filter(|b| {
            ctx.objects
                .get(b.id)
                .map_or(creates, |o| o.horizons_id.is_none())
        })
        .count();
    let years_per_s = estimate_years_per_s(&ThroughputInput {
        system: &block,
        primary: ctx.states.primary(object.region),
        added_bodies,
        test_masses: test_mass_count(ctx),
    });
    let moon = is_moon(&system, object.id);
    let star = is_stellar(&object.category);
    let temperature = value_of(object, keys::EFFECTIVE_TEMPERATURE);
    Evaluation {
        equilibrium_temperature_k: value_of(object, keys::BOND_ALBEDO)
            .filter(|_| !star)
            .and_then(|a| equilibrium_at(ctx, object.id, object.region, a, body.state.position_m)),
        stability: assess_stability(&system),
        years_per_s,
        warns_slowdown: warns_slowdown(years_per_s, creates && moon),
        is_moon: moon,
        intruded_systems: dissolution.planets,
        exceeds_cohesion_limit: value_of(object, keys::ROTATION_PERIOD)
            .is_some_and(|p| exceeds_cohesion_limit(p, value(keys::RADIUS), value(keys::GM))),
        temperature_outside_photometry_table: star
            && temperature
                .is_some_and(|t| !(PHOTOMETRY_TABLE_MIN_K..=PHOTOMETRY_TABLE_MAX_K).contains(&t)),
        body,
    }
}

/// Ce que le formulaire d'un visiteur inventé affiche avant validation.
#[derive(Debug, Clone, PartialEq)]
pub struct VisitorEvaluation {
    /// L'astre tel que `spawn-body` le créerait, avec les avertissements d'EF-50 d'un astre créé (`stability`,
    /// `warns_slowdown`, `intruded_systems`).
    pub evaluation: Evaluation,
    pub pose: VisitorPose,
    pub massive: bool,
}

/// Évalue la charge utile de `spawn-body` d'un visiteur ; `object` est remplacé par un identifiant libre.
///
/// # Errors
/// Le refus même que `spawn-body` opposerait.
pub fn evaluate_visitor(
    payload: &serde_json::Value,
    ctx: &EventContext<'_>,
) -> Result<VisitorEvaluation, EventError> {
    let mut with_id = payload.clone();
    if let Some(fields) = with_id.as_object_mut() {
        let free = ctx.objects.next_id().0.max(ctx.first_runtime_object_id);
        fields.insert("object".to_owned(), free.into());
    }
    let payload = spawn::parse(&with_id)?;
    let (object, pose) = spawn::posed_visitor(&payload, ctx)?;
    let massive = spawn::is_massive(payload.kind, payload.mass_kg);
    let body = PosedBody {
        object,
        state: pose.state,
        plane: None,
        centre: None,
        defaults: Vec::new(),
    };
    Ok(VisitorEvaluation {
        evaluation: evaluate(body, ctx, true),
        pose,
        massive,
    })
}

/// Évalue un astre à créer. `input.object` est remplacé par un identifiant libre : le formulaire n'a pas à le connaître.
///
/// # Errors
/// Le refus même que `create-body` opposerait (CA-174).
pub fn evaluate_new_body(
    input: &NewBody,
    ctx: &EventContext<'_>,
) -> Result<Evaluation, EventError> {
    let input = NewBody {
        object: ctx.objects.next_id().0.max(ctx.first_runtime_object_id),
        ..input.clone()
    };
    Ok(evaluate(pose_new_body(&input, ctx)?, ctx, true))
}

/// L'astre tel qu'une charge utile de `modify-body` le laisserait : les changements de `apply` eux-mêmes (G-6).
///
/// # Errors
/// Celles de `modify-body`.
pub fn pose_modification(
    payload: &modify::Payload,
    ctx: &EventContext<'_>,
) -> Result<PosedBody, EventError> {
    let id = ObjectId(payload.object);
    let json =
        serde_json::to_value(payload).map_err(|e| EventError::InvalidPayload(e.to_string()))?;
    let outcome = ModifyBody.apply(&json, ctx)?;
    let unknown = || EventError::Model(pandora_model::ModelError::UnknownObject(id));
    let mut object = ctx.objects.get(id).ok_or_else(unknown)?.clone();
    let mut state = ctx.states.state(id).ok_or_else(unknown)?;
    for change in outcome.changes {
        match change {
            Change::SetProperty { key, quantity, .. } => {
                object.properties.insert(key, quantity);
            }
            Change::SetState { state: next, .. } => state = next,
            Change::SetCategory { category, .. } => object.category = category,
            _ => {}
        }
    }
    let creator = is_creator_body(&object);
    let laws = creator.then(|| Laws {
        id,
        gm: value_of(&object, keys::GM).unwrap_or(0.0),
        composition: (!is_stellar(&object.category))
            .then(|| {
                let fraction = |key: &str| {
                    object
                        .properties
                        .get(&PropertyKey::new(key))
                        .map_or(0.0, |q| q.value_si)
                };
                pandora_model::Composition::new(
                    fraction(keys::ICE_FRACTION),
                    fraction(keys::GAS_FRACTION),
                )
            })
            .flatten(),
    });
    let centre = payload.orbit.map(|o| match o.center {
        CentreRef::Body(a) => Host::Body(ObjectId(a)),
        CentreRef::Pair(a, b) => Host::Pair(ObjectId(a), ObjectId(b)),
    });
    Ok(PosedBody {
        plane: payload
            .orbit
            .map(|o| o.plane)
            .or(payload.tilt.map(|t| t.plane)),
        centre,
        defaults: laws.map_or_else(Vec::new, |l| defaults(&l)),
        object,
        state,
    })
}

/// Évalue une modification.
///
/// # Errors
/// Le refus même que `modify-body` opposerait.
pub fn evaluate_modification(
    payload: &modify::Payload,
    ctx: &EventContext<'_>,
) -> Result<Evaluation, EventError> {
    Ok(evaluate(pose_modification(payload, ctx)?, ctx, false))
}
