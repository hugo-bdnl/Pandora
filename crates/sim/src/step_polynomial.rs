//! Sortie dense du dernier pas accepté (ADR-0009), lot P1, porté.
#![expect(unused_variables)]

/// Polynôme de pas : positions, vitesses, accélérations et coefficients `b` du pas.
#[derive(Debug, Clone, PartialEq)]
pub struct StepPolynomial {
    pub t0_tdb_s: f64,
    pub dt_s: f64,
    pub t1_tdb_s: f64,
    pub position_m: Vec<f64>,
    pub velocity_m_per_s: Vec<f64>,
    pub acceleration_m_per_s2: Vec<f64>,
    pub b: Vec<f64>,
}

impl StepPolynomial {
    /// Polynôme nul pour `len` coordonnées (lot P1).
    pub fn zeroed(len: usize) -> Self {
        unimplemented!("lot P1")
    }

    /// Évalue le polynôme à `t_tdb_s` (lot P1).
    pub fn evaluate_into(&self, t_tdb_s: f64, out_position_m: &mut [f64]) {
        unimplemented!("lot P1")
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
