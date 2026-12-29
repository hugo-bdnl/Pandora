//! Bornes physiques des saisies (EF-16, ENF-19) : règle commune des types d'événements, réutilisable par le lot P5b.
//!
//! Source : `docs/physics/modele-dynamique.md` § « Bornes physiques des saisies » (propositions de l'astrophysicist, non
//! des valeurs publiées) et `docs/physics/evenements-corps-massifs.md` § 5.2. Ces contrôles ne dépendent pas de la cible :
//! ils sont faits à la saisie (`EventType::validate`) et à l'application (`apply`), jamais en lisant le monde.
//!
//! | Grandeur | Refus si |
//! |---|---|
//! | Masse | non finie, <= 0, > 10³³ kg |
//! | Rayon | non fini, <= 0, > 10¹² m |
//! | GM | non fini, < 0, > 10²³ m³/s² (G · 10³³ kg ≈ 6,7 · 10²² arrondi par excès) |
//! | Masse, GM d'un corps MASSIF | masse < 1 kg ; GM < G · 1 kg (donc GM = 0), décision O-1 (lot P5b) |
//! | Position | non finie, `|r| > 10¹⁵ m` (~6 700 au), composante comprise |
//! | Vitesse | non finie, `|v| >= 0,1 c` |
//!
//! Une masse supérieure à 10¹⁶ kg reste acceptée pour une masse-test : elle ne donne aucune gravité (EF-03, D55) et ne
//! sert qu'au bilan d'un impact.

use pandora_events::EventError;
use pandora_model::{StateVector, Unit, keys};
use pandora_sim::constants::SPEED_OF_LIGHT_M_PER_S;

/// Masse minimale d'un corps massif, kg (décision O-1) : voir [`pandora_sim::constants::MASSIVE_MASS_MIN_KG`].
pub const MASSIVE_MASS_MIN_KG: f64 = pandora_sim::constants::MASSIVE_MASS_MIN_KG;
/// GM minimal d'un corps massif, m³/s² (`G × 1 kg`).
pub const MASSIVE_GM_MIN_M3_PER_S2: f64 = pandora_sim::constants::MASSIVE_GM_MIN_M3_PER_S2;
/// Masse maximale d'une saisie (≈ 500 M☉).
pub const MASS_MAX_KG: f64 = 1.0e33;
/// Rayon maximal d'une saisie.
pub const RADIUS_MAX_M: f64 = 1.0e12;
/// GM maximal d'une saisie.
pub const GM_MAX_M3_PER_S2: f64 = 1.0e23;
/// Distance maximale à l'origine de la région (~6 700 au).
pub const POSITION_MAX_M: f64 = 1.0e15;
/// Vitesse maximale, en fraction de c.
pub const VELOCITY_MAX_OVER_C: f64 = 0.1;
/// Inclinaison maximale de l'axe : 180° (CRA § 5, spec 005 CA-174).
pub const OBLIQUITY_MAX_RAD: f64 = std::f64::consts::PI;
/// Période de rotation minimale, s (CRA § 5, convention technique) : sous elle l'orientation perd son sens, puis `Ẇ d`
/// déborde et `W0` n'est plus un nombre. Pas de maximum.
pub const ROTATION_PERIOD_MIN_S: f64 = 1.0;
/// Tour complet : borne haute de l'ascension droite du pôle et de `W₀` (domaine d'un angle, CRA § 5).
pub const FULL_TURN_RAD: f64 = std::f64::consts::TAU;
/// Déclinaison du pôle : ±90° (CRA § 5).
pub const POLE_DECLINATION_MAX_RAD: f64 = std::f64::consts::FRAC_PI_2;

fn out_of_bounds(quantity: &str, value: f64) -> EventError {
    EventError::OutOfBounds {
        quantity: quantity.to_owned(),
        value,
    }
}

/// Norme euclidienne sans dépassement (mise à l'échelle) ; infinie ou NaN si une composante ne l'est pas.
fn norm(v: &[f64; 3]) -> f64 {
    if !v.iter().all(|c| c.is_finite()) {
        return f64::INFINITY;
    }
    let scale = v.iter().fold(0.0_f64, |m, c| m.max(c.abs()));
    if scale == 0.0 {
        return 0.0;
    }
    let sum: f64 = v.iter().map(|c| (c / scale) * (c / scale)).sum();
    scale * sum.sqrt()
}

