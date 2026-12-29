//! Évaluation d'une saisie du créateur et lecture d'un astre créé : appels à `pandora_content::creator` (les fonctions de
//! l'événement, G-6) sur une vue publiée du monde, rendus en données de `pandora_ui::creator`. Aucune loi ici, aucune
//! écriture du monde.

use std::collections::BTreeSet;
use std::sync::Arc;

use pandora_content::creator::{
    Centre, CentreRef, DefaultValue, Evaluation, NewBody, OrbitElements, PHOTOMETRY_TABLE_MAX_K,
    PHOTOMETRY_TABLE_MIN_K, PLANET_EXTRAPOLATED_REASON_KEY, PlaneBasis, PosedBody, ReferencePlane,
    ValueMark, default_reference_plane, equilibrium_temperature_of, evaluate_modification,
    evaluate_new_body, exceeds_cohesion_limit, is_creator_body, is_user_set, orbit_from_state,
    reference_basis,
};
use pandora_content::creator::{
    ISOLATED_MAX_DISTANCE_M, MAX_CREATED_REGIONS, NEGLECTED_ATTRACTION_WARNING,
    isolated_required_distance_m,
};
use pandora_content::events::{
    CreateBody, ModifyBody, NewSystem, PosedSystem, evaluate_new_system, modify,
};
use pandora_content::stellar;
use pandora_data::FIRST_RUNTIME_OBJECT_ID;
use pandora_events::{EventContext, EventError, EventLog, EventType, Registries};
use pandora_model::emission::{EmissionModel, TEMPERATURE_SUN_NOMINAL_K, luminosity_w};
use pandora_model::galactic::solar_system_origin;
use pandora_model::{
    EventId, ModelError, Object, ObjectId, PropertyKey, Provenance, StateVector, UniformTint, keys,
};
use pandora_render::stars::color::blackbody_srgb_linear;
use pandora_ui::creator::{
    Assessed, BodyInfo, CentreChoice, CoreRefusal, CreatorEvaluation, CurrentAnswer, CurrentOrbit,
    DefaultMark, Draft, IsolatedPlacement, Linked, LinkedValue, PlaneChoice,
};
use pandora_world::PublishView;
use serde_json::{Value, json};

use crate::bridge::render_tint;
use crate::creator_preview::{OrbitPreview, OrbitShape, PreviewCentre};

const STAR_CATEGORY: &str = "star";

