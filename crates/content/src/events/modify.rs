//! Événement `modify-body` (lots P5a et P5b) : change l'état dynamique et/ou des grandeurs d'un corps dynamique.
//!
//! Charge utile (version 1, champs inconnus refusés) :
//!
//! ```json
//! { "object": 4294967296,
//!   "state": { "position_m": [x, y, z], "velocity_m_per_s": [vx, vy, vz] },
//!   "properties": [ { "key": "mass", "value_si": 1.0e12, "unit": "Kg" } ],
//!   "radius_law": "constant-density" }
//! ```
//!
//! `radius_law` est facultatif (`constant-density`, `constant-radius` ou `stellar`) ; absent, la loi par défaut de la
//! cible s'applique (EF-17).
//!
//! Les bornes (position, vitesse, masse, rayon, GM, unités, clés) sont celles de [`crate::bounds`].
//! `state` est dans le repère local de la région de l'objet (celui de `StateVector` du monde), `properties` est
//! facultatif comme `state`, mais l'un des deux au moins est exigé. Le type produit `SetState` et `SetProperty`.
//!
//! - MASSE-TEST (ADR-0022) : changer sa masse ne lui donne AUCUNE gravité (EF-03, D55) ; la grandeur sert au bilan d'un
//!   impact. `mass` et `gm` restent COUPLÉS (A5, lot P6d1) : écrire l'un écrit l'autre (`gm = G m`), dans le même
//!   événement ; les deux ensemble sont refusés.
//! - CORPS MASSIF (lot P5b, evenements-corps-massifs.md) : `mass` devient un `SetProperty` de GM, `mu = G m` (EF-16),
//!   sous le plancher de 1 kg (décision O-1) ; `gm` est admis tel quel (jamais nul) ; `radius` change le rayon seul
//!   `mass` et `gm` ensemble : refusé. Le changement de masse écrit aussi, DANS LE MÊME événement, les grandeurs
//!   qu'il entraîne (lot P5c, [`super::mass_laws`]) : rayon selon `radius_law` (`constant-density` par défaut hors
//!   étoiles, `constant-radius`, `stellar` pour une étoile, EF-17), puis pour une étoile luminosité et température
//!   effective d'Eker et al. 2018 (EF-18), « estimées » hors de 0,179 à 31 M☉ (EF-19). Un `radius` saisi prime sur la
//!   loi. `radius_law` sans changement de masse, ou pour un corps non massif : refusé.
//!   L'événement est de classe `Massif` : coupe exacte à `t_e`, nouvel état massif, masses-tests reconstruites.
//! - Un objet statique est refusé (`NotATestMass`).
//!
//! # Astres du créateur (E2.1, `create-body` ; champs facultatifs, la version du schéma reste 1)
//! Sur un astre créé (`creator::is_creator_body`), et lui seul : `properties` admet aussi `effective_temperature`,
//! `bond_albedo`, `rotation_period`, `obliquity`, `ice_fraction` et `gas_fraction` (les saisir déverrouille la valeur
//! liée), `lock` reverrouille, `orbit` pose l'orbite par ses éléments à `t_e`, `tilt` porte centre et plan quand
//! l'inclinaison change (`orbit` en tient lieu) :
//!
//! ```json
//! { "object": 4294967296, "lock": ["radius"],
//!   "properties": [ { "key": "obliquity", "value_si": 0.4, "unit": "Rad" } ],
//!   "tilt": { "center": { "body": 1 }, "plane": "ecliptic_j2000" } }
//! ```
//!
//! Une charge utile sans ces champs a la forme et l'effet d'E1.2.
//!
//! `apply` est pur (ADR-0005) : il ne lit que la charge utile et le contexte.

use std::collections::BTreeSet;

