//! Limite de Roche fluide et masse d'impact (lot P6a ; impacts.md § Limite de Roche, § Règle sans état, § Masse
//! d'impact). Seule source de la formule : la détection (P6e1) et le rapport d'impact (P6a) l'appellent.
//!
//! Fonctions pures sur des nombres, en GM : `G` ne figure que dans la masse d'impact d'une masse saisie en kg.

use crate::constants::GRAVITATIONAL_CONSTANT_M3_PER_KG_S2;
use crate::det_math;
use crate::testmass::encounter::osculating_shell;

/// Coefficient de la limite de Roche fluide : `a_fluide = 2,456 R_P (rho_P / rho_S)^(1/3)`. Murray & Dermott 1999,
/// *Solar System Dynamics* (CUP), cité et écrit par Hesselbrock & Minton 2019, arXiv:1811.11884, éq. 1-2 (vérifié
/// dans le preprint ; Murray & Dermott non relu) ; impacts.md § Limite de Roche.
pub const ROCHE_FLUID_COEFFICIENT: f64 = 2.456;

/// Rapport de masses maximal `mu_S / mu_P` d'une paire éligible : la formule suppose `m_S << m_P` (règle R1 et R-1
/// d'impacts.md § Limite de Roche).
pub const ROCHE_SECONDARY_MASS_RATIO_MAX: f64 = 0.1;

/// Limite de Roche fluide en forme GM, m : `a_fluide = 2,456 R_S (mu_P / mu_S)^(1/3)`, équivalente à
/// `2,456 R_P (rho_P / rho_S)^(1/3)` pour des densités moyennes (impacts.md § Règle sans état, « Forme en GM »,
/// vérifiée par le calcul). Vaut 0 si `mu_S`, `mu_P` ou `R_S` n'est pas un nombre fini strictement positif.
pub fn fluid_roche_limit_m(
    r_secondary_m: f64,
    mu_primary_m3_per_s2: f64,
    mu_secondary_m3_per_s2: f64,
) -> f64 {
    let valid = |x: f64| x.is_finite() && x > 0.0;
    if !(valid(r_secondary_m) && valid(mu_primary_m3_per_s2) && valid(mu_secondary_m3_per_s2)) {
        return 0.0;
    }
    ROCHE_FLUID_COEFFICIENT
        * r_secondary_m
        * det_math::cbrt(mu_primary_m3_per_s2 / mu_secondary_m3_per_s2)
}

/// Vrai si la paire est éligible à la règle de Roche : `0 < mu_S <= 0,1 mu_P` (R-1 d'impacts.md ; égalité incluse).
pub fn roche_applies(mu_primary_m3_per_s2: f64, mu_secondary_m3_per_s2: f64) -> bool {
    mu_primary_m3_per_s2.is_finite()
        && mu_primary_m3_per_s2 > 0.0
        && mu_secondary_m3_per_s2.is_finite()
        && mu_secondary_m3_per_s2 > 0.0
        && mu_secondary_m3_per_s2 <= ROCHE_SECONDARY_MASS_RATIO_MAX * mu_primary_m3_per_s2
}

/// Périastre osculateur de l'état relatif `(r, v)` sous `mu`, m (`testmass::encounter::osculating_shell`, partie
/// `q`). `mu` = `mu_P` pour une masse-test, `mu_P + mu_S` pour une paire massive (R-3 d'impacts.md).
pub fn osculating_periapsis_m(
    mu_m3_per_s2: f64,
    r_rel_m: [f64; 3],
    v_rel_m_per_s: [f64; 3],
) -> f64 {
    osculating_shell(mu_m3_per_s2, r_rel_m, v_rel_m_per_s).0
}

/// Masse d'impact d'une masse-test, m^3/s^2 (A5, impacts.md § Masse d'impact) : `gm` s'il est fini et > 0, sinon
/// `G x mass` si `mass` est finie et > 0, sinon `None` (masse inconnue : absorption sans transfert, D62).
/// Placée ici parce que `world` (propriétés de contact) et `content` (lois, fusion) en ont besoin et que `world` ne
/// dépend pas de `content`. Sert aussi de `mu_S` pour Roche (R-1).
pub fn impact_mass_m3_per_s2(gm_m3_per_s2: f64, mass_kg: f64) -> Option<f64> {
    if gm_m3_per_s2.is_finite() && gm_m3_per_s2 > 0.0 {
        Some(gm_m3_per_s2)
    } else if mass_kg.is_finite() && mass_kg > 0.0 {
        Some(GRAVITATIONAL_CONSTANT_M3_PER_KG_S2 * mass_kg)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_inputs_give_no_limit() {
        assert_eq!(fluid_roche_limit_m(f64::NAN, 1.0, 1.0), 0.0);
        assert_eq!(fluid_roche_limit_m(1.0, f64::INFINITY, 1.0), 0.0);
        assert_eq!(fluid_roche_limit_m(1.0, 0.0, 1.0), 0.0);
    }

    #[test]
    fn equal_bodies_have_the_bare_coefficient() {
        assert_eq!(
            fluid_roche_limit_m(3.0, 5.0, 5.0),
            ROCHE_FLUID_COEFFICIENT * 3.0
        );
    }

    #[test]
    fn circular_orbit_periapsis_is_its_radius() {
        let q = osculating_periapsis_m(
            4.0e14,
            [7.0e6, 0.0, 0.0],
            [0.0, (4.0e14_f64 / 7.0e6).sqrt(), 0.0],
        );
        assert!((q / 7.0e6 - 1.0).abs() < 1e-7);
    }
}
