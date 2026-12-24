//! Saisie refusée du créateur (TX-19) : le champ, la valeur tapée et la règle attendue, une par borne. Le noyau rend le
//! champ et la valeur ([`CoreRefusal`]) ; la règle est formulée ici.

use pandora_i18n::keys::{creator as tx, ui, world};
use pandora_i18n::{Arg, Catalog};

use crate::creator::texts::value_text;
use crate::creator::units::{AU_M, PERCENT};
use crate::creator::{CoreRefusal, CreatorKind, Linked};
use crate::format::plain_number;
use crate::ui::UiView;

use super::isolated::au_ceil;
use super::{CreatorState, PlacementChoice};

/// Champ du formulaire en cause.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CreatorField {
    Name,
    Mass,
    Ice,
    Gas,
    Linked(Linked),
    SemiMajor,
    Eccentricity,
    Inclination,
    Node,
    Periapsis,
    Anomaly,
    Position,
    Velocity,
    /// Distance au Soleil d'un système isolé.
    Distance,
    /// Direction d'un système isolé.
    Longitude,
    Latitude,
    /// Le placement entier (refus sans champ).
    Placement,
}

/// Règle attendue.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Rule {
    Number,
    MassPositive,
    MassMin,
    MassMax(f64),
    RadiusPositive,
    /// Borne en m, et le type d'astre dont l'unité de saisie la dit.
    RadiusMax(f64, CreatorKind),
    Temperature,
    Albedo,
    Fraction,
    FractionSum,
    Eccentricity,
    AngleHalf,
    Rotation,
    SemiMajor,
    /// Distance maximale, au.
    Position(f64),
    Velocity,
    Name(usize),
    /// Distance d'un système isolé : bornes en au.
    DistanceRange(f64, f64),
    /// Distance trouvée, en au, à un autre système isolé.
    SystemTooClose(f64),
    Latitude,
    /// Nombre maximal de systèmes isolés.
    TooManyRegions(usize),
    Other,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CreatorRefusal {
    pub field: CreatorField,
    /// Texte tapé.
    pub value: String,
    pub rule: Rule,
}

pub fn field_label(field: CreatorField, catalog: &Catalog) -> String {
    let key = match field {
        CreatorField::Name => ui::FORM_NAME,
        CreatorField::Mass => tx::MASS,
        CreatorField::Ice => tx::ICE,
        CreatorField::Gas => tx::GAS,
        CreatorField::Linked(Linked::Radius) => tx::RADIUS,
        CreatorField::Linked(Linked::Temperature) => tx::TEMPERATURE,
        CreatorField::Linked(Linked::Albedo) => tx::ALBEDO,
        CreatorField::Linked(Linked::Rotation) => tx::ROTATION,
        CreatorField::Linked(Linked::Obliquity) => tx::OBLIQUITY,
        CreatorField::SemiMajor => tx::SEMI_MAJOR,
        CreatorField::Eccentricity => tx::ECCENTRICITY,
        CreatorField::Inclination => tx::INCLINATION,
        CreatorField::Node => tx::NODE,
        CreatorField::Periapsis => tx::PERIAPSIS,
        CreatorField::Anomaly => tx::ANOMALY,
        CreatorField::Position => ui::FORM_POSITION,
        CreatorField::Velocity => ui::FORM_VELOCITY,
        CreatorField::Distance => tx::DISTANCE_SUN,
        CreatorField::Longitude => tx::LONGITUDE,
        CreatorField::Latitude => tx::LATITUDE,
        CreatorField::Placement => tx::PLACEMENT,
    };
    catalog.tr(key, &[])
}

