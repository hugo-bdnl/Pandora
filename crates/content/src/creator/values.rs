//! Valeurs liées d'un astre créé (ADR-0032 point 2 et amendement 1) : provenances, verrouillage et recalcul. Une seule
//! fonction de recalcul, pour `modify-body` et pour la fusion (G-11).
//!
//! Le verrou se lit dans la provenance : déverrouillée = « hors modèle » (`Speculative`) pour un rayon ou une température
//! d'étoile, `Created` pour l'albédo, la rotation et l'inclinaison, ou la `rule` d'un `Modified` qui dit l'un des deux
//! (ADR-0024). Tout le reste est verrouillé.

use std::collections::{BTreeMap, BTreeSet};

use pandora_events::{Change, EventError};
use pandora_model::emission::luminosity_w;
use pandora_model::{
    Composition, DerivedInput, EventId, MessageKey, ModelError, ModelId, Object, ObjectId,
    PropertyKey, Provenance, Quantity, QuantityRef, StateVector, Unit, keys,
};
use pandora_sim::constants::GRAVITATIONAL_CONSTANT_M3_PER_KG_S2 as G;

use super::orientation::{
    PoleRadec, pole_after_obliquity_change, prime_meridian_after_period_change,
};
use super::placement::{Centre, PlaneBasis};
use super::{DefaultValue, PLANET_RADIUS_MODEL_ID, ValueMark, planet_defaults, star_defaults};
use crate::bounds;
use crate::categories::is_remnant;
use crate::categories::star::STAR_ID;
use crate::stellar;

/// Motif d'une valeur déverrouillée « hors modèle » (TX-01).
pub const OFF_MODEL_REASON_KEY: &str = "provenance-reason-off-model";
/// Motif d'un rayon de planète hors du domaine publié (TX-02).
pub const PLANET_EXTRAPOLATED_REASON_KEY: &str = "provenance-reason-planet-radius-extrapolated";
/// Modèle d'une valeur fixée par l'utilisateur à la place d'une loi.
pub const USER_VALUE_MODEL_ID: &str = "creator-user-value";
/// Modèle d'une valeur par défaut qui est une convention (G-3, TX-05).
pub const CONVENTION_MODEL_ID: &str = "creator-convention";
/// Modèle de la luminosité d'un astre créé (forme normalisée, CRA § 1).
pub const LUMINOSITY_MODEL_ID: &str = "stefan-boltzmann-luminosity";
/// Modèle du pôle et de `W₀` (CRA § 5).
pub const ORIENTATION_MODEL_ID: &str = "creator-orientation";

/// Valeurs liées d'une planète, dans l'ordre d'écriture.
pub const PLANET_LINKED_KEYS: [&str; 4] = [
    keys::RADIUS,
    keys::BOND_ALBEDO,
    keys::ROTATION_PERIOD,
    keys::OBLIQUITY,
];
/// Valeurs liées d'une étoile.
pub const STAR_LINKED_KEYS: [&str; 3] = [
    keys::RADIUS,
    keys::EFFECTIVE_TEMPERATURE,
    keys::ROTATION_PERIOD,
];

/// Un astre du créateur : sans `horizons_id`, avec une période de rotation au magasin (`create-body` l'écrit toujours ;
/// `spawn-body` jamais).
pub fn is_creator_body(object: &Object) -> bool {
    // Un reste de supernova ne suit plus les lois de l'astre créé.
    object.horizons_id.is_none()
        && !is_remnant(&object.category)
        && value_of(object, keys::ROTATION_PERIOD).is_some()
}

pub(crate) fn value_of(object: &Object, key: &str) -> Option<f64> {
    object
        .properties
        .get(&PropertyKey::new(key))
        .map(|q| q.value_si)
}

/// La provenance qui dit comment la valeur en vigueur a été obtenue (`rule` d'un `Modified`, sinon elle-même).
fn effective(provenance: &Provenance) -> &Provenance {
    match provenance {
        Provenance::Modified {
            rule: Some(rule), ..
        } => effective(rule),
        other => other,
    }
}

/// La valeur liée est-elle déverrouillée (fixée par l'utilisateur) ?
pub fn is_user_set(provenance: &Provenance) -> bool {
    match effective(provenance) {
        Provenance::Speculative { reason, .. } => reason.0 == OFF_MODEL_REASON_KEY,
        Provenance::Created { .. } | Provenance::Modified { rule: None, .. } => true,
        _ => false,
    }
}

pub(crate) fn unit_of(key: &str) -> Unit {
    match key {
        keys::RADIUS => Unit::M,
        keys::EFFECTIVE_TEMPERATURE => Unit::K,
        keys::ROTATION_PERIOD => Unit::S,
        keys::OBLIQUITY
        | keys::POLE_RIGHT_ASCENSION
        | keys::POLE_DECLINATION
        | keys::PRIME_MERIDIAN_J2000 => Unit::Rad,
        keys::LUMINOSITY => Unit::W,
        keys::GM => Unit::M3PerS2,
        keys::MASS => Unit::Kg,
        _ => Unit::Dimensionless,
    }
}

