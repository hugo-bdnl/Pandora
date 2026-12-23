//! Fonction unique « saisie → corps posé » (G-6) : `create-body` l'appelle à `apply`, l'interface pour son aperçu. Pure :
//! elle ne lit que la saisie et le contexte, ne modifie aucun monde.

use std::collections::BTreeMap;

use pandora_events::{EventContext, EventError};
use pandora_model::{
    Category, Composition, ModelError, Object, ObjectId, PropertyKey, Provenance, Quantity,
    RegionId, StateVector, Unit, keys,
};
use pandora_sim::constants::{GM_SUN_NOMINAL_M3_PER_S2, GRAVITATIONAL_CONSTANT_M3_PER_KG_S2 as G};

use super::evaluate::equilibrium_at;
use super::input::{BodyKind, NewBody, Placement};
use super::orientation::{orbit_basis, pole_from_obliquity, prime_meridian_at_creation};
use super::placement::{ReferencePlane, check_elements, state_from_orbit};
use super::scene::{plane_basis, resolve_centre};
use super::surface::{default_surface_seed, surface_quantity};
use super::system::Host;
use super::values::{
    Laws, default_quantity, defaults, luminosity_quantity, orientation_quantity, user_quantity,
};
use super::{DefaultValue, OrbitBasis};
use crate::bounds;
use crate::categories::{Planet, Star};

/// Longueur maximale du nom, en caractères.
const NAME_MAX_CHARS: usize = crate::events::spawn::NAME_MAX_CHARS;

/// Un astre posé à `t_e` : l'objet, son état et ce que le formulaire affiche autour.
#[derive(Debug, Clone, PartialEq)]
pub struct PosedBody {
    pub object: Object,
    /// Repère local de la région.
    pub state: StateVector,
    /// Plan des éléments ou de l'axe saisi ; `None` : modification sans orbite ni inclinaison.
    pub plane: Option<ReferencePlane>,
    /// Centre déclaré par une orbite.
    pub centre: Option<Host>,
    /// Valeur que la loi donnerait à chaque valeur liée, verrouillée ou non, avec sa marque.
    pub defaults: Vec<(&'static str, DefaultValue)>,
}

/// GM saisi : `G m`, ou `M (GM)☉ᴺ` pour une étoile saisie en M☉ (sans passer par G).
fn gm_of(input: &NewBody) -> Result<f64, EventError> {
    let (value, gm) = match (input.mass_kg, input.mass_solar, input.body) {
        (Some(kg), None, _) => {
            bounds::check_property_for(true, keys::MASS, kg, Unit::Kg)?;
            (kg, G * kg)
        }
        (None, Some(solar), BodyKind::Star) => (solar, solar * GM_SUN_NOMINAL_M3_PER_S2),
        _ => {
            return Err(EventError::InvalidPayload(
                "masse : mass_kg, ou mass_solar pour une étoile, l'une des deux".to_owned(),
            ));
        }
    };
    bounds::check_property_for(true, keys::GM, gm, Unit::M3PerS2).map_err(|_| {
        EventError::OutOfBounds {
            quantity: keys::MASS.to_owned(),
            value,
        }
    })?;
    Ok(gm)
}

fn composition_of(input: &NewBody) -> Result<Option<Composition>, EventError> {
    match (input.body, input.ice_fraction, input.gas_fraction) {
        (BodyKind::Star, None, None) => Ok(None),
        (BodyKind::Planet, Some(ice), Some(gas)) => {
            bounds::check_creator_property(keys::ICE_FRACTION, ice, Unit::Dimensionless)?;
            bounds::check_creator_property(keys::GAS_FRACTION, gas, Unit::Dimensionless)?;
            Composition::new(ice, gas)
                .map(Some)
                .ok_or(EventError::Model(ModelError::OutOfRange {
                    key: PropertyKey::new(keys::GAS_FRACTION),
                    value_si: gas,
                }))
        }
        _ => Err(EventError::InvalidPayload(
            "composition : ice_fraction et gas_fraction pour une planète, rien pour une étoile"
                .to_owned(),
        )),
    }
}

/// Valeurs déverrouillées de la saisie, par clé ; une clé hors de la liste de l'astre est refusée.
fn unlocked(input: &NewBody) -> Result<BTreeMap<&'static str, f64>, EventError> {
    let planet = input.body == BodyKind::Planet;
    let mut out = BTreeMap::new();
    for (key, value, allowed) in [
        (keys::RADIUS, input.radius_m, true),
        (
            keys::EFFECTIVE_TEMPERATURE,
            input.effective_temperature_k,
            !planet,
        ),
        (keys::BOND_ALBEDO, input.bond_albedo, planet),
        (keys::ROTATION_PERIOD, input.rotation_period_s, true),
        (keys::OBLIQUITY, input.obliquity_rad, planet),
    ] {
        let Some(value) = value else {
            continue;
        };
        if !allowed {
            return Err(EventError::InvalidPayload(format!(
                "grandeur hors liste : {key}"
            )));
        }
        bounds::check_creator_property(key, value, super::values::unit_of(key))?;
        out.insert(key, value);
    }
    Ok(out)
}