impl Rule {
    pub fn text(self, catalog: &Catalog) -> String {
        let plain = |key| catalog.tr(key, &[]);
        let max = |key, value: f64| {
            let text = value_text(value, catalog.lang());
            catalog.tr(key, &[("max", Arg::Str(&text))])
        };
        match self {
            Self::Number => plain(tx::RULE_NUMBER),
            Self::MassPositive => plain(tx::RULE_MASS_POSITIVE),
            Self::MassMin => plain(tx::RULE_MASS_MIN),
            Self::MassMax(v) => max(tx::RULE_MASS_MAX, v),
            Self::RadiusPositive => plain(tx::RULE_RADIUS_POSITIVE),
            Self::RadiusMax(max_m, kind) => {
                let (unit, factor) = kind.unit(Linked::Radius, catalog);
                let text = value_text(max_m / factor, catalog.lang());
                catalog.tr(
                    tx::RULE_RADIUS_MAX,
                    &[("max", Arg::Str(&text)), ("unit", Arg::Str(&unit))],
                )
            }
            Self::Temperature => plain(tx::RULE_TEMPERATURE),
            Self::Albedo => plain(tx::RULE_ALBEDO),
            Self::Fraction => plain(tx::RULE_FRACTION),
            Self::FractionSum => plain(tx::RULE_FRACTION_SUM),
            Self::Eccentricity => plain(tx::RULE_ECCENTRICITY),
            Self::AngleHalf => plain(tx::RULE_ANGLE_HALF),
            Self::Rotation => plain(tx::RULE_ROTATION),
            Self::SemiMajor => plain(tx::RULE_SEMI_MAJOR),
            Self::Position(v) => max(tx::RULE_POSITION, v),
            Self::Velocity => plain(tx::RULE_VELOCITY),
            Self::Name(v) => max(tx::RULE_NAME, v as f64),
            Self::DistanceRange(min, high) => {
                let au = |v: f64| plain_number(v, 0, catalog.lang());
                catalog.tr(
                    tx::RULE_DISTANCE,
                    &[("min", Arg::Str(&au(min))), ("max", Arg::Str(&au(high)))],
                )
            }
            Self::SystemTooClose(v) => {
                let au = plain_number(v, 0, catalog.lang());
                catalog.tr(tx::RULE_SYSTEM_DISTANCE, &[("value", Arg::Str(&au))])
            }
            Self::Latitude => plain(tx::RULE_LATITUDE),
            Self::TooManyRegions(v) => {
                let count = i64::try_from(v).unwrap_or(i64::MAX);
                catalog.tr(world::TOO_MANY_REGIONS, &[("max", Arg::Int(count))])
            }
            Self::Other => plain(tx::RULE_OTHER),
        }
    }
}

impl CreatorRefusal {
    /// TX-19.
    pub fn message(&self, catalog: &Catalog) -> String {
        // Aucun champ n'est en cause : la phrase du monde suffit.
        if matches!(self.rule, Rule::TooManyRegions(_)) {
            return self.rule.text(catalog);
        }
        catalog.tr(
            tx::TX19_REFUSED,
            &[
                ("field", Arg::Str(&field_label(self.field, catalog))),
                ("value", Arg::Str(&self.value)),
                ("rule", Arg::Str(&self.rule.text(catalog))),
            ],
        )
    }
}

/// Texte tapé dans le champ.
fn typed(state: &CreatorState, field: CreatorField) -> String {
    let linked = |l: Linked| {
        state
            .linked
            .get(&l)
            .map_or("", |f| f.text.as_str())
            .to_owned()
    };
    let text = match field {
        CreatorField::Name => state.name.clone(),
        CreatorField::Mass => state.mass.clone(),
        CreatorField::Ice => state.ice.clone(),
        CreatorField::Gas => state.gas.clone(),
        CreatorField::Linked(l) => linked(l),
        CreatorField::SemiMajor => state.orbit.semi_major.clone(),
        CreatorField::Eccentricity => state.orbit.eccentricity.clone(),
        CreatorField::Inclination => state.orbit.inclination.clone(),
        CreatorField::Node => state.orbit.node.clone(),
        CreatorField::Periapsis => state.orbit.periapsis.clone(),
        CreatorField::Anomaly => state.orbit.anomaly.clone(),
        CreatorField::Position => state.position.join(" ; "),
        CreatorField::Velocity => state.velocity.join(" ; "),
        CreatorField::Distance => state.isolated.distance.clone(),
        CreatorField::Longitude => state.isolated.longitude.clone(),
        CreatorField::Latitude => state.isolated.latitude.clone(),
        CreatorField::Placement => String::new(),
    };
    text.trim().to_owned()
}

pub(crate) fn refuse(state: &CreatorState, field: CreatorField, rule: Rule) -> CreatorRefusal {
    CreatorRefusal {
        field,
        value: typed(state, field),
        rule,
    }
}

