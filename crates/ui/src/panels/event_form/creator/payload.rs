//! Saisie du créateur vers la charge utile de `create-body` ou de `modify-body` (unités SI, plan omis s'il est celui par
//! défaut), et commande à envoyer. La charge utile envoyée est celle que l'hôte a évaluée.

use pandora_model::{Unit, keys};
use serde_json::{Map, Value, json};

use crate::creator::units::{AU_M, DEG_RAD, GM_SUN_M3_PER_S2, KM_M};
use crate::creator::{CentreChoice, CreatorKind, Linked};
use crate::ui::UiView;

use super::super::kinds;
use super::super::modify::FrameChoice;
use super::super::number::parse_number;
use super::super::refusal::{Field, FormRefusal, Reason};
use super::super::when::{self, Submission};
use super::refusal::{CreatorField, CreatorRefusal, Rule, fraction, from_core, refuse};
use super::{CreatorState, PlacementChoice};

fn rejected(refusal: CreatorRefusal) -> FormRefusal {
    FormRefusal::new(Field::Form, Reason::Creator(refusal))
}

/// Nombre fini de `text`, converti en SI.
fn si(
    state: &CreatorState,
    text: &str,
    factor: f64,
    field: CreatorField,
) -> Result<f64, FormRefusal> {
    parse_number(text)
        .map(|v| v * factor)
        .filter(|v| v.is_finite())
        .ok_or_else(|| rejected(refuse(state, field, Rule::Number)))
}

fn centre_json(centre: CentreChoice) -> Value {
    match centre {
        CentreChoice::Body(a) => json!({ "body": a.0 }),
        CentreChoice::Pair(a, b) => json!({ "pair": [a.0, b.0] }),
    }
}

fn centre(state: &CreatorState) -> Result<CentreChoice, FormRefusal> {
    state
        .centre_choice()
        .ok_or_else(|| FormRefusal::new(Field::Form, Reason::NoCentre))
}

fn orbit_json(state: &CreatorState) -> Result<Value, FormRefusal> {
    let t = &state.orbit;
    let angle = |text: &str, field| si(state, text, DEG_RAD, field);
    let mut orbit = json!({
        "center": centre_json(centre(state)?),
        "elements": {
            "semi_major_axis_m": si(state, &t.semi_major, state.distance_unit().1, CreatorField::SemiMajor)?,
            "eccentricity": si(state, &t.eccentricity, 1.0, CreatorField::Eccentricity)?,
            "inclination_rad": angle(&t.inclination, CreatorField::Inclination)?,
            "ascending_node_rad": angle(&t.node, CreatorField::Node)?,
            "arg_periapsis_rad": angle(&t.periapsis, CreatorField::Periapsis)?,
            "mean_anomaly_rad": angle(&t.anomaly, CreatorField::Anomaly)?,
        },
    });
    if let Some(plane) = state.plane {
        orbit["plane"] = json!(plane.payload_text());
    }
    Ok(orbit)
}

fn vector(
    state: &CreatorState,
    texts: &[String; 3],
    factor: f64,
    field: CreatorField,
) -> Result<[f64; 3], FormRefusal> {
    let mut out = [0.0; 3];
    for (slot, text) in out.iter_mut().zip(texts) {
        *slot = si(state, text, factor, field)?;
    }
    Ok(out)
}

/// Trajectoire d'une création.
fn trajectory(state: &CreatorState) -> Result<Value, FormRefusal> {
    if state.placement != PlacementChoice::State {
        let mut orbit = orbit_json(state)?;
        orbit["frame"] = json!("orbital");
        return Ok(orbit);
    }
    let position = vector(
        state,
        &state.position,
        state.distance_unit().1,
        CreatorField::Position,
    )?;
    let velocity = vector(state, &state.velocity, KM_M, CreatorField::Velocity)?;
    let mut out = json!({ "state": { "position_m": position, "velocity_m_per_s": velocity } });
    match state.reference {
        Some(reference) => {
            out["frame"] = json!("relative");
            out["reference"] = json!(reference.0);
        }
        None => out["frame"] = json!("barycentric"),
    }
    if let Some(plane) = state.plane {
        out["plane"] = json!(plane.payload_text());
    }
    Ok(out)
}

