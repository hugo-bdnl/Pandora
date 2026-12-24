//! Saisie des nombres (plan U3 § 2.4) : virgule ou point décimal, exposant `e` ou `E`, espaces ignorés (U+202F et
//! U+00A0 compris). `NaN`, `inf`, le vide et tout dépassement (`1e400`) sont refusés.

use pandora_i18n::Lang;

use crate::format::scientific;

/// À partir d'ici, une masse préremplie s'écrit « m × 10ⁿ ».
const POWER_FROM_KG: f64 = 1.0e6;
/// Chiffres significatifs d'une masse préremplie.
const MASS_DIGITS: usize = 6;
const SUPERSCRIPTS: &str = "⁰¹²³⁴⁵⁶⁷⁸⁹";

/// Chiffres significatifs de la relecture d'une valeur saisie.
const READBACK_DIGITS: usize = 4;

/// Lit un nombre fini ; `None` sinon. Une virgule vaut un point : un nombre qui contient plusieurs séparateurs
/// (`1,2,3`) est donc refusé.
pub fn parse_number(text: &str) -> Option<f64> {
    let cleaned: String = text
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| if c == ',' { '.' } else { c })
        .collect();
    let cleaned = from_power_of_ten(cleaned)?;
    let plausible = !cleaned.is_empty()
        && cleaned
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '+' | '-' | '.' | 'e' | 'E'));
    if !plausible {
        return None;
    }
    cleaned.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// « 7.327×10¹⁰ » ou « 7.327×10^10 » vers « 7.327e10 » ; un texte sans « ×10 » est rendu tel quel.
fn from_power_of_ten(text: String) -> Option<String> {
    let Some((mantissa, power)) = text.split_once("×10") else {
        return Some(text);
    };
    let digits = match power.strip_prefix('^') {
        Some(typed) => typed.to_owned(),
        // « ⁻ » en tête : l'exposant négatif tel que l'interface l'écrit.
        None => power
            .chars()
            .enumerate()
            .map(|(i, c)| {
                if i == 0 && c == '\u{207b}' {
                    return Some('-');
                }
                let digit = SUPERSCRIPTS.chars().position(|s| s == c)?;
                char::from_digit(u32::try_from(digit).ok()?, 10)
            })
            .collect::<Option<String>>()?,
    };
    (!mantissa.contains(['e', 'E'])).then(|| format!("{mantissa}e{digits}"))
}

/// Masse en kg d'un champ prérempli, lisible (point décimal) : « 83000 », « 7.327 × 10¹⁰ ».
pub fn mass_text(kg: f64) -> String {
    let rounded = format!("{kg:.*e}", MASS_DIGITS - 1)
        .parse::<f64>()
        .unwrap_or(kg);
    if rounded.abs() < POWER_FROM_KG {
        return format!("{rounded}");
    }
    let text = scientific(rounded, MASS_DIGITS, Lang::En);
    match text.split_once(" × ") {
        Some((mantissa, power)) => {
            let mantissa = mantissa.trim_end_matches('0').trim_end_matches('.');
            format!("{mantissa} × {power}")
        }
        None => text,
    }
}

/// Texte d'un champ prérempli : plus courte écriture qui se relit à l'identique (`{:e}`).
pub fn prefill(value: f64) -> String {
    format!("{value:e}")
}

/// Relecture d'une valeur dans la langue courante : « 5,972 × 10²⁴ » ; une valeur nulle s'écrit « 0 ».
pub fn readback(value: f64, lang: Lang) -> String {
    if value == 0.0 {
        "0".to_owned()
    } else {
        scientific(value, READBACK_DIGITS, lang)
    }
}

/// Norme euclidienne sans dépassement ; non finie si une composante ne l'est pas.
pub fn norm(v: [f64; 3]) -> f64 {
    if !v.iter().all(|c| c.is_finite()) {
        return f64::INFINITY;
    }
    let scale = v.iter().fold(0.0_f64, |m, c| m.max(c.abs()));
    if scale == 0.0 {
        return 0.0;
    }
    scale * v.iter().map(|c| (c / scale).powi(2)).sum::<f64>().sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_and_scientific_forms_read_back() {
        assert_eq!(parse_number("1e3"), Some(1_000.0));
        assert_eq!(parse_number("+2"), Some(2.0));
        assert_eq!(parse_number("1e"), None);
        assert_eq!(parse_number("3,42 × 10⁻⁸"), Some(3.42e-8));
        assert_eq!(prefill(1.5e11), "1.5e11");
        assert_eq!(parse_number(&prefill(0.1 + 0.2)), Some(0.1 + 0.2));
    }

    #[test]
    fn the_norm_does_not_overflow() {
        assert_eq!(norm([3.0, 4.0, 0.0]), 5.0);
        assert!(norm([f64::NAN, 0.0, 0.0]).is_infinite());
        assert!(norm([1e300, 1e300, 0.0]).is_finite());
    }
}
