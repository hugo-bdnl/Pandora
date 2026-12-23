//! Lecture du monde à `t_e` pour la pose et l'évaluation : pôle et état d'un centre, bloc massif. Tout passe par
//! [`EventContext`] : la même lecture sert à l'aperçu (vue publiée) et à `apply`.

use pandora_events::{EventContext, EventError};
use pandora_model::{
    DynamicsRole, EmissionModel, ModelError, Object, ObjectId, Provenance, RegionId, keys,
};

use super::input::CentreRef;
use super::placement::{
    Centre, CentreKind, PlaneBasis, ReferencePlane, default_plane, reference_basis,
};
use super::system::{Host, SystemBody};
use super::values::value_of;

fn unknown(id: u64) -> EventError {
    EventError::Model(ModelError::UnknownObject(ObjectId(id)))
}

fn is_massive(ctx: &EventContext<'_>, object: &Object) -> bool {
    ctx.categories
        .get(&object.category)
        .is_some_and(|c| c.dynamics_role() == DynamicsRole::Massive)
}

/// `(α0, δ0)` du corps à `t_e` : grandeurs d'un corps créé, éléments de rotation d'un corps réel.
fn pole_of(ctx: &EventContext<'_>, id: ObjectId) -> Option<(f64, f64)> {
    let object = ctx.objects.get(id)?;
    if object.horizons_id.is_some() {
        return ctx.states.pole_radec_rad(id);
    }
    Some((
        value_of(object, keys::POLE_RIGHT_ASCENSION)?,
        value_of(object, keys::POLE_DECLINATION)?,
    ))
}

/// Un corps massif de la région, avec son état à `t_e`.
fn massive_centre(ctx: &EventContext<'_>, region: RegionId, id: u64) -> Result<Centre, EventError> {
    let object = ctx.objects.get(ObjectId(id)).ok_or_else(|| unknown(id))?;
    if object.region != region {
        return Err(EventError::InvalidPayload(
            "le centre et le corps sont dans la même région".to_owned(),
        ));
    }
    if !is_massive(ctx, object) {
        return Err(EventError::InvalidPayload(
            "le centre d'une orbite est un corps massif".to_owned(),
        ));
    }
    let state = ctx.states.state(object.id).ok_or_else(|| unknown(id))?;
    Ok(Centre {
        position_m: state.position_m,
        velocity_m_per_s: state.velocity_m_per_s,
        gm_m3_per_s2: value_of(object, keys::GM).unwrap_or(0.0),
    })
}

/// Centre d'une orbite à `t_e`, et l'hôte qu'il déclare ; `body` est le corps posé, qui n'est pas son propre centre.
pub(crate) fn resolve_centre(
    ctx: &EventContext<'_>,
    region: RegionId,
    centre: CentreRef,
    body: ObjectId,
) -> Result<(Centre, Host), EventError> {
    let not_itself = |id: u64| {
        if id == body.0 {
            Err(EventError::InvalidPayload(
                "un corps n'est pas son propre centre".to_owned(),
            ))
        } else {
            massive_centre(ctx, region, id)
        }
    };
    match centre {
        CentreRef::Body(a) => Ok((not_itself(a)?, Host::Body(ObjectId(a)))),
        CentreRef::Pair(a, b) if a != b => Ok((
            Centre::pair(&not_itself(a)?, &not_itself(b)?),
            Host::Pair(ObjectId(a), ObjectId(b)),
        )),
        CentreRef::Pair(..) => Err(EventError::InvalidPayload(
            "une paire a deux corps distincts".to_owned(),
        )),
    }
}