/// Région du centre ou de la référence ; le système solaire sans l'un ni l'autre. « Position et vitesse » sans
/// référence prend la région du centre proposé. `None` : un corps désigné n'existe plus, aucune région ne le remplace.
pub(crate) fn region(state: &CreatorState, view: &UiView<'_>) -> Option<u32> {
    let anchors = match state.placement {
        PlacementChoice::State => [state.reference.or(state.centre), None],
        _ => [state.centre, state.pair],
    };
    let regions: Option<Vec<u32>> = anchors
        .into_iter()
        .flatten()
        .map(|id| view.objects.get(id).map(|o| o.region.0))
        .collect();
    regions.map(|r| r.first().copied().unwrap_or(0))
}

fn centre_gone() -> FormRefusal {
    FormRefusal::new(Field::Form, Reason::CentreGone)
}

/// Nom saisi, dans les bornes.
fn name_of(state: &CreatorState, view: &UiView<'_>) -> Result<String, FormRefusal> {
    let name = state.name.trim();
    let max = view.event_limits.name_max_chars;
    if name.is_empty() || name.chars().count() > max {
        return Err(rejected(refuse(state, CreatorField::Name, Rule::Name(max))));
    }
    Ok(name.to_owned())
}

/// Valeurs liées déverrouillées, sous leur nom de champ.
fn unlocked_values(state: &CreatorState, body: &mut Map<String, Value>) -> Result<(), FormRefusal> {
    for &linked in state.kind.linked() {
        let Some(input) = state.linked.get(&linked).filter(|i| i.unlocked) else {
            continue;
        };
        let field = match linked {
            Linked::Radius => "radius_m",
            Linked::Temperature => "effective_temperature_k",
            Linked::Albedo => "bond_albedo",
            Linked::Rotation => "rotation_period_s",
            Linked::Obliquity => "obliquity_rad",
        };
        let value = linked_si(state, linked, &input.text)?;
        body.insert(field.into(), json!(value));
    }
    Ok(())
}

/// Charge utile de `create-system` : la distance et la longitude non saisies sont laissées à l'hôte.
fn system(state: &CreatorState, view: &UiView<'_>) -> Result<Value, FormRefusal> {
    let mut system = Map::new();
    system.insert("name".into(), json!(name_of(state, view)?));
    let solar = si(state, &state.mass, 1.0, CreatorField::Mass)?;
    system.insert("mass_solar".into(), json!(solar));
    unlocked_values(state, &mut system)?;
    let texts = &state.isolated;
    if let Some(text) = texts.typed_distance() {
        let distance = si(state, text, AU_M, CreatorField::Distance)?;
        system.insert("distance_m".into(), json!(distance));
    }
    if let Some(text) = texts.typed_longitude() {
        let longitude = si(state, text, DEG_RAD, CreatorField::Longitude)?;
        system.insert("longitude_rad".into(), json!(longitude));
    }
    let latitude = si(state, &texts.latitude, DEG_RAD, CreatorField::Latitude)?;
    system.insert("latitude_rad".into(), json!(latitude));
    Ok(Value::Object(system))
}

fn creation(state: &CreatorState, view: &UiView<'_>) -> Result<Value, FormRefusal> {
    if state.placement == PlacementChoice::Isolated {
        return system(state, view);
    }
    let name = name_of(state, view)?;
    let mut body = Map::new();
    let region = region(state, view).ok_or_else(centre_gone)?;
    body.insert("region".into(), json!(region));
    body.insert("name".into(), json!(name));
    body.insert("body".into(), json!(state.kind.payload_text()));
    match state.kind {
        CreatorKind::Star => {
            let solar = si(state, &state.mass, 1.0, CreatorField::Mass)?;
            body.insert("mass_solar".into(), json!(solar));
        }
        CreatorKind::Planet => {
            let kg_per_unit = state.kind.mass_kg_per_unit(view.g_m3_per_kg_s2);
            let kg = si(state, &state.mass, kg_per_unit, CreatorField::Mass)?;
            body.insert("mass_kg".into(), json!(kg));
            let ice = si(state, &state.ice, 1.0, CreatorField::Ice)?;
            let gas = si(state, &state.gas, 1.0, CreatorField::Gas)?;
            body.insert("ice_fraction".into(), json!(fraction(ice)));
            body.insert("gas_fraction".into(), json!(fraction(gas)));
        }
    }
    unlocked_values(state, &mut body)?;
    body.insert("trajectory".into(), trajectory(state)?);
    Ok(Value::Object(body))
}

