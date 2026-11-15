//! Limite de Roche (EF-29b), lot P6 : délègue à `pandora_sim::tidal`, seule source de la formule.

/// `a_fluide = 2,456 R_S (μ_P / μ_S)^(1/3)`, m ; 0 si une entrée est invalide (voir `pandora_sim::tidal`).
pub fn fluid_roche_limit_m(r_secondary_m: f64, mu_primary: f64, mu_secondary: f64) -> f64 {
    pandora_sim::tidal::fluid_roche_limit_m(r_secondary_m, mu_primary, mu_secondary)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delegates_to_the_sim_formula() {
        assert_eq!(
            fluid_roche_limit_m(2.0, 8.0, 1.0),
            pandora_sim::tidal::fluid_roche_limit_m(2.0, 8.0, 1.0)
        );
    }
}