/// Un état dont la position et la vitesse sont finies et dans les bornes.
///
/// # Errors
/// `OutOfBounds` sur `position` ou `velocity` (valeur : la norme refusée, infinie si une composante n'est pas finie).
pub fn check_state(state: &StateVector) -> Result<(), EventError> {
    let r = norm(&state.position_m);
    if r.is_nan() || r > POSITION_MAX_M {
        return Err(out_of_bounds("position", r));
    }
    check_velocity(&state.velocity_m_per_s)
}

/// La vitesse seule, pour un état CALCULÉ (impulsion, fusion) dont la position n'est pas saisie : un astre peut être à
/// plus de [`POSITION_MAX_M`] de l'origine.
///
/// # Errors
/// `OutOfBounds` sur `velocity`.
pub fn check_velocity(velocity_m_per_s: &[f64; 3]) -> Result<(), EventError> {
    let v = norm(velocity_m_per_s);
    if v.is_nan() || v >= VELOCITY_MAX_OVER_C * SPEED_OF_LIGHT_M_PER_S {
        return Err(out_of_bounds("velocity", v));
    }
    Ok(())
}

/// Une grandeur saisie : clé connue (`mass`, `radius`, `gm`), unité de la clé, valeur dans les bornes. La clé réservée
/// `state` et toute clé hors liste sont refusées (`InvalidPayload`) ; une mauvaise unité est `UnitMismatch`.
///
/// # Errors
/// `InvalidPayload`, `Model(UnitMismatch)`, `OutOfBounds`.
pub fn check_property(key: &str, value_si: f64, unit: Unit) -> Result<(), EventError> {
    let (expected, low_open, max) = match key {
        keys::MASS => (Unit::Kg, true, MASS_MAX_KG),
        keys::RADIUS => (Unit::M, true, RADIUS_MAX_M),
        keys::GM => (Unit::M3PerS2, false, GM_MAX_M3_PER_S2),
        keys::STATE => {
            return Err(EventError::InvalidPayload(format!("clé réservée : {key}")));
        }
        other => {
            return Err(EventError::InvalidPayload(format!(
                "grandeur hors liste : {other}"
            )));
        }
    };
    if unit != expected {
        return Err(EventError::Model(pandora_model::ModelError::UnitMismatch(
            pandora_model::PropertyKey::new(key),
        )));
    }
    let above_low = if low_open {
        value_si > 0.0
    } else {
        value_si >= 0.0
    };
    if !(value_si.is_finite() && above_low && value_si <= max) {
        return Err(out_of_bounds(key, value_si));
    }
    Ok(())
}

/// Grandeur saisie d'un astre créé (ADR-0032 point 1) : celles de [`check_property`], plus albédo de Bond, fractions,
/// période de rotation, inclinaison et température effective.
///
/// # Errors
/// Celles de [`check_property`].
pub fn check_creator_property(key: &str, value_si: f64, unit: Unit) -> Result<(), EventError> {
    let unit_interval = 0.0..=1.0;
    let (expected, valid) = match key {
        keys::BOND_ALBEDO | keys::ICE_FRACTION | keys::GAS_FRACTION => {
            (Unit::Dimensionless, unit_interval.contains(&value_si))
        }
        keys::ROTATION_PERIOD => (
            Unit::S,
            value_si.is_finite() && value_si >= ROTATION_PERIOD_MIN_S,
        ),
        keys::OBLIQUITY => (Unit::Rad, (0.0..=OBLIQUITY_MAX_RAD).contains(&value_si)),
        keys::EFFECTIVE_TEMPERATURE => (Unit::K, value_si.is_finite() && value_si > 0.0),
        _ => return check_property(key, value_si, unit),
    };
    if unit != expected {
        return Err(EventError::Model(pandora_model::ModelError::UnitMismatch(
            pandora_model::PropertyKey::new(key),
        )));
    }
    if !valid {
        return Err(out_of_bounds(key, value_si));
    }
    Ok(())
}

