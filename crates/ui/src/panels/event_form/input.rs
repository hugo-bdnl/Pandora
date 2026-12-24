//! Lecture et contrôle des valeurs saisies, communs aux formulaires (plan U3 § 2.4). Chaque contrôle rend un refus
//! typé ; les bornes viennent d'`EventLimits` (remplies par `app` depuis `content::bounds`).

use crate::creator::units::KM_M;
use serde_json::{Value, json};

use crate::events_view::EventLimits;

use super::number::{norm, parse_number};
use super::refusal::{Field, FormRefusal, Reason};

/// Nombre fini saisi dans `field`.
pub fn number(text: &str, field: Field) -> Result<f64, FormRefusal> {
    parse_number(text).ok_or_else(|| FormRefusal::new(field, Reason::NotANumber))
}

/// Masse en kg : finie, > 0, <= borne ; un corps massif pèse au moins `massive_mass_min_kg` (ligne SUIVIS P5d).
pub fn mass(text: &str, limits: &EventLimits, massive: bool) -> Result<f64, FormRefusal> {
    check_mass(number(text, Field::Mass)?, limits, massive)
}

/// Contrôle d'une masse déjà lue, en kg.
pub fn check_mass(value: f64, limits: &EventLimits, massive: bool) -> Result<f64, FormRefusal> {
    let refuse = |reason| Err(FormRefusal::new(Field::Mass, reason));
    if value <= 0.0 {
        return refuse(Reason::MassNotPositive);
    }
    if value > limits.mass_max_kg {
        return refuse(Reason::MassMax {
            max: limits.mass_max_kg,
        });
    }
    if massive && value < limits.massive_mass_min_kg {
        return refuse(Reason::MassMinMassive {
            min: limits.massive_mass_min_kg,
        });
    }
    Ok(value)
}

/// Rayon en m : fini, > 0, <= borne.
pub fn radius(text: &str, limits: &EventLimits) -> Result<f64, FormRefusal> {
    radius_in(text, 1.0, limits)
}

/// Rayon saisi dans l'unité de valeur `unit_m` (m ou km), rendu en m. La borne d'un refus est dite dans l'unité saisie.
pub fn radius_in(text: &str, unit_m: f64, limits: &EventLimits) -> Result<f64, FormRefusal> {
    check_radius(number(text, Field::Radius)? * unit_m, limits).map_err(|refusal| {
        match refusal.reason {
            Reason::RadiusMax { max } if unit_m == KM_M => {
                FormRefusal::new(Field::Radius, Reason::RadiusMaxKm { max: max / KM_M })
            }
            _ => refusal,
        }
    })
}

/// Contrôle d'un rayon déjà lu, en m.
pub fn check_radius(value: f64, limits: &EventLimits) -> Result<f64, FormRefusal> {
    if value <= 0.0 {
        return Err(FormRefusal::new(Field::Radius, Reason::RadiusNotPositive));
    }
    if value > limits.radius_max_m {
        return Err(FormRefusal::new(
            Field::Radius,
            Reason::RadiusMax {
                max: limits.radius_max_m,
            },
        ));
    }
    Ok(value)
}

/// Vecteur de trois composantes ; `field` nomme la composante en défaut.
pub fn vector(texts: &[String; 3], field: fn(usize) -> Field) -> Result<[f64; 3], FormRefusal> {
    let mut out = [0.0; 3];
    for (i, text) in texts.iter().enumerate() {
        out[i] = number(text, field(i))?;
    }
    Ok(out)
}

/// Indice de la composante de plus grande valeur absolue (celle qu'on désigne dans un refus de borne).
fn largest(v: [f64; 3]) -> usize {
    (0..3)
        .max_by(|&a, &b| v[a].abs().total_cmp(&v[b].abs()))
        .unwrap_or(0)
}

/// Position du repère de la région : norme <= borne (`content::bounds::check_state`).
pub fn check_position(position_m: [f64; 3], limits: &EventLimits) -> Result<(), FormRefusal> {
    let r = norm(position_m);
    if r.is_nan() || r > limits.position_max_m {
        return Err(FormRefusal::new(
            Field::Position(largest(position_m)),
            Reason::PositionMax {
                max: limits.position_max_m,
            },
        ));
    }
    Ok(())
}

/// Vitesse : norme strictement sous la borne (|v| < 0,1 c).
pub fn check_velocity(velocity_m_per_s: [f64; 3], limits: &EventLimits) -> Result<(), FormRefusal> {
    let v = norm(velocity_m_per_s);
    if v.is_nan() || v >= limits.speed_max_m_per_s {
        return Err(FormRefusal::new(
            Field::Velocity(largest(velocity_m_per_s)),
            Reason::SpeedMax {
                max: limits.speed_max_m_per_s,
            },
        ));
    }
    Ok(())
}

/// Vecteur en JSON, composantes en SI.
pub fn array(v: [f64; 3]) -> Value {
    json!([v[0], v[1], v[2]])
}

/// `{ "position_m": [...], "velocity_m_per_s": [...] }` (forme de `StateVector`).
pub fn state_json(position_m: [f64; 3], velocity_m_per_s: [f64; 3]) -> Value {
    json!({ "position_m": array(position_m), "velocity_m_per_s": array(velocity_m_per_s) })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limits() -> EventLimits {
        EventLimits {
            mass_max_kg: 100.0,
            massive_mass_min_kg: 1.0,
            radius_max_m: 10.0,
            position_max_m: 5.0,
            speed_max_m_per_s: 3.0,
            ..EventLimits::default()
        }
    }

    #[test]
    fn mass_is_checked_against_the_limits() {
        let l = limits();
        assert_eq!(mass("50", &l, true), Ok(50.0));
        assert_eq!(mass("0.5", &l, false), Ok(0.5));
        assert_eq!(
            mass("0.5", &l, true).map_err(|e| e.reason),
            Err(Reason::MassMinMassive { min: 1.0 })
        );
        assert_eq!(
            mass("101", &l, false).map_err(|e| e.reason),
            Err(Reason::MassMax { max: 100.0 })
        );
    }

    #[test]
    fn a_bound_names_the_largest_component() {
        let l = limits();
        let err = check_position([1.0, 9.0, 2.0], &l).expect_err("hors borne");
        assert_eq!(err.field, Field::Position(1));
        assert!(check_velocity([3.0, 3.0, 0.0], &l).is_err());
        assert!(check_velocity([1.0, 1.0, 1.0], &l).is_ok());
    }
}