/// Appelle `f` avec le contexte d'évaluation de la vue à `t_tdb_s`.
pub fn with_context<R>(
    view: &PublishView,
    registries: &Arc<Registries>,
    t_tdb_s: f64,
    f: impl FnOnce(&EventContext<'_>) -> R,
) -> R {
    let states = view.states_at(t_tdb_s);
    f(&EventContext {
        t_tdb_s,
        event: EventId(0),
        objects: view.objects(),
        states: &states,
        categories: &registries.categories,
        first_runtime_object_id: FIRST_RUNTIME_OBJECT_ID,
        known_message_keys: &[],
    })
}

fn value(object: &Object, key: &str) -> Option<f64> {
    object
        .properties
        .get(&PropertyKey::new(key))
        .map(|q| q.value_si)
}

fn effective(p: &Provenance) -> &Provenance {
    match p {
        Provenance::Modified {
            rule: Some(rule), ..
        } => effective(rule),
        other => other,
    }
}

fn user_set(object: &Object, key: &str) -> bool {
    object
        .properties
        .get(&PropertyKey::new(key))
        .is_some_and(|q| is_user_set(&q.provenance))
}

fn plane_of(plane: ReferencePlane) -> PlaneChoice {
    match plane {
        ReferencePlane::EclipticJ2000 => PlaneChoice::EclipticJ2000,
        ReferencePlane::CenterEquator => PlaneChoice::CenterEquator,
        ReferencePlane::Icrf => PlaneChoice::Icrf,
    }
}

fn centre_ref(centre: CentreChoice) -> CentreRef {
    match centre {
        CentreChoice::Body(a) => CentreRef::Body(a.0),
        CentreChoice::Pair(a, b) => CentreRef::Pair(a.0, b.0),
    }
}

/// `{"body": id}` ou `{"pair": [a, b]}` d'une charge utile.
fn centre_of_json(centre: &Value) -> Option<CentreChoice> {
    match serde_json::from_value::<CentreRef>(centre.clone()).ok()? {
        CentreRef::Body(a) => Some(CentreChoice::Body(ObjectId(a))),
        CentreRef::Pair(a, b) => Some(CentreChoice::Pair(ObjectId(a), ObjectId(b))),
    }
}

/// Écrit le plan par défaut (G-5) là où la saisie n'en choisit pas.
fn with_plane(frame: &mut Value, ctx: &EventContext<'_>) {
    if !frame.is_object() || frame.get("plane").is_some() {
        return;
    }
    let plane = frame
        .get("center")
        .and_then(|c| serde_json::from_value::<CentreRef>(c.clone()).ok())
        .map_or(ReferencePlane::EclipticJ2000, |c| {
            default_reference_plane(ctx, c)
        });
    frame["plane"] = json!(plane);
}

/// La charge utile complète : celle qui sera évaluée puis envoyée.
fn completed(draft: &Draft, ctx: &EventContext<'_>) -> Value {
    let mut payload = draft.payload.clone();
    let frames: &[&str] = if draft.modify.is_some() {
        &["orbit", "tilt"]
    } else {
        &["trajectory"]
    };
    for key in frames {
        if let Some(frame) = payload.get_mut(*key) {
            with_plane(frame, ctx);
        }
    }
    payload
}

fn refusal_of(error: EventError) -> CoreRefusal {
    match error {
        EventError::OutOfBounds { quantity, value } => CoreRefusal::OutOfBounds { quantity, value },
        EventError::Model(ModelError::OutOfRange { key, .. }) if key.0 == keys::GAS_FRACTION => {
            CoreRefusal::FractionSum
        }
        other => {
            log::debug!("saisie du créateur refusée : {other:?}");
            CoreRefusal::Other(format!("{other:?}"))
        }
    }
}

fn evaluate(
    draft: &Draft,
    payload: &Value,
    ctx: &EventContext<'_>,
) -> Result<Evaluation, EventError> {
    let invalid = |e: serde_json::Error| EventError::InvalidPayload(e.to_string());
    if draft.modify.is_some() {
        let input: modify::Payload = serde_json::from_value(payload.clone()).map_err(invalid)?;
        evaluate_modification(&input, ctx)
    } else {
        let mut with_id = payload.clone();
        with_id["object"] = json!(FIRST_RUNTIME_OBJECT_ID);
        let input: NewBody = serde_json::from_value(with_id).map_err(invalid)?;
        evaluate_new_body(&input, ctx)
    }
}

fn linked_values(body: &PosedBody) -> Vec<LinkedValue> {
    let linked_of = |key: &str| {
        [
            Linked::Radius,
            Linked::Temperature,
            Linked::Albedo,
            Linked::Rotation,
            Linked::Obliquity,
        ]
        .into_iter()
        .find(|l| l.key() == key)
    };
    let mark = |d: DefaultValue| match d.mark {
        ValueMark::Law => DefaultMark::Law,
        ValueMark::Extrapolated => DefaultMark::Extrapolated,
        ValueMark::Convention => DefaultMark::Convention,
    };
    body.defaults
        .iter()
        .filter_map(|(key, default)| {
            Some(LinkedValue {
                linked: linked_of(key)?,
                value_si: value(&body.object, key)?,
                mark: mark(*default),
            })
        })
        .collect()
}

/// Étoiles créées de la région de `object`, et leur rayon ou température hors modèle (TX-03).
fn off_model_inputs(object: &Object, ctx: &EventContext<'_>) -> Vec<(ObjectId, String)> {
    ctx.objects
        .iter()
        .filter(|o| o.id != object.id && o.region == object.region && is_creator_body(o))
        .filter(|o| EmissionModel::of(o).is_some())
        .flat_map(|o| {
            [keys::RADIUS, keys::EFFECTIVE_TEMPERATURE]
                .into_iter()
                .filter(|k| user_set(o, k))
                .map(|k| (o.id, k.to_owned()))
        })
        .collect()
}

/// Pôle d'un centre : éléments de rotation d'un corps réel, grandeurs d'un corps créé.
fn pole_of(ctx: &EventContext<'_>, id: ObjectId) -> Option<(f64, f64)> {
    let object = ctx.objects.get(id)?;
    if object.horizons_id.is_some() {
        return ctx.states.pole_radec_rad(id);
    }
    Some((
        value(object, keys::POLE_RIGHT_ASCENSION)?,
        value(object, keys::POLE_DECLINATION)?,
    ))
}

fn basis_of(ctx: &EventContext<'_>, centre: CentreRef, plane: ReferencePlane) -> PlaneBasis {
    let pole = match centre {
        CentreRef::Body(id) => pole_of(ctx, ObjectId(id)),
        CentreRef::Pair(..) => None,
    };
    reference_basis(plane, pole).1
}

/// État et GM du centre à l'instant du contexte.
fn centre_state(ctx: &EventContext<'_>, centre: CentreRef) -> Option<Centre> {
    let one = |id: u64| {
        let id = ObjectId(id);
        let state: StateVector = ctx.states.state(id)?;
        Some(Centre {
            position_m: state.position_m,
            velocity_m_per_s: state.velocity_m_per_s,
            gm_m3_per_s2: value(ctx.objects.get(id)?, keys::GM).unwrap_or(0.0),
        })
    };
    match centre {
        CentreRef::Body(a) => one(a),
        CentreRef::Pair(a, b) => Some(Centre::pair(&one(a)?, &one(b)?)),
    }
}

/// Corps que suit l'aperçu d'un placement par position et vitesse : le corps de référence d'une création, le primaire
/// de la région pour une modification.
fn state_reference(
    draft: &Draft,
    body: &PosedBody,
    payload: &Value,
    ctx: &EventContext<'_>,
) -> Option<ObjectId> {
    if draft.modify.is_some() {
        payload.get("state").filter(|s| !s.is_null())?;
        ctx.states
            .primary(body.object.region)
            .filter(|id| *id != body.object.id)
    } else {
        payload
            .get("trajectory")?
            .get("reference")?
            .as_u64()
            .map(ObjectId)
    }
}

/// Géométrie de l'aperçu : la ligne des éléments saisis, ou l'astre seul sans orbite.
fn preview_of(
    draft: &Draft,
    body: &PosedBody,
    payload: &Value,
    ctx: &EventContext<'_>,
) -> OrbitPreview {
    let orbit = payload
        .get("orbit")
        .or_else(|| payload.get("trajectory"))
        .and_then(|frame| {
            let centre: CentreRef = serde_json::from_value(frame.get("center")?.clone()).ok()?;
            let plane: ReferencePlane = serde_json::from_value(frame.get("plane")?.clone()).ok()?;
            let elements: OrbitElements =
                serde_json::from_value(frame.get("elements")?.clone()).ok()?;
            let shape = OrbitShape {
                centre_gm_m3_per_s2: centre_state(ctx, centre)?.gm_m3_per_s2,
                body_gm_m3_per_s2: value(&body.object, keys::GM)?,
                plane: basis_of(ctx, centre, plane),
                elements,
            };
            Some((centre, shape, shape.body(ctx.t_tdb_s)?))
        });
    let body_radius_m = value(&body.object, keys::RADIUS).unwrap_or(0.0);
    let without_line = |centre, body_from_centre_m| OrbitPreview {
        revision: 0,
        centre,
        closed: true,
        points_from_centre_m: Vec::new().into(),
        body_from_centre_m,
        body_radius_m,
    };
    if let Some((centre, shape, offset)) = orbit {
        return OrbitPreview {
            closed: true,
            points_from_centre_m: shape.points(ctx.t_tdb_s).into(),
            ..without_line(
                match centre {
                    CentreRef::Body(a) => PreviewCentre::Body(ObjectId(a)),
                    CentreRef::Pair(a, b) => PreviewCentre::Pair(ObjectId(a), ObjectId(b)),
                },
                offset,
            )
        };
    }
    let followed = state_reference(draft, body, payload, ctx)
        .and_then(|id| Some((id, ctx.states.state(id)?.position_m)));
    match followed {
        Some((id, at)) => without_line(
            PreviewCentre::Body(id),
            std::array::from_fn(|k| body.state.position_m[k] - at[k]),
        ),
        // Sans corps à suivre : l'origine de la région comme centre garde la position posée au bit près.
        None => {
            let origin = ctx
                .states
                .regions()
                .iter()
                .find(|r| r.id == body.object.region)
                .map_or_else(solar_system_origin, |r| r.origin);
            without_line(PreviewCentre::Fixed(origin), body.state.position_m)
        }
    }
}

/// Orbite actuelle de `id` autour de `centre`, dans le plan choisi ou le plan par défaut ; « non liée » sinon.
fn current_orbit(
    id: ObjectId,
    centre: CentreChoice,
    plane: Option<PlaneChoice>,
    ctx: &EventContext<'_>,
) -> CurrentAnswer {
    let reference = centre_ref(centre);
    let plane = plane.map_or_else(
        || default_reference_plane(ctx, reference),
        |choice| match choice {
            PlaneChoice::EclipticJ2000 => ReferencePlane::EclipticJ2000,
            PlaneChoice::CenterEquator => ReferencePlane::CenterEquator,
            PlaneChoice::Icrf => ReferencePlane::Icrf,
        },
    );
    let bound = || {
        let elements = orbit_from_state(
            &centre_state(ctx, reference)?,
            value(ctx.objects.get(id)?, keys::GM)?,
            &basis_of(ctx, reference, plane),
            &ctx.states.state(id)?,
            ctx.t_tdb_s,
        )
        .ok()?;
        Some(CurrentOrbit {
            centre,
            plane: plane_of(plane),
            semi_major_axis_m: elements.semi_major_axis_m,
            eccentricity: elements.eccentricity,
            inclination_rad: elements.inclination_rad,
            ascending_node_rad: elements.ascending_node_rad,
            arg_periapsis_rad: elements.arg_periapsis_rad,
            mean_anomaly_rad: elements.mean_anomaly_rad,
        })
    };
    bound()
        .filter(|o| o.eccentricity < 1.0 && o.semi_major_axis_m > 0.0)
        .map_or(CurrentAnswer::Unbound(centre), CurrentAnswer::Bound)
}

/// Avertissements qui existeraient sans la saisie : ceux d'un monde où l'on ajoute, très loin, un corps de 1 kg. Le
/// noyau lit le système comme pour l'événement ; ce corps témoin ne perturbe rien et ses propres lignes sont écartées.
struct Baseline {
    warnings: Vec<(u8, Vec<ObjectId>)>,
    not_evaluated: Vec<ObjectId>,
}

/// Position du corps témoin, m : au bout du domaine admis.
const WITNESS_DISTANCE_M: f64 = 9.0e14;

fn sorted(mut ids: Vec<ObjectId>) -> Vec<ObjectId> {
    ids.sort();
    ids
}

fn baseline(region: u32, ctx: &EventContext<'_>) -> Option<Baseline> {
    let witness: NewBody = serde_json::from_value(json!({
        "object": FIRST_RUNTIME_OBJECT_ID,
        "region": region,
        "name": "witness",
        "body": "planet",
        "mass_kg": 1.0,
        "ice_fraction": 0.0,
        "gas_fraction": 0.0,
        "trajectory": {
            "frame": "barycentric",
            "state": {
                "position_m": [0.0, 0.0, WITNESS_DISTANCE_M],
                "velocity_m_per_s": [0.0, 0.0, 0.0],
            },
        },
    }))
    .ok()?;
    let evaluation = evaluate_new_body(&witness, ctx).ok()?;
    Some(Baseline {
        warnings: evaluation
            .stability
            .warnings
            .iter()
            .map(|w| (w.criterion as u8 + 1, sorted(w.bodies.clone())))
            .collect(),
        not_evaluated: evaluation.stability.not_evaluated,
    })
}

/// Ne garde que ce que la saisie cause : les lignes qui citent l'astre saisi, et celles qui n'existaient pas sans lui.
fn caused_by_input(out: Assessed, region: u32, ctx: &EventContext<'_>) -> Assessed {
    let Some(posed) = out.body else {
        return out;
    };
    let foreign = out.warnings.iter().any(|(_, b)| !b.contains(&posed))
        || out.not_evaluated.iter().any(|id| *id != posed);
    let Some(before) = foreign.then(|| baseline(region, ctx)).flatten() else {
        return out;
    };
    let warnings = out
        .warnings
        .iter()
        .filter(|(criterion, bodies)| {
            bodies.contains(&posed)
                || !before
                    .warnings
                    .contains(&(*criterion, sorted(bodies.clone())))
        })
        .cloned()
        .collect();
    let not_evaluated = out
        .not_evaluated
        .iter()
        .copied()
        .filter(|id| *id == posed || !before.not_evaluated.contains(id))
        .collect();
    Assessed {
        warnings,
        not_evaluated,
        ..out
    }
}

/// Teinte du corps noir à `temperature_k`, ramenée à un canal maximal de 1 (comme le catalogue d'étoiles).
fn star_colour(temperature_k: f64) -> [f32; 3] {
    let rgb = blackbody_srgb_linear(temperature_k);
    let max = rgb[0].max(rgb[1]).max(rgb[2]);
    rgb.map(|c| (c / max) as f32)
}

/// Couleur unie que Pandora donne à l'astre : corps noir d'une étoile, teinte d'ADR-0032 d'une planète.
fn colour_of(object: &Object) -> Option<[f32; 3]> {
    if object.category.0 == STAR_CATEGORY {
        value(object, keys::EFFECTIVE_TEMPERATURE).map(star_colour)
    } else {
        UniformTint::of(object).map(|tint| render_tint(tint).reflectance())
    }
}

/// TX-13 : le rapport que l'événement rendrait porte-t-il l'avertissement ? Le calcul est celui de `create-body` et de
/// `modify-body`, sans rien écrire.
fn neglects_attraction(
    draft: &Draft,
    region: u32,
    payload: &Value,
    ctx: &EventContext<'_>,
) -> bool {
    if region == 0 {
        return false;
    }
    let outcome = if draft.modify.is_some() {
        ModifyBody.apply(payload, ctx)
    } else {
        let mut with_id = payload.clone();
        with_id["object"] = json!(ctx.objects.next_id().0.max(FIRST_RUNTIME_OBJECT_ID));
        CreateBody.apply(&with_id, ctx)
    };
    outcome.ok().and_then(|o| o.report).is_some_and(|report| {
        report
            .warnings
            .iter()
            .any(|w| w.0 == NEGLECTED_ATTRACTION_WARNING)
    })
}

fn assessed(
    draft: &Draft,
    payload: Value,
    evaluation: Evaluation,
    ctx: &EventContext<'_>,
) -> (Assessed, OrbitPreview) {
    let body = &evaluation.body;
    let object = &body.object;
    let preview = preview_of(draft, body, &payload, ctx);
    let luminosity = (object.category.0 == STAR_CATEGORY)
        .then(|| {
            Some(luminosity_w(
                value(object, keys::RADIUS)?,
                value(object, keys::EFFECTIVE_TEMPERATURE)?,
            ))
        })
        .flatten();
    let off_model_stars = if evaluation.equilibrium_temperature_k.is_some() {
        let mut ids: Vec<ObjectId> = off_model_inputs(object, ctx)
            .into_iter()
            .map(|(id, _)| id)
            .collect();
        ids.dedup();
        ids
    } else {
        Vec::new()
    };
    let payload_sent = payload.clone();
    let out = Assessed {
        plane: body.plane.map(plane_of),
        values: linked_values(body),
        luminosity_w: luminosity,
        colour_linear_srgb: colour_of(object),
        reference_colour_linear_srgb: (object.category.0 == STAR_CATEGORY)
            .then(|| star_colour(TEMPERATURE_SUN_NOMINAL_K)),
        equilibrium_temperature_k: evaluation.equilibrium_temperature_k,
        off_model_stars,
        warnings: evaluation
            .stability
            .warnings
            .iter()
            .map(|w| (w.criterion as u8 + 1, w.bodies.clone()))
            .collect(),
        not_evaluated: evaluation.stability.not_evaluated.clone(),
        years_per_s: evaluation.years_per_s,
        warns_slowdown: evaluation.warns_slowdown,
        intruded_systems: evaluation.intruded_systems.clone(),
        exceeds_cohesion_limit: evaluation.exceeds_cohesion_limit,
        temperature_outside_photometry_table: evaluation.temperature_outside_photometry_table,
        preview: true,
        body: Some(object.id),
        payload,
        isolated: None,
        neglected_attraction: neglects_attraction(draft, object.region.0, &payload_sent, ctx),
    };
    (caused_by_input(out, object.region.0, ctx), preview)
}

/// Directions essayées, dans l'ordre, pour un système dont la longitude n'est pas saisie.
const PROPOSED_LONGITUDES_DEG: [f64; 4] = [0.0, 90.0, 180.0, 270.0];

/// Une saisie de création sans trajectoire : un système isolé (`create-system`).
fn is_new_system(draft: &Draft) -> bool {
    draft.modify.is_none() && draft.payload.get("trajectory").is_none()
}

/// Le système tel que saisi ; sans longitude, la première direction que les autres systèmes laissent libre.
fn pose_system(
    input: &NewSystem,
    typed_longitude: bool,
    ctx: &EventContext<'_>,
) -> (NewSystem, Result<PosedSystem, EventError>) {
    if typed_longitude {
        return (input.clone(), evaluate_new_system(input, ctx));
    }
    let at = |degrees: f64| {
        let input = NewSystem {
            longitude_rad: degrees.to_radians(),
            ..input.clone()
        };
        let posed = evaluate_new_system(&input, ctx);
        (input, posed)
    };
    let taken = |(_, posed): &(NewSystem, Result<PosedSystem, EventError>)| matches!(posed, Err(EventError::OutOfBounds { quantity, .. }) if quantity == "system-distance");
    PROPOSED_LONGITUDES_DEG
        .into_iter()
        .map(at)
        .find(|answer| !taken(answer))
        .unwrap_or_else(|| at(PROPOSED_LONGITUDES_DEG[0]))
}

fn system_assessed(draft: &Draft, ctx: &EventContext<'_>) -> Result<Assessed, CoreRefusal> {
    let created = ctx.states.regions().iter().filter(|r| r.id.0 != 0).count();
    if created >= MAX_CREATED_REGIONS {
        return Err(CoreRefusal::TooManyRegions {
            max: MAX_CREATED_REGIONS,
        });
    }
    let input: NewSystem = serde_json::from_value(draft.payload.clone())
        .map_err(|e| CoreRefusal::Other(e.to_string()))?;
    let typed = draft.payload.get("longitude_rad").is_some();
    let (input, posed) = pose_system(&input, typed, ctx);
    let posed = posed.map_err(|error| match error {
        EventError::OutOfBounds { quantity, value } if quantity == "distance" => {
            CoreRefusal::Distance {
                value_m: value,
                min_m: isolated_required_distance_m(input.mass_solar.unwrap_or(0.0)),
                max_m: ISOLATED_MAX_DISTANCE_M,
            }
        }
        other => refusal_of(other),
    })?;
    let body = &posed.body;
    let object = &body.object;
    let mut payload = draft.payload.clone();
    payload["longitude_rad"] = json!(input.longitude_rad);
    Ok(Assessed {
        values: linked_values(body),
        luminosity_w: value(object, keys::RADIUS)
            .zip(value(object, keys::EFFECTIVE_TEMPERATURE))
            .map(|(r, t)| luminosity_w(r, t)),
        colour_linear_srgb: colour_of(object),
        reference_colour_linear_srgb: Some(star_colour(TEMPERATURE_SUN_NOMINAL_K)),
        temperature_outside_photometry_table: value(object, keys::EFFECTIVE_TEMPERATURE)
            .is_some_and(|t| !(PHOTOMETRY_TABLE_MIN_K..=PHOTOMETRY_TABLE_MAX_K).contains(&t)),
        body: Some(object.id),
        isolated: Some(IsolatedPlacement {
            distance_m: posed.distance_m,
            minimum_distance_m: posed.minimum_distance_m,
            maximum_distance_m: ISOLATED_MAX_DISTANCE_M,
            longitude_rad: input.longitude_rad,
            neglected_above_threshold: posed.neglected_above_threshold,
        }),
        payload,
        ..Assessed::default()
    })
}

/// Évalue la saisie à l'instant du contexte : la réponse, et l'aperçu si la saisie est admise.
pub fn evaluate_draft(
    draft: &Draft,
    ctx: &EventContext<'_>,
) -> (CreatorEvaluation, Option<OrbitPreview>) {
    let current_orbit = draft
        .modify
        .zip(draft.current_orbit_of)
        .map(|(id, centre)| current_orbit(id, centre, draft.current_orbit_plane, ctx));
    let (result, preview) = if draft.unchanged {
        // Rien n'est changé : ni conséquence à calculer, ni aperçu.
        let quiet = Assessed {
            payload: draft.payload.clone(),
            ..Assessed::default()
        };
        (Ok(quiet), None)
    } else if is_new_system(draft) {
        // Pas d'orbite : aucun aperçu.
        (system_assessed(draft, ctx), None)
    } else {
        let payload = completed(draft, ctx);
        match evaluate(draft, &payload, ctx) {
            Ok(evaluation) => {
                let (assessed, preview) = assessed(draft, payload, evaluation, ctx);
                (Ok(assessed), Some(preview))
            }
            Err(error) => (Err(refusal_of(error)), None),
        }
    };
    (
        CreatorEvaluation {
            revision: draft.revision,
            result,
            // L'orbite actuelle est servie même quand la saisie est refusée : elle préremplit le formulaire.
            current_orbit,
        },
        preview,
    )
}

/// Centre déclaré par le dernier événement appliqué qui a placé `id` ; `None` après une saisie par état.
fn declared_centre(
    id: ObjectId,
    log: &EventLog,
    skipped: &BTreeSet<EventId>,
    t_tdb_s: f64,
) -> Option<CentreChoice> {
    let mut placed: Vec<_> = log
        .iter()
        .filter(|e| e.epoch_tdb_s <= t_tdb_s && !skipped.contains(&e.id))
        .filter(|e| e.payload.get("object").and_then(Value::as_u64) == Some(id.0))
        .filter_map(|e| {
            let frame = match e.kind.0.as_str() {
                "create-body" => e.payload.get("trajectory"),
                "modify-body" if e.payload.get("orbit").is_some() => e.payload.get("orbit"),
                "modify-body" if e.payload.get("state").is_some_and(|s| !s.is_null()) => {
                    Some(&Value::Null)
                }
                _ => None,
            }?;
            let centre = frame.get("center").and_then(centre_of_json);
            Some(((e.epoch_tdb_s, e.seq), centre))
        })
        .collect();
    placed.sort_by(|a, b| a.0.0.total_cmp(&b.0.0).then(a.0.1.cmp(&b.0.1)));
    placed.last().and_then(|(_, centre)| *centre)
}

/// Ce qui se lit du seul objet et du journal : astre créé, valeurs fixées, extrapolées, limites. La température
/// d'équilibre vient de [`equilibrium_of`].
pub fn body_info(
    object: &Object,
    log: &EventLog,
    skipped: &BTreeSet<EventId>,
    t_tdb_s: f64,
) -> BodyInfo {
    let unknown = BodyInfo::unknown(object.id);
    if !is_creator_body(object) {
        return unknown;
    }
    let star = object.category.0 == STAR_CATEGORY;
    let linked = if star {
        pandora_content::creator::STAR_LINKED_KEYS.as_slice()
    } else {
        pandora_content::creator::PLANET_LINKED_KEYS.as_slice()
    };
    let extrapolated = |key: &&str| {
        object
            .properties
            .get(&PropertyKey::new(key))
            .is_some_and(|q| {
                matches!(effective(&q.provenance), Provenance::Speculative { reason, .. }
                if reason.0 == PLANET_EXTRAPOLATED_REASON_KEY
                    || reason.0 == stellar::EXTRAPOLATED_REASON_KEY)
            })
    };
    let radius = value(object, keys::RADIUS);
    let cohesion = value(object, keys::ROTATION_PERIOD)
        .zip(radius)
        .zip(value(object, keys::GM))
        .is_some_and(|((p, r), gm)| exceeds_cohesion_limit(p, r, gm));
    BodyInfo {
        creator: true,
        user_set: linked
            .iter()
            .filter(|k| user_set(object, k))
            .map(|k| (*k).to_owned())
            .collect(),
        extrapolated: linked
            .iter()
            .filter(|k| extrapolated(k))
            .map(|k| (*k).to_owned())
            .collect(),
        exceeds_cohesion_limit: cohesion,
        temperature_outside_photometry_table: star
            && value(object, keys::EFFECTIVE_TEMPERATURE)
                .is_some_and(|t| !(PHOTOMETRY_TABLE_MIN_K..=PHOTOMETRY_TABLE_MAX_K).contains(&t)),
        centre: declared_centre(object.id, log, skipped, t_tdb_s),
        ..unknown
    }
}

/// Deux étoiles ou plus dans la région d'un corps éclairé (TX-11), lues dans le monde.
pub fn lit_by_two_stars(id: ObjectId, ctx: &EventContext<'_>) -> bool {
    ctx.objects.get(id).is_some_and(|object| {
        EmissionModel::of(object).is_none()
            && ctx
                .objects
                .iter()
                .filter(|o| o.region == object.region && EmissionModel::of(o).is_some())
                .take(2)
                .count()
                == 2
    })
}

/// Température d'équilibre d'un corps et ses entrées hors modèle.
#[derive(Debug, Clone, PartialEq)]
pub struct Equilibrium {
    pub object: ObjectId,
    pub temperature_k: Option<f64>,
    pub off_model_inputs: Vec<(ObjectId, String)>,
}

pub fn equilibrium_of(id: ObjectId, ctx: &EventContext<'_>) -> Option<Equilibrium> {
    let object = ctx.objects.get(id)?;
    value(object, keys::BOND_ALBEDO)?;
    Some(Equilibrium {
        object: id,
        temperature_k: equilibrium_temperature_of(id, ctx),
        off_model_inputs: off_model_inputs(object, ctx),
    })
}
