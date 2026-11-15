//! Saisie des nombres (plan U3 § 2.4) : virgule ou point décimal, exposant `e` ou `E`, espaces ignorés (U+202F et
//! U+00A0 compris). `NaN`, `inf`, le vide et tout dépassement (`1e400`) sont refusés.

use pandora_i18n::Lang;

use crate::format::scientific;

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
    let plausible = !cleaned.is_empty()
        && cleaned
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '+' | '-' | '.' | 'e' | 'E'));
    if !plausible {
        return None;
    }
    cleaned.parse::<f64>().ok().filter(|v| v.is_finite())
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