/// Centre d'un repère d'inclinaison (CRA § 5 étape 5) : `None` seulement si un des corps cités a DISPARU (identifiant
/// déjà attribué, absent du magasin). Tout le reste est jugé comme le centre d'une orbite, et refusé de même.
pub(crate) fn resolve_tilt_centre(
    ctx: &EventContext<'_>,
    region: RegionId,
    centre: CentreRef,
    body: ObjectId,
) -> Result<Option<Centre>, EventError> {
    let ids = match centre {
        CentreRef::Body(a) => vec![a],
        CentreRef::Pair(a, b) => vec![a, b],
    };
    let vanished = |id: u64| {
        id != body.0 && id < ctx.objects.next_id().0 && ctx.objects.get(ObjectId(id)).is_none()
    };
    let distinct = !matches!(centre, CentreRef::Pair(a, b) if a == b);
    if distinct && ids.iter().any(|id| vanished(*id)) {
        // Les corps encore là d'une paire sont jugés quand même.
        for id in ids.into_iter().filter(|id| !vanished(*id)) {
            resolve_centre(ctx, region, CentreRef::Body(id), body)?;
        }
        return Ok(None);
    }
    resolve_centre(ctx, region, centre, body).map(|(centre, _)| Some(centre))
}

/// Plan par défaut d'un centre (CRA § 4, G-5), pour le formulaire.
pub fn default_reference_plane(ctx: &EventContext<'_>, centre: CentreRef) -> ReferencePlane {
    let (kind, pole) = match centre {
        CentreRef::Pair(..) => (CentreKind::Pair, None),
        CentreRef::Body(id) => {
            let star = ctx
                .objects
                .get(ObjectId(id))
                .and_then(EmissionModel::of)
                .is_some();
            let kind = if star {
                CentreKind::Star
            } else {
                CentreKind::Body
            };
            (kind, pole_of(ctx, ObjectId(id)))
        }
    };
    default_plane(kind, pole.is_some())
}

/// Base du plan écrit dans la charge utile. `center_equator` d'un centre sans pôle est refusé : le plan écrit est le plan
/// employé.
pub(crate) fn plane_basis(
    ctx: &EventContext<'_>,
    centre: Option<CentreRef>,
    plane: ReferencePlane,
) -> Result<PlaneBasis, EventError> {
    let pole = match centre {
        Some(CentreRef::Body(id)) => pole_of(ctx, ObjectId(id)),
        _ => None,
    };
    let (used, basis) = reference_basis(plane, pole);
    if used != plane {
        return Err(EventError::InvalidPayload(
            "plan center_equator : ce centre n'a pas de pôle".to_owned(),
        ));
    }
    Ok(basis)
}

/// Un corps créé ou modifié par un événement.
fn is_changed(object: &Object) -> bool {
    let modified = |p: &Provenance| matches!(p, Provenance::Modified { .. });
    object.horizons_id.is_none()
        || modified(&object.state_provenance)
        || object.properties.values().any(|q| modified(&q.provenance))
}

/// Bloc massif de la région à `t_e`, primaire en tête, `posed` à la place du corps de même identifiant (ou ajouté).
pub(crate) fn system_bodies(
    ctx: &EventContext<'_>,
    posed: &SystemBody,
    region: RegionId,
) -> Vec<SystemBody> {
    let mut bodies: Vec<SystemBody> = ctx
        .objects
        .iter()
        .filter(|o| o.region == region && o.id != posed.id && is_massive(ctx, o))
        .filter_map(|o| {
            Some(SystemBody {
                id: o.id,
                gm_m3_per_s2: value_of(o, keys::GM)?,
                radius_m: value_of(o, keys::RADIUS).unwrap_or(0.0),
                state: ctx.states.state(o.id)?,
                changed: is_changed(o),
                centre: None,
            })
        })
        .collect();
    bodies.push(*posed);
    let primary = ctx.states.primary(region).or_else(|| {
        bodies
            .iter()
            .max_by(|a, b| a.gm_m3_per_s2.total_cmp(&b.gm_m3_per_s2))
            .map(|b| b.id)
    });
    if let Some(k) = bodies.iter().position(|b| Some(b.id) == primary) {
        bodies.swap(0, k);
    }
    bodies
}
