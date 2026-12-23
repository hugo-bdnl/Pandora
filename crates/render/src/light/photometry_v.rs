//! Luminance V d'une étoile rapportée au Soleil, en fonction de la température (D160, `docs/physics/creation-astres.md`
//! § 7, `TOL-88`). Évaluée sur le processeur.
//!
//! # Source des valeurs
//! Corrections bolométriques `BC_V` de Pecaut M. J. et Mamajek E. E. 2013, « Intrinsic Colors, Temperatures, and Bolometric
//! Corrections of Pre-main-sequence Stars », ApJS 208, 9 (doi:10.1088/0067-0049/208/1/9), table en ligne d'E. Mamajek « A
//! Modern Mean Dwarf Stellar Color and Effective Temperature Sequence », version 2022.04.16
//! (https://www.pas.rochester.edu/~emamajek/EEM_dwarf_UBVIJHK_colors_Teff.txt). La table demande à être citée ; aucune
//! licence n'est indiquée, usage avec citation accepté par l'owner (D164). 22 nœuds : 20 lignes de la table, 2 800 K et
//! 5 772 K interpolés.

use crate::stars::color::SUN_TEMPERATURE_K;

/// `(T en K, BC_V)`, T croissante.
pub const PM13_NODES: [(f64, f64); 22] = [
    (2800.0, -4.199),
    (3060.0, -3.110),
    (3210.0, -2.510),
    (3430.0, -1.930),
    (3560.0, -1.620),
    (3850.0, -1.150),
    (4100.0, -0.930),
    (4440.0, -0.630),
    (4830.0, -0.375),
    (5270.0, -0.195),
    (5772.0, -0.085),
    (6550.0, -0.020),
    (7220.0, 0.010),
    (8100.0, 0.000),
    (9700.0, -0.210),
    (12_300.0, -0.730),
    (15_700.0, -1.340),
    (20_600.0, -2.030),
    (26_000.0, -2.580),
    (31_400.0, -2.990),
    (37_100.0, -3.410),
    (44_900.0, -4.010),
];

/// Bornes de la table (K).
pub const RHO_V_MIN_K: f64 = PM13_NODES[0].0;
pub const RHO_V_MAX_K: f64 = PM13_NODES[PM13_NODES.len() - 1].0;

/// `BC_V` du Soleil (nœud 5 772 K).
const SUN_BC_V: f64 = -0.085;
/// Longueur d'onde de la bande V retenue hors de la table (m), CRA § 7.
const LAMBDA_V_M: f64 = 555.5e-9;
/// Seconde constante de rayonnement `c2 = h c / k_B` (m K), constantes exactes du SI (2019).
const C2_M_K: f64 = 6.626_070_15e-34 * 299_792_458.0 / 1.380_649e-23;

/// La valeur de [`rho_v`] est-elle hors de la table (marque « extrapolé ») ?
pub fn is_extrapolated(temperature_k: f64) -> bool {
    !(RHO_V_MIN_K..=RHO_V_MAX_K).contains(&temperature_k)
}

/// Rapport `rho_V(T)` de la luminance V du disque à celle du Soleil. Finie et positive ; 0 pour une température non
/// strictement positive ou non finie. Hors de la table : forme de corps noir raccordée au nœud le plus proche.
pub fn rho_v(temperature_k: f64) -> f64 {
    if !(temperature_k.is_finite() && temperature_k > 0.0) {
        return 0.0;
    }
    if is_extrapolated(temperature_k) {
        let bound = temperature_k.clamp(RHO_V_MIN_K, RHO_V_MAX_K);
        let x = |t: f64| C2_M_K / (LAMBDA_V_M * t);
        // `exp_m1` peut déborder (sous ~37 K) : le rapport tombe alors à 0, jamais NaN.
        return in_table(bound) * (x(bound).exp_m1() / x(temperature_k).exp_m1());
    }
    in_table(temperature_k)
}

fn in_table(temperature_k: f64) -> f64 {
    let upper = PM13_NODES
        .partition_point(|&(t, _)| t < temperature_k)
        .min(PM13_NODES.len() - 1);
    let (t1, bc1) = PM13_NODES[upper];
    // À un nœud, sa valeur sans interpoler : `rho_v(5772) = 1` exactement.
    let bc = if temperature_k >= t1 || upper == 0 {
        bc1
    } else {
        let (t0, bc0) = PM13_NODES[upper - 1];
        bc0 + (bc1 - bc0) * (temperature_k / t0).ln() / (t1 / t0).ln()
    };
    let t = temperature_k / SUN_TEMPERATURE_K;
    (t * t) * (t * t) * 10f64.powf(0.4 * (bc - SUN_BC_V))
}
