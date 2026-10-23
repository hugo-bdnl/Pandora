//! Constantes de la simulation (un seul module, chaque valeur cite sa source ; ENF-12).
//!
//! Autorité : docs/physics/constantes.md (valeurs relues le 2026-10-23 pour le lot P1). Unités SI, l'unité figure
//! dans le nom. La dynamique utilise GM, jamais G x M. Portage de `constants.rs` du prototype (`feat/proto-departage`) ;
//! seules les constantes utilisées par `sim` sont reprises.

/// Vitesse de la lumière dans le vide, m/s. Exacte. CODATA ; égale à CLIGHT de DE440 (299 792,458 km/s).
pub const SPEED_OF_LIGHT_M_PER_S: f64 = 299_792_458.0;

/// Unité astronomique, m. Exacte. IAU 2012, résolution B2 ; égale à AU de DE440.
pub const AU_M: f64 = 149_597_870_700.0;

/// Jour, s. Exact. JPL SSD, Astrodynamic Parameters.
pub const DAY_S: f64 = 86_400.0;

/// Année julienne (365,25 j), s. Exacte. JPL SSD, Astrodynamic Parameters.
pub const JULIAN_YEAR_S: f64 = 365.25 * DAY_S;

/// GM du Soleil, m^3/s^2 : 1,327 124 400 412 794 7e20.
/// Source : en-tête DE440 (GMS), Park et al. 2021, AJ 161:105, doi:10.3847/1538-3881/abd414 ; converti par
/// GM_SI = GM_en-tête x (AU_km x 1000)^3 / 86400^2 (constantes.md). Valeur alignée sur celle des scènes
/// de test (`crates/sim/tests/fixtures/scenes/*.json`, lecture de l'en-tête avec tous les chiffres) : l'arrondi de la
/// conversion est 3 ulp au-dessus de la valeur littérale du prototype TypeScript. Ce n'est PAS la valeur de l'en-tête
/// Horizons de l'objet 10 (132 712 440 041,939 38 km^3/s^2).
pub const GM_SUN_M3_PER_S2: f64 = 1.327_124_400_412_794_7e20;

/// Paramètres PPN beta et gamma. Relativité générale (BETA, GAMMA de DE440, constantes.md).
pub const PPN_BETA: f64 = 1.0;
/// Voir [`PPN_BETA`].
pub const PPN_GAMMA: f64 = 1.0;

/// Coefficients du terme 1PN de Schwarzschild (modele-dynamique.md, IERS TN36 éq. 10.12), dérivés de beta et
/// gamma : da = mu/(c^2 r^3) [ (A mu/r - B v^2) r + C (r.v) v ] ; avec beta = gamma = 1 : A = 2(beta+gamma) = 4.
pub const PN_COEFF_MU_OVER_R: f64 = 2.0 * (PPN_BETA + PPN_GAMMA);
/// B = gamma = 1 (voir [`PN_COEFF_MU_OVER_R`]).
pub const PN_COEFF_V2: f64 = PPN_GAMMA;
/// C = 2(1 + gamma) = 4 (voir [`PN_COEFF_MU_OVER_R`]).
pub const PN_COEFF_RDOTV: f64 = 2.0 * (1.0 + PPN_GAMMA);

/// Tolérance du critère de pas par défaut (dimensionless). Rein & Spiegel 2015, Pham et al. 2024 (PRS23) § 5 ;
/// modele-dynamique.md.
pub const DEFAULT_EPS: f64 = 1e-9;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_definitions() {
        assert_eq!(JULIAN_YEAR_S, 31_557_600.0);
        assert_eq!(PN_COEFF_MU_OVER_R, 4.0);
        assert_eq!(PN_COEFF_V2, 1.0);
        assert_eq!(PN_COEFF_RDOTV, 4.0);
    }

    #[test]
    fn one_au_orbit_period_is_a_julian_year_to_1e_4() {
        let period = 2.0 * std::f64::consts::PI * (AU_M * AU_M * AU_M / GM_SUN_M3_PER_S2).sqrt();
        assert!((period / JULIAN_YEAR_S - 1.0).abs() < 1e-4);
    }
}