use super::mass_laws::{self, RadiusLaw};
use super::modify_creator::creator_changes;
use super::supernova::check_dynamics;
use crate::bounds;
use crate::categories::is_remnant;
use crate::creator::isolated::isolated_warnings;
use crate::creator::{
    CentreRef, OrbitInput, PLANET_LINKED_KEYS, ReferencePlane, STAR_LINKED_KEYS, TiltFrame,
    check_elements, is_creator_body,
};
use crate::end_of_life::remnant;
use pandora_events::{
    Change, EventContext, EventError, EventKind, EventOutcome, EventType, Report,
};
use pandora_model::{
    Composition, DynamicsRole, MessageKey, ModelError, Object, ObjectId, Original, PropertyKey,
    Provenance, Quantity, StateVector, Unit, keys,
};
use pandora_sim::constants::GRAVITATIONAL_CONSTANT_M3_PER_KG_S2;
use serde::{Deserialize, Serialize};

/// `EventKind` du type.
pub const KIND: &str = "modify-body";
/// Version du schéma de la charge utile.
pub const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, Default)]
pub struct ModifyBody;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PropertyChange {
    pub key: String,
    pub value_si: f64,
    pub unit: Unit,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Payload {
    pub object: u64,
    #[serde(default)]
    pub state: Option<StateVector>,
    #[serde(default)]
    pub properties: Vec<PropertyChange>,
    /// Loi de rayon après un changement de masse (EF-17, lot P5c) ; absente : défaut de la cible.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radius_law: Option<RadiusLaw>,
    /// Valeurs liées reverrouillées (astre créé).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lock: Vec<String>,
    /// Orbite par ses éléments à `t_e` (astre créé).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub orbit: Option<OrbitInput>,
    /// Centre et plan de l'inclinaison (astre créé).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tilt: Option<TiltFrame>,
}

impl Payload {
    /// La charge utile porte-t-elle autre chose que les paramètres d'EF-16 et l'état ?
    fn asks_for_the_creator(&self) -> bool {
        !self.lock.is_empty()
            || self.orbit.is_some()
            || self.tilt.is_some()
            || self
                .properties
                .iter()
                .any(|q| ![keys::MASS, keys::RADIUS, keys::GM].contains(&q.key.as_str()))
    }
}

/// Sur un corps réel (ou créé par `spawn-body`), les seuls paramètres d'EF-16.
fn check_creator_fields(p: &Payload, creator: bool) -> Result<(), EventError> {
    if !creator && p.asks_for_the_creator() {
        return Err(EventError::InvalidPayload(
            "grandeur hors liste : réservée aux astres créés".to_owned(),
        ));
    }
    Ok(())
}

/// Lit et contrôle la forme de la charge utile (sans lire le monde).
pub(crate) fn parse(payload: &serde_json::Value) -> Result<Payload, EventError> {
    let p: Payload = serde_json::from_value(payload.clone())
        .map_err(|e| EventError::InvalidPayload(e.to_string()))?;
    if p.state.is_none() && p.properties.is_empty() && p.lock.is_empty() && p.orbit.is_none() {
        return Err(EventError::InvalidPayload(
            "ni état ni grandeur à modifier".to_owned(),
        ));
    }
    // Bornes physiques (EF-16, ENF-19), indépendantes de la cible : refusées à la saisie.
    if let Some(s) = &p.state {
        bounds::check_state(s)?;
    }
    let mut seen = BTreeSet::new();
    for prop in &p.properties {
        bounds::check_creator_property(&prop.key, prop.value_si, prop.unit)?;
        if !seen.insert(prop.key.as_str()) {
            return Err(EventError::InvalidPayload(format!(
                "grandeur {} en double",
                prop.key
            )));
        }
    }
    if p.radius_law.is_some() && !p.properties.iter().any(|q| is_mass_key(&q.key)) {
        return Err(EventError::InvalidPayload(
            "radius_law sans changement de masse (mass ou gm)".to_owned(),
        ));
    }
    check_creator_form(&p)?;
    Ok(p)
}

/// Ce que les champs d'E2.1 permettent de juger sans le monde : refusé à la saisie, comme par `create-body`. Aucune
/// charge utile d'E1.2 (sans `lock`, `orbit`, `tilt` ni fraction) n'est concernée.
fn check_creator_form(p: &Payload) -> Result<(), EventError> {
    let invalid = |reason: String| Err(EventError::InvalidPayload(reason));
    if p.radius_law.is_some() && p.asks_for_the_creator() {
        return invalid("radius_law : sans objet pour un astre créé".to_owned());
    }
    for key in &p.lock {
        let k = key.as_str();
        if !PLANET_LINKED_KEYS.contains(&k) && !STAR_LINKED_KEYS.contains(&k) {
            return invalid(format!("grandeur hors liste : {key}"));
        }
        if p.properties.iter().any(|q| q.key == *key) {
            return invalid(format!("grandeur {key} à la fois saisie et reverrouillée"));
        }
    }
    let fraction = |key: &str| p.properties.iter().find(|q| q.key == key);
    if let (Some(ice), Some(gas)) = (fraction(keys::ICE_FRACTION), fraction(keys::GAS_FRACTION))
        && Composition::new(ice.value_si, gas.value_si).is_none()
    {
        return Err(EventError::Model(ModelError::OutOfRange {
            key: PropertyKey::new(keys::GAS_FRACTION),
            value_si: gas.value_si,
        }));
    }
    if let Some(orbit) = &p.orbit {
        if p.state.is_some() {
            return invalid("state ou orbit, pas les deux".to_owned());
        }
        check_elements(&orbit.elements)?;
        check_centre_form(orbit.center, orbit.plane, p.object)?;
    }
    match p.tilt {
        Some(TiltFrame {
            center: Some(center),
            plane,
        }) => check_centre_form(center, plane, p.object),
        Some(TiltFrame {
            center: None,
            plane: ReferencePlane::CenterEquator,
        }) => invalid("plan center_equator : sans centre".to_owned()),
        _ => Ok(()),
    }
}

/// Un corps n'est pas son propre centre, une paire a deux corps distincts et pas d'équateur.
fn check_centre_form(
    centre: CentreRef,
    plane: ReferencePlane,
    body: u64,
) -> Result<(), EventError> {
    let reason = match centre {
        CentreRef::Body(a) if a == body => "un corps n'est pas son propre centre",
        CentreRef::Pair(a, b) if a == b => "une paire a deux corps distincts",
        CentreRef::Pair(a, b) if a == body || b == body => "un corps n'est pas son propre centre",
        CentreRef::Pair(..) if plane == ReferencePlane::CenterEquator => {
            "plan center_equator : ce centre n'a pas de pôle"
        }
        _ => return Ok(()),
    };
    Err(EventError::InvalidPayload(reason.to_owned()))
}

/// `mass` et `gm` désignent la même grandeur d'un corps massif.
fn is_mass_key(key: &str) -> bool {
    key == keys::MASS || key == keys::GM
}

/// Rôle dynamique de la cible : elle existe et n'est pas statique.
pub(crate) fn dynamic_role(
    ctx: &EventContext<'_>,
    id: ObjectId,
) -> Result<DynamicsRole, EventError> {
    let object = ctx
        .objects
        .get(id)
        .ok_or(EventError::Model(ModelError::UnknownObject(id)))?;
    let role = ctx
        .categories
        .get(&object.category)
        .ok_or_else(|| EventError::Model(ModelError::UnknownCategory(object.category.clone())))?
        .dynamics_role();
    if role == DynamicsRole::Static {
        Err(EventError::NotATestMass(id))
    } else {
        Ok(role)
    }
}

/// Grandeur à écrire sur un corps massif : `mass` devient le GM (`mu = G m`).
fn massive_property(prop: &PropertyChange) -> Result<(PropertyKey, f64, Unit), EventError> {
    bounds::check_property_for(true, &prop.key, prop.value_si, prop.unit)?;
    Ok(if prop.key == keys::MASS {
        (
            PropertyKey::new(keys::GM),
            GRAVITATIONAL_CONSTANT_M3_PER_KG_S2 * prop.value_si,
            Unit::M3PerS2,
        )
    } else {
        (PropertyKey::new(&prop.key), prop.value_si, prop.unit)
    })
}

/// Condition d'A5 (impacts.md § Masse d'impact) : sur une masse-test, `mass` écrit aussi `gm = G m` et un `gm` > 0
/// écrit aussi `mass = gm / G`, dans le même événement ; l'invariant `|gm - G mass| <= 4 eps gm` tient donc après
/// chaque modification. Un `gm` nul n'écrit pas de masse : il signifie « pas de GM connu » (la masse d'impact retombe
/// alors sur `G × mass`, impacts.md) et une masse nulle est hors des bornes de saisie.
fn coupled_test_mass_properties(
    mut properties: Vec<PropertyChange>,
) -> Result<Vec<PropertyChange>, EventError> {
    let value_of = |key: &str| properties.iter().find(|q| q.key == key).map(|q| q.value_si);
    let derived = match (value_of(keys::MASS), value_of(keys::GM)) {
        (Some(mass), None) => Some((
            keys::GM,
            GRAVITATIONAL_CONSTANT_M3_PER_KG_S2 * mass,
            Unit::M3PerS2,
        )),
        (None, Some(gm)) if gm > 0.0 => Some((
            keys::MASS,
            gm / GRAVITATIONAL_CONSTANT_M3_PER_KG_S2,
            Unit::Kg,
        )),
        _ => None,
    };
    if let Some((key, value_si, unit)) = derived {
        bounds::check_property(key, value_si, unit)?;
        properties.push(PropertyChange {
            key: key.to_owned(),
            value_si,
            unit,
        });
    }
    Ok(properties)
}

impl EventType for ModifyBody {
    fn kind(&self) -> EventKind {
        EventKind(KIND.to_owned())
    }