/// Entrées des lois d'un astre.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Laws {
    pub(crate) id: ObjectId,
    pub(crate) gm: f64,
    /// `None` : étoile.
    pub(crate) composition: Option<Composition>,
}

fn inputs(id: ObjectId, keys_read: &[&str]) -> Vec<DerivedInput> {
    keys_read
        .iter()
        .map(|key| {
            DerivedInput::Quantity(QuantityRef {
                object: id,
                key: PropertyKey::new(key),
            })
        })
        .collect()
}

fn derived(model: &str, id: ObjectId, keys_read: &[&str]) -> Provenance {
    Provenance::Derived {
        model: ModelId(model.to_owned()),
        inputs: inputs(id, keys_read),
    }
}

fn speculative(model: &str, reason: &'static str) -> Provenance {
    Provenance::Speculative {
        model: ModelId(model.to_owned()),
        reason: MessageKey::from_static(reason),
    }
}

pub(crate) fn quantity(key: &str, value_si: f64, provenance: Provenance) -> Quantity {
    Quantity {
        value_si,
        unit: unit_of(key),
        provenance,
    }
}

/// Valeurs calculées quand rien n'est déverrouillé, avec leur marque, par clé liée.
pub(crate) fn defaults(laws: &Laws) -> Vec<(&'static str, DefaultValue)> {
    match &laws.composition {
        Some(composition) => {
            let d = planet_defaults(laws.gm / G, composition);
            vec![
                (keys::RADIUS, d.radius_m),
                (keys::BOND_ALBEDO, d.bond_albedo),
                (keys::ROTATION_PERIOD, d.rotation_period_s),
                (keys::OBLIQUITY, d.obliquity_rad),
            ]
        }
        None => {
            let d = star_defaults(laws.gm);
            vec![
                (keys::RADIUS, d.radius_m),
                (keys::EFFECTIVE_TEMPERATURE, d.effective_temperature_k),
                (keys::ROTATION_PERIOD, d.rotation_period_s),
            ]
        }
    }
}

/// Grandeur calculée d'une clé liée.
///
/// # Errors
/// Valeur de la loi hors des bornes d'une grandeur (`OutOfBounds`).
pub(crate) fn default_quantity(
    laws: &Laws,
    key: &str,
    default: DefaultValue,
) -> Result<Quantity, EventError> {
    bounds::check_creator_property(key, default.value, unit_of(key))?;
    let extrapolated = default.mark == ValueMark::Extrapolated;
    let provenance = match (default.mark, &laws.composition) {
        (ValueMark::Convention, _) => {
            let read: &[&str] = if laws.composition.is_some() {
                &[keys::ICE_FRACTION, keys::GAS_FRACTION]
            } else {
                &[]
            };
            derived(CONVENTION_MODEL_ID, laws.id, read)
        }
        (_, Some(_)) if extrapolated => {
            speculative(PLANET_RADIUS_MODEL_ID, PLANET_EXTRAPOLATED_REASON_KEY)
        }
        (_, Some(_)) => derived(
            PLANET_RADIUS_MODEL_ID,
            laws.id,
            &[keys::GM, keys::ICE_FRACTION, keys::GAS_FRACTION],
        ),
        (_, None) if extrapolated => {
            speculative(stellar::MODEL_ID, stellar::EXTRAPOLATED_REASON_KEY)
        }
        (_, None) => derived(stellar::MODEL_ID, laws.id, &[keys::GM]),
    };
    Ok(quantity(key, default.value, provenance))
}

/// Grandeur fixée par l'utilisateur (déverrouillée) : « hors modèle » pour un rayon ou une température, sinon `Created`
/// (D162).
///
/// # Errors
/// Valeur hors bornes.
pub(crate) fn user_quantity(
    key: &str,
    value_si: f64,
    event: EventId,
) -> Result<Quantity, EventError> {
    bounds::check_creator_property(key, value_si, unit_of(key))?;
    let provenance = if key == keys::RADIUS || key == keys::EFFECTIVE_TEMPERATURE {
        speculative(USER_VALUE_MODEL_ID, OFF_MODEL_REASON_KEY)
    } else {
        Provenance::Created { event }
    };
    Ok(quantity(key, value_si, provenance))
}