fn check_state_plane(plane: ReferencePlane) -> Result<(), EventError> {
    if plane == ReferencePlane::CenterEquator {
        return Err(EventError::InvalidPayload(
            "plan center_equator : sans centre".to_owned(),
        ));
    }
    Ok(())
}

/// Forme et bornes d'une saisie, sans lire le monde (refus à la saisie, CA-174).
///
/// # Errors
/// `OutOfBounds` (grandeur nommée), `InvalidPayload`, `Model(OutOfRange)` pour la somme des fractions.
pub fn check_new_body(input: &NewBody) -> Result<(), EventError> {
    if input.name.trim().is_empty() || input.name.chars().count() > NAME_MAX_CHARS {
        return Err(EventError::InvalidPayload(
            "nom de 1 à 64 caractères exigé".to_owned(),
        ));
    }
    gm_of(input)?;
    composition_of(input)?;
    unlocked(input)?;
    if input.body == BodyKind::Star && input.surface_seed.is_some() {
        return Err(EventError::InvalidPayload(
            "surface_seed : planète seulement".to_owned(),
        ));
    }
    match &input.trajectory {
        Placement::Barycentric { state, plane } | Placement::Relative { state, plane, .. } => {
            check_state_plane(*plane)?;
            bounds::check_state(state)
        }
        Placement::Orbital { elements, .. } => check_elements(elements),
    }
}

/// État posé, base de l'axe, plan et centre déclaré.
struct Placed {
    state: StateVector,
    axis: OrbitBasis,
    plane: ReferencePlane,
    centre: Option<Host>,
}

fn place(input: &NewBody, gm: f64, ctx: &EventContext<'_>) -> Result<Placed, EventError> {
    let region = RegionId(input.region);
    let id = ObjectId(input.object);
    let flat = |plane: ReferencePlane, state: StateVector| -> Result<Placed, EventError> {
        bounds::check_state(&state)?;
        Ok(Placed {
            state,
            axis: orbit_basis(&plane_basis(ctx, None, plane)?, 0.0, 0.0),
            plane,
            centre: None,
        })
    };
    match &input.trajectory {
        Placement::Barycentric { state, plane } => flat(*plane, *state),
        Placement::Relative {
            reference,
            state,
            plane,
        } => {
            let unknown = || EventError::Model(ModelError::UnknownObject(ObjectId(*reference)));
            let object = ctx.objects.get(ObjectId(*reference)).ok_or_else(unknown)?;
            if object.region != region {
                return Err(EventError::InvalidPayload(
                    "le corps créé doit être dans la région de sa référence".to_owned(),
                ));
            }
            let base = ctx.states.state(object.id).ok_or_else(unknown)?;
            flat(
                *plane,
                StateVector {
                    position_m: std::array::from_fn(|k| base.position_m[k] + state.position_m[k]),
                    velocity_m_per_s: std::array::from_fn(|k| {
                        base.velocity_m_per_s[k] + state.velocity_m_per_s[k]
                    }),
                },
            )
        }
        Placement::Orbital {
            center,
            plane,
            elements,
        } => {
            let (centre, host) = resolve_centre(ctx, region, *center, id)?;
            let basis = plane_basis(ctx, Some(*center), *plane)?;
            Ok(Placed {
                state: state_from_orbit(&centre, gm, &basis, elements, ctx.t_tdb_s)?,
                axis: orbit_basis(
                    &basis,
                    elements.inclination_rad,
                    elements.ascending_node_rad,
                ),
                plane: *plane,
                centre: Some(host),
            })
        }
    }
}

type Properties = BTreeMap<PropertyKey, Quantity>;

fn insert(properties: &mut Properties, key: &str, quantity: Quantity) {
    properties.insert(PropertyKey::new(key), quantity);
}