    fn schema_version(&self) -> u32 {
        SCHEMA_VERSION
    }

    /// Forme, plus le plancher de 1 kg (O-1) si la cible est déjà un corps massif du magasin : la masse ou le GM sous
    /// le plancher est refusé dès la saisie (suivi de revue P5b). La cible peut n'exister qu'après un événement
    /// antérieur du journal : inconnue ici, elle n'est contrôlée qu'à `apply`.
    fn validate(
        &self,
        payload: &serde_json::Value,
        ctx: &EventContext<'_>,
    ) -> Result<(), EventError> {
        let p = parse(payload)?;
        if let Some(object) = ctx.objects.get(ObjectId(p.object)) {
            check_creator_fields(&p, is_creator_body(object))?;
        }
        if dynamic_role(ctx, ObjectId(p.object)).is_ok_and(|role| role == DynamicsRole::Massive) {
            // Le plancher de 1 kg ne vise que la masse et le GM ; les autres grandeurs sont bornées par `parse`.
            for prop in p.properties.iter().filter(|q| is_mass_key(&q.key)) {
                bounds::check_property_for(true, &prop.key, prop.value_si, prop.unit)?;
            }
        }
        Ok(())
    }

    /// À la saisie seulement : une étoile à neutrons portée au-delà de 2,5 M☉ devient un trou noir, ce que seule la
    /// simulation N-corps sait appliquer.
    fn complete(
        &self,
        payload: serde_json::Value,
        ctx: &EventContext<'_>,
    ) -> Result<serde_json::Value, EventError> {
        let p = parse(&payload)?;
        if let Some(object) = ctx.objects.get(ObjectId(p.object))
            && is_remnant(&object.category)
        {
            for prop in p.properties.iter().filter(|q| is_mass_key(&q.key)) {
                let (_, gm, _) = massive_property(prop)?;
                check_collapse(ctx, object, gm)?;
            }
        }
        Ok(payload)
    }