/// Valeur liée saisie, en SI. La période d'une étoile est en jours, celle d'une planète en heures.
fn linked_si(state: &CreatorState, linked: Linked, text: &str) -> Result<f64, FormRefusal> {
    let factor = state.kind.unit_factor(linked);
    si(state, text, factor, CreatorField::Linked(linked))
}

fn property(key: &str, value_si: f64, unit: Unit) -> Value {
    json!({ "key": key, "value_si": value_si, "unit": unit })
}

fn linked_unit(linked: Linked) -> Unit {
    match linked {
        Linked::Radius => Unit::M,
        Linked::Temperature => Unit::K,
        Linked::Albedo => Unit::Dimensionless,
        Linked::Rotation => Unit::S,
        Linked::Obliquity => Unit::Rad,
    }
}

/// Masse (`mass` d'une planète, `gm` d'une étoile, jamais les deux) et composition changées.
fn changed_mass(state: &CreatorState, view: &UiView<'_>) -> Result<Vec<Value>, FormRefusal> {
    let initial = state.initial();
    let mut out = Vec::new();
    if state.mass.trim() != initial.mass.trim() {
        out.push(match state.kind {
            CreatorKind::Star => {
                let gm = si(state, &state.mass, GM_SUN_M3_PER_S2, CreatorField::Mass)?;
                property(keys::GM, gm, Unit::M3PerS2)
            }
            CreatorKind::Planet => {
                let per_unit = state.kind.mass_kg_per_unit(view.g_m3_per_kg_s2);
                let kg = si(state, &state.mass, per_unit, CreatorField::Mass)?;
                property(keys::MASS, kg, Unit::Kg)
            }
        });
    }
    if state.ice.trim() != initial.ice.trim() || state.gas.trim() != initial.gas.trim() {
        let ice = si(state, &state.ice, 1.0, CreatorField::Ice)?;
        let gas = si(state, &state.gas, 1.0, CreatorField::Gas)?;
        out.push(property(
            keys::ICE_FRACTION,
            fraction(ice),
            Unit::Dimensionless,
        ));
        out.push(property(
            keys::GAS_FRACTION,
            fraction(gas),
            Unit::Dimensionless,
        ));
    }
    Ok(out)
}

/// Position et vitesse modifiées, dans le repère de la région ; un composant inchangé garde les bits de l'état publié.
fn state_change(state: &CreatorState, view: &UiView<'_>) -> Result<Option<Value>, FormRefusal> {
    if state.placement != PlacementChoice::State {
        return Ok(None);
    }
    let Some(selected) = view.selected_state.filter(|_| view.selected_state_exact) else {
        return Ok(None);
    };
    let initial = state.initial();
    if state.position == initial.position && state.velocity == initial.velocity {
        return Ok(None);
    }
    let helio = selected
        .heliocentric
        .filter(|_| state.frame == FrameChoice::Primary);
    let mut position = selected.local.position_m;
    let mut velocity = selected.local.velocity_m_per_s;
    for i in 0..3 {
        if state.position[i] != initial.position[i] {
            let entered = si(
                state,
                &state.position[i],
                state.distance_unit().1,
                CreatorField::Position,
            )?;
            position[i] = entered + helio.map_or(0.0, |h| position[i] - h.position_m[i]);
        }
        if state.velocity[i] != initial.velocity[i] {
            let entered = si(state, &state.velocity[i], KM_M, CreatorField::Velocity)?;
            velocity[i] = entered + helio.map_or(0.0, |h| velocity[i] - h.velocity_m_per_s[i]);
        }
    }
    Ok(Some(
        json!({ "position_m": position, "velocity_m_per_s": velocity }),
    ))
}