/// Luminosité d'une étoile créée, des rayon et température en vigueur.
///
/// # Errors
/// Luminosité non finie ou nulle.
pub(crate) fn luminosity_quantity(
    id: ObjectId,
    radius_m: f64,
    temperature_k: f64,
) -> Result<Quantity, EventError> {
    let value = luminosity_w(radius_m, temperature_k);
    if !(value.is_finite() && value > 0.0) {
        return Err(EventError::OutOfBounds {
            quantity: keys::LUMINOSITY.to_owned(),
            value,
        });
    }
    let provenance = derived(
        LUMINOSITY_MODEL_ID,
        id,
        &[keys::RADIUS, keys::EFFECTIVE_TEMPERATURE],
    );
    Ok(quantity(keys::LUMINOSITY, value, provenance))
}

/// Grandeur d'orientation (pôle, `W₀`).
pub(crate) fn orientation_quantity(id: ObjectId, key: &str, value: f64) -> Quantity {
    let provenance = derived(
        ORIENTATION_MODEL_ID,
        id,
        &[keys::OBLIQUITY, keys::ROTATION_PERIOD],
    );
    quantity(key, value, provenance)
}

/// Ce qu'un événement change à un astre du créateur.
#[derive(Debug, Default)]
pub(crate) struct Update {
    /// GM en vigueur après l'événement (l'appelant écrit la grandeur).
    pub(crate) gm: Option<f64>,
    pub(crate) ice_fraction: Option<f64>,
    pub(crate) gas_fraction: Option<f64>,
    /// Valeurs liées déverrouillées.
    pub(crate) user: BTreeMap<String, f64>,
    /// Valeurs liées reverrouillées.
    pub(crate) lock: BTreeSet<String>,
}

/// Repère d'un changement d'inclinaison (CRA § 5 étape 5) : centre (`None` : disparu ou non saisi), plan, état en vigueur.
pub(crate) struct Tilt {
    pub(crate) centre: Option<Centre>,
    pub(crate) plane: PlaneBasis,
    pub(crate) state: StateVector,
}

struct Writer<'a> {
    before: &'a Object,
    after: Object,
    changes: Vec<Change>,
}

impl Writer<'_> {
    fn set(&mut self, key: &str, quantity: Quantity) {
        let key = PropertyKey::new(key);
        self.after.properties.insert(key.clone(), quantity.clone());
        self.changes.push(Change::SetProperty {
            id: self.before.id,
            key,
            quantity,
        });
    }

    /// Valeur qui diffère en bits de celle d'avant.
    fn differs(&self, key: &str, value: f64) -> bool {
        value_of(self.before, key).is_none_or(|v| v.to_bits() != value.to_bits())
    }

    fn set_if_differs(&mut self, key: &str, quantity: Quantity) {
        if self.differs(key, quantity.value_si) {
            self.set(key, quantity);
        }
    }

    fn require(&self, key: &str) -> Result<f64, EventError> {
        value_of(&self.after, key)
            .ok_or_else(|| EventError::InvalidPayload(format!("astre créé sans la grandeur {key}")))
    }
}

fn check_allowed(update: &Update, star: bool) -> Result<(), EventError> {
    let allowed: &[&str] = if star {
        &STAR_LINKED_KEYS
    } else {
        &PLANET_LINKED_KEYS
    };
    for key in update.user.keys().chain(&update.lock) {
        if !allowed.contains(&key.as_str()) {
            return Err(EventError::InvalidPayload(format!(
                "grandeur hors liste : {key}"
            )));
        }
    }
    if let Some(key) = update.lock.iter().find(|k| update.user.contains_key(*k)) {
        return Err(EventError::InvalidPayload(format!(
            "grandeur {key} à la fois saisie et reverrouillée"
        )));
    }
    if star && (update.ice_fraction.is_some() || update.gas_fraction.is_some()) {
        return Err(EventError::InvalidPayload(
            "composition : planète seulement".to_owned(),
        ));
    }
    Ok(())
}

fn write_composition(
    w: &mut Writer<'_>,
    update: &Update,
    event: EventId,
) -> Result<Composition, EventError> {
    for (key, value) in [
        (keys::ICE_FRACTION, update.ice_fraction),
        (keys::GAS_FRACTION, update.gas_fraction),
    ] {
        if let Some(value) = value {
            bounds::check_creator_property(key, value, Unit::Dimensionless)?;
            w.set_if_differs(key, quantity(key, value, Provenance::Created { event }));
        }
    }
    Composition::check_object(&w.after)?;
    Composition::new(
        w.require(keys::ICE_FRACTION)?,
        w.require(keys::GAS_FRACTION)?,
    )
    .ok_or_else(|| ModelError::OutOfRange {
        key: PropertyKey::new(keys::GAS_FRACTION),
        value_si: update.gas_fraction.unwrap_or(f64::NAN),
    })
    .map_err(EventError::Model)
}

