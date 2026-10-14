//! D3 : seul point d'accès aux fonctions transcendantes (crate `libm`, portable et déterministe).
//! `sqrt` IEEE reste autorisé directement.

/// `x^y`.
pub fn pow(x: f64, y: f64) -> f64 {
    libm::pow(x, y)
}

/// `e^x`.
pub fn exp(x: f64) -> f64 {
    libm::exp(x)
}

/// Logarithme népérien.
pub fn ln(x: f64) -> f64 {
    libm::log(x)
}

/// Sinus (radians).
pub fn sin(x: f64) -> f64 {
    libm::sin(x)
}

/// Cosinus (radians).
pub fn cos(x: f64) -> f64 {
    libm::cos(x)
}

/// Racine cubique.
pub fn cbrt(x: f64) -> f64 {
    libm::cbrt(x)
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_is_declared() {}

    #[test]
    fn wrappers_match_exact_values() {
        assert_eq!(super::pow(2.0, 10.0), 1024.0);
        assert_eq!(super::cbrt(27.0), 3.0);
        assert_eq!(super::exp(0.0), 1.0);
        assert_eq!(super::ln(1.0), 0.0);
        assert_eq!(super::sin(0.0), 0.0);
        assert_eq!(super::cos(0.0), 1.0);
    }
}