/// Grandeurs de l'astre : GM, fractions (toujours les deux), valeurs liées, luminosité d'une étoile, orientation.
fn properties_of(
    input: &NewBody,
    laws: &Laws,
    axis: &OrbitBasis,
    ctx: &EventContext<'_>,
) -> Result<Properties, EventError> {
    let event = ctx.event;
    let created = Provenance::Created { event };
    let mut properties = Properties::new();
    let gm = Quantity {
        value_si: laws.gm,
        unit: Unit::M3PerS2,
        provenance: created.clone(),
    };
    insert(&mut properties, keys::GM, gm);
    if let Some(composition) = &laws.composition {
        for (key, value_si) in [
            (keys::ICE_FRACTION, composition.ice_fraction()),
            (keys::GAS_FRACTION, composition.gas_fraction()),
        ] {
            let fraction = Quantity {
                value_si,
                unit: Unit::Dimensionless,
                provenance: created.clone(),
            };
            insert(&mut properties, key, fraction);
        }
    }
    let user = unlocked(input)?;
    for (key, default) in defaults(laws) {
        let quantity = match user.get(key) {
            Some(&value) => user_quantity(key, value, event)?,
            None => default_quantity(laws, key, default)?,
        };
        insert(&mut properties, key, quantity);
    }
    let value = |properties: &Properties, key: &str| {
        properties
            .get(&PropertyKey::new(key))
            .map_or(0.0, |q| q.value_si)
    };
    if laws.composition.is_none() {
        let luminosity = luminosity_quantity(
            laws.id,
            value(&properties, keys::RADIUS),
            value(&properties, keys::EFFECTIVE_TEMPERATURE),
        )?;
        insert(&mut properties, keys::LUMINOSITY, luminosity);
    }
    let pole = pole_from_obliquity(axis, value(&properties, keys::OBLIQUITY));
    let meridian =
        prime_meridian_at_creation(value(&properties, keys::ROTATION_PERIOD), ctx.t_tdb_s);
    for (key, angle) in [
        (keys::POLE_RIGHT_ASCENSION, pole.alpha0_rad),
        (keys::POLE_DECLINATION, pole.delta0_rad),
        (keys::PRIME_MERIDIAN_J2000, meridian),
    ] {
        insert(
            &mut properties,
            key,
            orientation_quantity(laws.id, key, angle),
        );
    }
    Ok(properties)
}

/// L'astre que la saisie donne à `ctx.t_tdb_s`.
///
/// # Errors
/// Celles de [`check_new_body`] ; centre ou référence inconnus, d'une autre région ou non massifs ; position ou apoastre
/// au-delà de la borne.
pub fn pose_new_body(input: &NewBody, ctx: &EventContext<'_>) -> Result<PosedBody, EventError> {
    check_new_body(input)?;
    let id = ObjectId(input.object);
    let gm = gm_of(input)?;
    let laws = Laws {
        id,
        gm,
        composition: composition_of(input)?,
    };
    let placed = place(input, gm, ctx)?;
    let category = match input.body {
        BodyKind::Planet => Planet.id(),
        BodyKind::Star => Star.id(),
    };
    let mut properties = properties_of(input, &laws, &placed.axis, ctx)?;
    if input.body == BodyKind::Planet {
        // Température figée à la création : elle ne suit ensuite ni l'orbite ni l'albédo (ADR-0032 point 5).
        let albedo = properties
            .get(&PropertyKey::new(keys::BOND_ALBEDO))
            .map_or(0.0, |q| q.value_si);
        let region = RegionId(input.region);
        let temperature = equilibrium_at(ctx, id, region, albedo, placed.state.position_m)
            .filter(|t| t.is_finite())
            .unwrap_or(0.0);
        let seed = input
            .surface_seed
            .unwrap_or_else(|| default_surface_seed(input.object));
        insert(
            &mut properties,
            keys::SURFACE,
            surface_quantity(seed, temperature),
        );
    }
    let object = Object {
        id,
        category,
        name: input.name.clone(),
        horizons_id: None,
        region: RegionId(input.region),
        provenance: Provenance::Created { event: ctx.event },
        state_provenance: Provenance::Created { event: ctx.event },
        properties,
    };
    Composition::check_object(&object)?;
    Ok(PosedBody {
        object,
        state: placed.state,
        plane: Some(placed.plane),
        centre: placed.centre,
        defaults: defaults(&laws),
    })
}