fn modification(state: &CreatorState, view: &UiView<'_>) -> Result<Value, FormRefusal> {
    let object = state
        .modify
        .ok_or_else(|| FormRefusal::new(Field::Target, Reason::NoTarget))?;
    let initial = state.initial();
    let mut properties = changed_mass(state, view)?;
    let mut lock = Vec::new();
    let mut tilt_changed = false;
    for &linked in state.kind.linked() {
        let Some(now) = state.linked.get(&linked) else {
            continue;
        };
        let before = initial.linked.get(&linked).cloned().unwrap_or_default();
        let changed = if now.unlocked {
            !before.unlocked || now.text.trim() != before.text.trim()
        } else {
            before.unlocked
        };
        if !changed {
            continue;
        }
        tilt_changed |= linked == Linked::Obliquity;
        if now.unlocked {
            let value = linked_si(state, linked, &now.text)?;
            properties.push(property(linked.key(), value, linked_unit(linked)));
        } else {
            lock.push(linked.key());
        }
    }
    let mut payload = json!({ "object": object.0 });
    if !properties.is_empty() {
        payload["properties"] = Value::Array(properties);
    }
    if !lock.is_empty() {
        payload["lock"] = json!(lock);
    }
    if state.orbit_changed() {
        region(state, view).ok_or_else(centre_gone)?;
        payload["orbit"] = orbit_json(state)?;
    } else {
        if let Some(value) = state_change(state, view)? {
            payload["state"] = value;
        }
        // Sans `orbit`, un changement d'inclinaison exige son repère (CRA § 5 étape 5).
        if tilt_changed {
            payload["tilt"] = match state.declared_centre() {
                Some(c) => json!({ "center": centre_json(c) }),
                None => json!({}),
            };
        }
    }
    if payload.as_object().is_some_and(|o| o.len() == 1) {
        return Err(FormRefusal::new(Field::Form, Reason::NothingChanged));
    }
    Ok(payload)
}

/// La saisie, ou le refus local d'un champ illisible.
pub fn build(state: &CreatorState, view: &UiView<'_>) -> Result<Value, FormRefusal> {
    match state.modify {
        None => creation(state, view),
        Some(_) => modification(state, view),
    }
}

/// Commande à envoyer : la charge utile évaluée par l'hôte, à la date choisie.
///
/// # Errors
/// Refus local, pause requise, calcul perdu, `Pending` tant que la réponse n'est pas arrivée, ou refus du noyau (TX-19).
pub fn submission(state: &CreatorState, view: &UiView<'_>) -> Result<Submission, FormRefusal> {
    let payload = build(state, view)?;
    let timing = when::resolve(&state.when, view)?;
    // Avant toute attente : le temps qui défile changerait la saisie à chaque réponse.
    if state.modify.is_some() {
        if payload.get("state").is_some() {
            when::require_paused(timing, view)?;
        }
        let follows = payload.get("orbit").is_some() && state.wanted_current_orbit().is_some();
        if follows && !view.paused {
            return Err(FormRefusal::new(Field::Form, Reason::PauseForState));
        }
    }
    if state.evaluator_lost {
        return Err(FormRefusal::new(Field::Form, Reason::EvaluatorLost));
    }
    let pending = || FormRefusal::new(Field::Form, Reason::Pending);
    let assessment = state.current_assessment().ok_or_else(pending)?;
    let assessed = match &assessment.result {
        Ok(assessed) => assessed,
        Err(core) => return Err(rejected(from_core(state, view, core))),
    };
    Ok(Submission {
        kind: match (state.modify, state.placement) {
            (Some(_), _) => kinds::MODIFY_BODY,
            (None, PlacementChoice::Isolated) => kinds::CREATE_SYSTEM,
            (None, _) => kinds::CREATE_BODY,
        },
        payload: assessed.payload.clone(),
        timing,
    })
}
