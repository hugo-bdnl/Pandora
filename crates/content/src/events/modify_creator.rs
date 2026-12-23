//! Partie de `modify-body` propre aux astres du créateur (ADR-0032 ; D158 : tout modifiable après création).

use pandora_events::{Change, EventContext, EventError};
use pandora_model::{Object, Original, PropertyKey, Provenance, Quantity, StateVector, Unit, keys};
use pandora_sim::constants::GRAVITATIONAL_CONSTANT_M3_PER_KG_S2 as G;

use super::modify::{Payload, PropertyChange};
use crate::bounds;
use crate::creator::scene::{plane_basis, resolve_centre, resolve_tilt_centre};
use crate::creator::values::{Tilt, Update, recompute, value_of};
use crate::creator::{TiltFrame, check_elements, state_from_orbit};

fn invalid(reason: &str) -> EventError {
    EventError::InvalidPayload(reason.to_owned())
}

/// GM demandé par `mass` ou `gm`, avec le plancher des corps massifs.
fn new_gm(properties: &[PropertyChange]) -> Result<Option<f64>, EventError> {
    let mut gm = None;
    for prop in properties {
        if prop.key != keys::MASS && prop.key != keys::GM {
            continue;
        }
        bounds::check_property_for(true, &prop.key, prop.value_si, prop.unit)?;
        if gm.is_some() {
            return Err(invalid("mass et gm désignent la même grandeur"));
        }
        gm = Some(if prop.key == keys::MASS {
            G * prop.value_si
        } else {
            prop.value_si
        });
    }
    Ok(gm)
}

/// Écriture du GM saisi, comme pour tout corps massif (ADR-0012).
fn gm_change(object: &Object, value_si: f64, ctx: &EventContext<'_>) -> Result<Change, EventError> {
    let key = PropertyKey::new(keys::GM);
    let previous = object
        .properties
        .get(&key)
        .ok_or_else(|| invalid("astre créé sans GM"))?;
    Ok(Change::SetProperty {
        id: object.id,
        key,
        quantity: Quantity {
            value_si,
            unit: Unit::M3PerS2,
            provenance: Provenance::modified(ctx.event, Original::Quantity(previous.clone()), None),
        },
    })
}

/// Nouvel état : saisi (`state`) ou par les éléments à `t_e` (`orbit`).
fn new_state(
    p: &Payload,
    object: &Object,
    gm: f64,
    ctx: &EventContext<'_>,
) -> Result<Option<StateVector>, EventError> {
    let Some(orbit) = &p.orbit else {
        return Ok(p.state);
    };
    if p.state.is_some() {
        return Err(invalid("state ou orbit, pas les deux"));
    }
    check_elements(&orbit.elements)?;
    let (centre, _) = resolve_centre(ctx, object.region, orbit.center, object.id)?;
    let basis = plane_basis(ctx, Some(orbit.center), orbit.plane)?;
    state_from_orbit(&centre, gm, &basis, &orbit.elements, ctx.t_tdb_s).map(Some)
}

/// Repère de l'inclinaison : `tilt`, sinon le centre et le plan de `orbit`. Un centre disparu laisse le plan de référence.
fn tilt_of(
    p: &Payload,
    object: &Object,
    state: Option<StateVector>,
    ctx: &EventContext<'_>,
) -> Result<Option<Tilt>, EventError> {
    let frame = p.tilt.or(p.orbit.map(|o| TiltFrame {
        center: Some(o.center),
        plane: o.plane,
    }));
    let Some(frame) = frame else {
        return Ok(None);
    };
    let state = state
        .or_else(|| ctx.states.state(object.id))
        .ok_or_else(|| invalid("état du corps illisible"))?;
    let centre = match frame.center {
        Some(c) => resolve_tilt_centre(ctx, object.region, c, object.id)?,
        None => None,
    };
    let plane = match centre {
        Some(_) => plane_basis(ctx, frame.center, frame.plane)?,
        None => crate::creator::reference_basis(frame.plane, None).1,
    };
    Ok(Some(Tilt {
        centre,
        plane,
        state,
    }))
}

fn update_of(p: &Payload, gm: Option<f64>) -> Update {
    let mut update = Update {
        gm,
        lock: p.lock.iter().cloned().collect(),
        ..Update::default()
    };
    for prop in &p.properties {
        match prop.key.as_str() {
            keys::MASS | keys::GM => {}
            keys::ICE_FRACTION => update.ice_fraction = Some(prop.value_si),
            keys::GAS_FRACTION => update.gas_fraction = Some(prop.value_si),
            key => {
                update.user.insert(key.to_owned(), prop.value_si);
            }
        }
    }
    update
}

/// Changements d'un astre du créateur : état, GM, puis ce que [`recompute`] entraîne, dans le même événement.
pub(super) fn creator_changes(
    p: &Payload,
    object: &Object,
    ctx: &EventContext<'_>,
) -> Result<Vec<Change>, EventError> {
    if p.radius_law.is_some() {
        return Err(invalid(
            "radius_law : sans objet pour un astre créé, son rayon se verrouille ou se saisit",
        ));
    }
    let gm = new_gm(&p.properties)?;
    let gm_in_force = gm
        .or_else(|| value_of(object, keys::GM))
        .ok_or_else(|| invalid("astre créé sans GM"))?;
    let state = new_state(p, object, gm_in_force, ctx)?;
    let tilt = tilt_of(p, object, state, ctx)?;
    let mut changes = Vec::new();
    if let Some(state) = state {
        changes.push(Change::SetState {
            id: object.id,
            state,
        });
    }
    if let Some(gm) = gm {
        changes.push(gm_change(object, gm, ctx)?);
    }
    changes.extend(recompute(
        object,
        &update_of(p, gm),
        tilt.as_ref(),
        ctx.t_tdb_s,
        ctx.event,
    )?);
    Ok(changes)
}
