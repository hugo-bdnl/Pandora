//! Limites de navigation (D39, EF-09b), lot U1.
#![expect(unused_variables)]

/// 1 au = 149 597 870 700 m exactement (IAU 2012, résolution B2) ; limite = 10^5 au (EF-09b).
pub const MAX_DISTANCE_FROM_SUN_M: f64 = 1.0e5 * 149_597_870_700.0;

/// D39 : `"399"` (Terre) -> 400 km ; autres -> 0,1 rayon.
pub fn min_altitude_m(horizons_id: Option<&str>, radius_m: f64) -> f64 {
    unimplemented!("lot U1")
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