/// Traduit un refus du noyau en champ et règle ; la borne atteinte se lit dans la valeur refusée.
pub(crate) fn from_core(
    state: &CreatorState,
    view: &UiView<'_>,
    core: &CoreRefusal,
) -> CreatorRefusal {
    let limits = view.event_limits;
    let (quantity, value) = match core {
        CoreRefusal::FractionSum => return refuse(state, CreatorField::Gas, Rule::FractionSum),
        CoreRefusal::Other(_) => return refuse(state, CreatorField::Placement, Rule::Other),
        CoreRefusal::TooManyRegions { max } => {
            return refuse(state, CreatorField::Placement, Rule::TooManyRegions(*max));
        }
        CoreRefusal::Distance {
            value_m,
            min_m,
            max_m,
        } => {
            // Le minimum dit au-dessus : une distance saisie à cette valeur passe.
            let rule = Rule::DistanceRange(au_ceil(*min_m), (max_m / AU_M).round());
            let refusal = refuse(state, CreatorField::Distance, rule);
            // La distance non saisie est celle de l'hôte : elle se dit en au aussi.
            return match refusal.value.is_empty() {
                true => CreatorRefusal {
                    value: plain_number(value_m / AU_M, 0, pandora_i18n::Lang::En),
                    ..refusal
                },
                false => refusal,
            };
        }
        CoreRefusal::OutOfBounds { quantity, value } => (quantity.as_str(), *value),
    };
    let max_au = limits.position_max_m / AU_M;
    let (field, rule) = match quantity {
        "mass" | "gm" => {
            let per_unit = state.kind.mass_kg_per_unit(view.g_m3_per_kg_s2);
            let kg = super::parse_number(&state.mass).map_or(0.0, |v| v * per_unit);
            let rule = if kg <= 0.0 {
                Rule::MassPositive
            } else if kg < limits.massive_mass_min_kg {
                Rule::MassMin
            } else {
                Rule::MassMax(limits.mass_max_kg)
            };
            (CreatorField::Mass, rule)
        }
        "radius" => {
            let rule = if value <= 0.0 {
                Rule::RadiusPositive
            } else {
                Rule::RadiusMax(limits.radius_max_m, state.kind)
            };
            (CreatorField::Linked(Linked::Radius), rule)
        }
        "effective_temperature" | "luminosity" => {
            (CreatorField::Linked(Linked::Temperature), Rule::Temperature)
        }
        "bond_albedo" => (CreatorField::Linked(Linked::Albedo), Rule::Albedo),
        "rotation_period" => (CreatorField::Linked(Linked::Rotation), Rule::Rotation),
        "obliquity" => (CreatorField::Linked(Linked::Obliquity), Rule::AngleHalf),
        "ice_fraction" => (CreatorField::Ice, Rule::Fraction),
        "gas_fraction" => (CreatorField::Gas, Rule::Fraction),
        "semi_major_axis" => (CreatorField::SemiMajor, Rule::SemiMajor),
        "eccentricity" => (CreatorField::Eccentricity, Rule::Eccentricity),
        "inclination" => (CreatorField::Inclination, Rule::AngleHalf),
        "ascending_node" => (CreatorField::Node, Rule::Number),
        "arg_periapsis" => (CreatorField::Periapsis, Rule::Number),
        "mean_anomaly" => (CreatorField::Anomaly, Rule::Number),
        "position" if state.placement == PlacementChoice::Orbit => {
            (CreatorField::SemiMajor, Rule::Position(max_au.round()))
        }
        "position" => (CreatorField::Position, Rule::Position(max_au.round())),
        "velocity" => (CreatorField::Velocity, Rule::Velocity),
        "system-distance" => (
            CreatorField::Longitude,
            Rule::SystemTooClose((value / AU_M).floor()),
        ),
        "longitude" => (CreatorField::Longitude, Rule::Number),
        "latitude" => (CreatorField::Latitude, Rule::Latitude),
        _ => (CreatorField::Placement, Rule::Other),
    };
    refuse(state, field, rule)
}

/// Une fraction saisie en %.
pub(crate) fn fraction(value_percent: f64) -> f64 {
    value_percent / PERCENT
}
