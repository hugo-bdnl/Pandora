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

/// Arc tangente à deux arguments `atan2(y, x)` (radians).
pub fn atan2(y: f64, x: f64) -> f64 {
    libm::atan2(y, x)
}

/// Racine cubique.
pub fn cbrt(x: f64) -> f64 {
    libm::cbrt(x)
}

pub fn sinh(x: f64) -> f64 {
    libm::sinh(x)
}

pub fn cosh(x: f64) -> f64 {
    libm::cosh(x)
}

pub fn asinh(x: f64) -> f64 {
    libm::asinh(x)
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
        assert_eq!(super::atan2(0.0, 1.0), 0.0);
    }
}