/// Grandeur saisie pour un corps MASSIF (`massive`) : les bornes de [`check_property`], plus le plancher de 1 kg
/// (décision O-1) pour la masse et `G × 1 kg` pour le GM, ce qui refuse un GM nul. Une masse-test garde les bornes
/// générales (0 admis pour son GM, hors du champ).
///
/// # Errors
/// Celles de [`check_property`] ; `OutOfBounds` sous le plancher.
pub fn check_property_for(
    massive: bool,
    key: &str,
    value_si: f64,
    unit: Unit,
) -> Result<(), EventError> {
    check_property(key, value_si, unit)?;
    if massive {
        let floor = match key {
            keys::MASS => MASSIVE_MASS_MIN_KG,
            keys::GM => MASSIVE_GM_MIN_M3_PER_S2,
            _ => return Ok(()),
        };
        if value_si < floor {
            return Err(out_of_bounds(key, value_si));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_massive_body_has_a_one_kilogram_floor_and_no_zero_gm() {
        assert!(check_property_for(true, "mass", 1.0, Unit::Kg).is_ok());
        assert!(check_property_for(true, "gm", MASSIVE_GM_MIN_M3_PER_S2, Unit::M3PerS2).is_ok());
        for (key, value, unit) in [
            ("mass", 0.999, Unit::Kg),
            ("mass", 1.0e-300, Unit::Kg),
            ("gm", 0.0, Unit::M3PerS2),
            ("gm", 6.0e-11, Unit::M3PerS2),
        ] {
            assert!(
                matches!(
                    check_property_for(true, key, value, unit),
                    Err(EventError::OutOfBounds { .. })
                ),
                "{key} {value}"
            );
        }
        // Une masse-test garde GM = 0 admis, et la masse de 1 gramme.
        assert!(check_property_for(false, "gm", 0.0, Unit::M3PerS2).is_ok());
        assert!(check_property_for(false, "mass", 1.0e-3, Unit::Kg).is_ok());
        // Rayon : mêmes bornes.
        assert!(check_property_for(true, "radius", 1.0, Unit::M).is_ok());
        assert!(check_property_for(true, "radius", 0.0, Unit::M).is_err());
    }

    fn state(r: [f64; 3], v: [f64; 3]) -> StateVector {
        StateVector {
            position_m: r,
            velocity_m_per_s: v,
        }
    }

    #[test]
    fn states_are_bounded_in_position_and_speed() {
        assert!(check_state(&state([1.5e11, 0.0, 0.0], [0.0, 3.0e4, 0.0])).is_ok());
        assert!(check_state(&state([POSITION_MAX_M, 0.0, 0.0], [0.0; 3])).is_ok());
        for r in [
            [1.0e300, 0.0, 0.0],
            [f64::INFINITY, 0.0, 0.0],
            [f64::NAN, 0.0, 0.0],
            [1.0e15, 1.0e15, 0.0],
            [1.0e308, 1.0e308, 1.0e308],
        ] {
            assert!(
                matches!(
                    check_state(&state(r, [0.0; 3])),
                    Err(EventError::OutOfBounds { .. })
                ),
                "{r:?}"
            );
        }
        let c = SPEED_OF_LIGHT_M_PER_S;
        assert!(check_state(&state([0.0; 3], [0.099 * c, 0.0, 0.0])).is_ok());
        for v in [
            [0.1 * c, 0.0, 0.0],
            [0.08 * c, 0.08 * c, 0.0],
            [f64::NAN, 0.0, 0.0],
        ] {
            assert!(check_state(&state([0.0; 3], v)).is_err(), "{v:?}");
        }
    }

    #[test]
    fn properties_are_bounded_typed_and_listed() {
        assert!(check_property("mass", 1.0e30, Unit::Kg).is_ok());
        assert!(check_property("mass", 1.0e33, Unit::Kg).is_ok());
        assert!(check_property("radius", 1.0, Unit::M).is_ok());
        assert!(check_property("gm", 0.0, Unit::M3PerS2).is_ok());
        for (key, value, unit) in [
            ("mass", 0.0, Unit::Kg),
            ("mass", -1.0, Unit::Kg),
            ("mass", 1.1e33, Unit::Kg),
            ("mass", f64::NAN, Unit::Kg),
            ("mass", f64::MAX, Unit::Kg),
            ("radius", 0.0, Unit::M),
            ("radius", 2.0e12, Unit::M),
            ("gm", -1.0, Unit::M3PerS2),
            ("gm", f64::INFINITY, Unit::M3PerS2),
        ] {
            assert!(
                matches!(
                    check_property(key, value, unit),
                    Err(EventError::OutOfBounds { .. })
                ),
                "{key} {value}"
            );
        }
        assert!(matches!(
            check_property("mass", 1.0, Unit::M),
            Err(EventError::Model(pandora_model::ModelError::UnitMismatch(
                _
            )))
        ));
        for key in ["state", "color", ""] {
            assert!(matches!(
                check_property(key, 1.0, Unit::Kg),
                Err(EventError::InvalidPayload(_))
            ));
        }
    }
}