fn write_linked(
    w: &mut Writer<'_>,
    update: &Update,
    laws: &Laws,
    event: EventId,
) -> Result<(), EventError> {
    for (key, default) in defaults(laws) {
        if let Some(&value) = update.user.get(key) {
            w.set(key, user_quantity(key, value, event)?);
            continue;
        }
        let current = w.before.properties.get(&PropertyKey::new(key));
        let user_set = current.is_some_and(|q| is_user_set(&q.provenance));
        if user_set && !update.lock.contains(key) {
            continue;
        }
        let next = default_quantity(laws, key, default)?;
        let unchanged = current.is_some_and(|q| {
            q.value_si.to_bits() == next.value_si.to_bits()
                && effective(&q.provenance) == &next.provenance
        });
        if !unchanged {
            w.set(key, next);
        }
    }
    Ok(())
}

/// `W₀` sans saut d'image quand la période change (CRA § 5 étape 5).
fn write_meridian(w: &mut Writer<'_>, t_tdb_s: f64) -> Result<(), EventError> {
    let period = w.require(keys::ROTATION_PERIOD)?;
    if !w.differs(keys::ROTATION_PERIOD, period) {
        return Ok(());
    }
    let old = value_of(w.before, keys::ROTATION_PERIOD).unwrap_or(period);
    let meridian = prime_meridian_after_period_change(
        w.require(keys::PRIME_MERIDIAN_J2000)?,
        old,
        period,
        t_tdb_s,
    )
    .map_err(|e| EventError::InvalidPayload(e.to_string()))?;
    let id = w.before.id;
    w.set(
        keys::PRIME_MERIDIAN_J2000,
        orientation_quantity(id, keys::PRIME_MERIDIAN_J2000, meridian),
    );
    Ok(())
}

/// Pôle quand l'inclinaison change ; masse, rayon et état seuls ne bougent pas l'axe.
fn write_pole(w: &mut Writer<'_>, tilt: Option<&Tilt>, gm: f64) -> Result<(), EventError> {
    let Some(obliquity) = value_of(&w.after, keys::OBLIQUITY) else {
        return Ok(());
    };
    if !w.differs(keys::OBLIQUITY, obliquity) {
        return Ok(());
    }
    let tilt = tilt.ok_or_else(|| {
        EventError::InvalidPayload("inclinaison modifiée : centre et plan exigés".to_owned())
    })?;
    let current = PoleRadec {
        alpha0_rad: w.require(keys::POLE_RIGHT_ASCENSION)?,
        delta0_rad: w.require(keys::POLE_DECLINATION)?,
    };
    let pole = pole_after_obliquity_change(
        &tilt.plane,
        tilt.centre.as_ref(),
        gm,
        &tilt.state,
        current,
        obliquity,
    );
    let id = w.before.id;
    for (key, value) in [
        (keys::POLE_RIGHT_ASCENSION, pole.alpha0_rad),
        (keys::POLE_DECLINATION, pole.delta0_rad),
    ] {
        w.set_if_differs(key, orientation_quantity(id, key, value));
    }
    Ok(())
}

/// Changements (hors GM) d'un astre du créateur : composition, valeurs liées, luminosité, orientation. Les valeurs
/// déverrouillées que l'événement ne nomme pas ne bougent pas d'un bit (D158).
///
/// # Errors
/// Clé hors de la liste de l'astre, valeur hors bornes, somme des fractions supérieure à 1, inclinaison modifiée sans
/// repère.
pub(crate) fn recompute(
    object: &Object,
    update: &Update,
    tilt: Option<&Tilt>,
    t_tdb_s: f64,
    event: EventId,
) -> Result<Vec<Change>, EventError> {
    let star = object.category.0 == STAR_ID;
    check_allowed(update, star)?;
    let gm = update
        .gm
        .or_else(|| value_of(object, keys::GM))
        .ok_or_else(|| EventError::InvalidPayload("astre créé sans GM".to_owned()))?;
    let mut w = Writer {
        before: object,
        after: object.clone(),
        changes: Vec::new(),
    };
    let composition = if star {
        None
    } else {
        Some(write_composition(&mut w, update, event)?)
    };
    let laws = Laws {
        id: object.id,
        gm,
        composition,
    };
    write_linked(&mut w, update, &laws, event)?;
    if star {
        let luminosity = luminosity_quantity(
            object.id,
            w.require(keys::RADIUS)?,
            w.require(keys::EFFECTIVE_TEMPERATURE)?,
        )?;
        let emitter_changed = [keys::RADIUS, keys::EFFECTIVE_TEMPERATURE]
            .iter()
            .any(|k| value_of(&w.after, k) != value_of(object, k));
        if emitter_changed {
            w.set_if_differs(keys::LUMINOSITY, luminosity);
        }
    }
    write_meridian(&mut w, t_tdb_s)?;
    write_pole(&mut w, tilt, gm)?;
    Ok(w.changes)
}