    fn apply(
        &self,
        payload: &serde_json::Value,
        ctx: &EventContext<'_>,
    ) -> Result<EventOutcome, EventError> {
        let p = parse(payload)?;
        let id = ObjectId(p.object);
        let role = dynamic_role(ctx, id)?;
        let object = ctx
            .objects
            .get(id)
            .ok_or(EventError::Model(ModelError::UnknownObject(id)))?;
        check_creator_fields(&p, is_creator_body(object))?;
        if is_creator_body(object) {
            let changes = creator_changes(&p, object, ctx)?;
            let report = isolated_report(ctx, &changes);
            return Ok(EventOutcome { changes, report });
        }
        let mut changes = Vec::new();
        if let Some(state) = p.state {
            changes.push(Change::SetState { id, state });
        }
        if p.properties.iter().any(|q| q.key == keys::MASS)
            && p.properties.iter().any(|q| q.key == keys::GM)
        {
            return Err(EventError::InvalidPayload(
                "mass et gm désignent la même grandeur d'un corps dynamique".to_owned(),
            ));
        }
        if role != DynamicsRole::Massive && p.radius_law.is_some() {
            return Err(EventError::InvalidPayload(
                "radius_law : corps massif seulement".to_owned(),
            ));
        }
        let explicit_radius = p.properties.iter().any(|q| q.key == keys::RADIUS);
        let mut new_gm = None;
        let properties = if role == DynamicsRole::TestMass {
            coupled_test_mass_properties(p.properties)?
        } else {
            p.properties
        };
        for prop in properties {
            let (key, value_si, unit) = if role == DynamicsRole::Massive {
                massive_property(&prop)?
            } else {
                (PropertyKey::new(&prop.key), prop.value_si, prop.unit)
            };
            if role == DynamicsRole::Massive && key.0 == keys::GM {
                new_gm = Some(value_si);
            }
            let provenance = match object.properties.get(&key) {
                Some(previous) => {
                    // L'unité de la clé est déjà contrôlée par `bounds::check_property` ; celle d'une grandeur
                    // existante d'une autre unité (donnée d'un autre auteur) est refusée aussi.
                    if previous.unit != unit {
                        return Err(EventError::Model(ModelError::UnitMismatch(key)));
                    }
                    Provenance::modified(ctx.event, Original::Quantity(previous.clone()), None)
                }
                // Grandeur nouvelle : rien à restituer, la valeur est créée par l'événement.
                None => Provenance::Created { event: ctx.event },
            };
            changes.push(Change::SetProperty {
                id,
                key,
                quantity: Quantity {
                    value_si,
                    unit,
                    provenance,
                },
            });
        }
        // Lot P5c : ce que le changement de masse entraîne, dans le même événement atomique.
        if let Some(gm) = new_gm {
            check_collapse(ctx, object, gm)?;
            changes.extend(mass_laws::derived_changes(
                object,
                gm,
                p.radius_law,
                explicit_radius,
            )?);
        }
        let report = isolated_report(ctx, &changes);
        Ok(EventOutcome { changes, report })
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

/// Refus d'un changement de nature (étoile à neutrons vers trou noir) hors N-corps.
fn check_collapse(ctx: &EventContext<'_>, object: &Object, gm: f64) -> Result<(), EventError> {
    let becomes = remnant::nature_after(object, gm).map(remnant::category_of);
    if becomes.is_some_and(|category| category != object.category) {
        check_dynamics(ctx, object)?;
    }
    Ok(())
}

/// Rapport d'une modification qui alourdit un système isolé au-delà de son minimum (TX-13) ; `None` sinon.
fn isolated_report(ctx: &EventContext<'_>, changes: &[Change]) -> Option<Report> {
    let warnings = isolated_warnings(ctx, changes);
    (!warnings.is_empty()).then(|| Report {
        title: MessageKey::from_static("event-report-massive"),
        items: Vec::new(),
        warnings,
        system: None,
    })
}
