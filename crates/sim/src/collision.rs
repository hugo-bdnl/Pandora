//! Détection du contact le plus précoce dans un pas (lot P6).
#![expect(unused_variables)]

use crate::step_polynomial::StepPolynomial;

/// Contact entre deux corps de la région.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Contact {
    pub t_tdb_s: f64,
    /// Indice local à la région.
    pub a: usize,
    /// Indice local à la région.
    pub b: usize,
}

/// Contact le plus précoce du pas (lot P6). Paramètres : polynômes du pas, rayons des corps.
pub fn earliest_contact(step: &StepPolynomial, radii_m: &[f64]) -> Option<Contact> {
    unimplemented!("lot P6")
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
