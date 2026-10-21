//! Éléments képlériens et conversions état / éléments (lot P7).
#![expect(unused_variables)]

use crate::state::SimError;

/// Éléments d'une conique.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConicElements {
    pub a_m: f64,
    pub e: f64,
    pub i_rad: f64,
    pub raan_rad: f64,
    pub arg_periapsis_rad: f64,
    pub mean_anomaly_at_epoch_rad: f64,
    pub epoch_tdb_s: f64,
    pub mu_m3_per_s2: f64,
}

/// Éléments depuis un état (lot P7).
pub fn elements_from_state(
    r_m: [f64; 3],
    v_m_per_s: [f64; 3],
    mu_m3_per_s2: f64,
    t_tdb_s: f64,
) -> Result<ConicElements, SimError> {
    unimplemented!("lot P7")
}

/// État depuis des éléments (lot P7).
pub fn state_from_elements(
    el: &ConicElements,
    t_tdb_s: f64,
) -> Result<([f64; 3], [f64; 3]), SimError> {
    unimplemented!("lot P7")
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
