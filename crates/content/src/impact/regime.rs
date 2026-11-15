//! Régime d'impact (EF-28), lot P6 : Leinhardt & Stewart 2012, ApJ 745:79, doi:10.1088/0004-637X/745/1/79,
//! annexe 8.1 (impacts.md § Régime de collision). Estimation affichée, sans effet sur la dynamique (la fusion est
//! toujours appliquée).

use pandora_sim::constants::GRAVITATIONAL_CONSTANT_M3_PER_KG_S2 as G;
use pandora_sim::det_math;

const PI: f64 = std::f64::consts::PI;
/// Densité de référence `ρ₁` du rayon équivalent `R_C1`, kg/m³ (L&S 2012 § 3, définition).
const REFERENCE_DENSITY_KG_M3: f64 = 1000.0;
/// Seuil de rayon entre « petits corps » et « planètes hydrodynamiques », m : 1000 km (L&S 2012 § 3.1.4, § 6.3).
const HYDRODYNAMIC_RADIUS_M: f64 = 1.0e6;
/// Matériau d'une planète (`R_t >= 1000 km`) : `c*` = 1,9, `μ̄` = 0,36 (L&S 2012 § 3.1.4, § 6.3).
const PLANET_MATERIAL: Material = Material {
    c_star: 1.9,
    mu_bar: 0.36,
};
/// Matériau d'un petit corps : `c*` = 5, `μ̄` = 0,37 (L&S 2012 § 3.1.4, § 6.3).
const SMALL_BODY_MATERIAL: Material = Material {
    c_star: 5.0,
    mu_bar: 0.37,
};
/// Facteur `4/5` de l'éq. 28.
const DISRUPTION_FACTOR: f64 = 0.8;
/// `Q_R / Q'*_RD` à partir duquel s'applique l'éq. 44 (`M_lr / M_tot` = 0,1 ; éq. 5 et 44).
const SUPERCATASTROPHIC_Q_RATIO: f64 = 1.8;
/// Fraction du plus gros reste au seuil super-catastrophique : 0,1 (éq. 5).
const SUPERCATASTROPHIC_REMNANT_FRACTION: f64 = 0.1;
/// Exposant `η` de l'éq. 44.
const ETA: f64 = -1.5;
/// Exposant `β` de la distribution de taille (éq. 37 ; 2,85) et nombres de restes `N_lr`, `N_slr`.
const BETA: f64 = 2.85;
const N_LR: f64 = 1.0;
const N_SLR: f64 = 2.0;
/// `γ` au plus égal à ce seuil : « cratérisation » (proposition de l'astrophysicist, impacts.md).
const CRATERING_GAMMA_MAX: f64 = 1.0e-3;
/// `γ` sous ce seuil : hors calibration L&S (calibré de 1:1 à ~1:45 000, § 6.2.1).
const CALIBRATION_GAMMA_MIN: f64 = 2.0e-5;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Material {
    pub c_star: f64,
    pub mu_bar: f64,
}

/// Matériau selon le rayon de la cible : `R_t >= 1000 km` (1,9 ; 0,36), sinon (5 ; 0,37).
pub fn material_for_target_radius(r_t_m: f64) -> Material {
    if r_t_m >= HYDRODYNAMIC_RADIUS_M {
        PLANET_MATERIAL
    } else {
        SMALL_BODY_MATERIAL
    }
}

/// Fraction de masse du projectile en interaction `α` (éq. 7 et 11) ; `b` = paramètre d'impact.
pub fn interacting_fraction(r_t_m: f64, r_p_m: f64, impact_parameter: f64) -> f64 {
    let sum = r_t_m + r_p_m;
    let l = sum - sum * impact_parameter;
    if l >= 2.0 * r_p_m {
        1.0
    } else {
        (3.0 * r_p_m * l * l - l * l * l) / (4.0 * r_p_m * r_p_m * r_p_m)
    }
}

/// `M_lr / M_tot` par la loi universelle (éq. 5 sous `Q_R/Q'* = 1,8`, éq. 44 au-delà).
pub fn largest_remnant_fraction(q_r_j_per_kg: f64, q_star_prime_j_per_kg: f64) -> f64 {
    let x = q_r_j_per_kg / q_star_prime_j_per_kg;
    if x < SUPERCATASTROPHIC_Q_RATIO {
        -0.5 * (x - 1.0) + 0.5
    } else {
        (SUPERCATASTROPHIC_REMNANT_FRACTION / det_math::pow(SUPERCATASTROPHIC_Q_RATIO, ETA))
            * det_math::pow(x, ETA)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RegimeInput {
    pub m_t_kg: f64,
    pub m_p_kg: f64,
    pub r_t_m: f64,
    pub r_p_m: f64,
    pub target_mean_density_kg_m3: f64,
    pub speed_m_per_s: f64,
    pub impact_parameter: f64,
    pub material: Material,
    pub gaseous_target: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Regime {
    PerfectMerge,
    PartialAccretion,
    Cratering,
    HitAndRun,
    Erosion,
    SuperCatastrophic,
    GaseousOutOfDomain,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RegimeResult {
    pub regime: Regime,
    pub specific_energy_j_per_kg: f64,
    pub disruption_energy_j_per_kg: f64,
    pub merge_speed_m_per_s: f64,
    pub erosion_speed_m_per_s: f64,
    pub supercatastrophic_speed_m_per_s: f64,
    pub alpha: f64,
    pub b_crit: f64,
    /// `M_lr / M_tot`.
    pub largest_remnant_fraction: f64,
    /// `M_slr / M_tot` (érosion, super-catastrophique).
    pub second_remnant_fraction: Option<f64>,
    /// `γ < 2 × 10⁻⁵`.
    pub out_of_calibration: bool,
}

/// `Q'*_RD` de L&S (éq. 28, 23, 15) pour le rapport de masse `γ` et l'angle (`α`).
fn disruption_energy(input: &RegimeInput, alpha: f64) -> f64 {
    let (m_t, m_p) = (input.m_t_kg, input.m_p_kg);
    let total = m_t + m_p;
    let gamma = m_p / m_t;
    let r_c1 = det_math::cbrt(3.0 * total / (4.0 * PI * REFERENCE_DENSITY_KG_M3));
    let q_equal =
        input.material.c_star * DISRUPTION_FACTOR * PI * REFERENCE_DENSITY_KG_M3 * G * r_c1 * r_c1;
    let mu_bar = input.material.mu_bar;
    let ratio = ((gamma + 1.0) * (gamma + 1.0)) / (4.0 * gamma);
    let q_star = q_equal * det_math::pow(ratio, 2.0 / (3.0 * mu_bar) - 1.0);
    let mu_red = (m_t * m_p) / total;
    let mu_alpha = (alpha * m_p * m_t) / (alpha * m_p + m_t);
    det_math::pow(mu_red / mu_alpha, 2.0 - 1.5 * mu_bar) * q_star
}

/// Vitesse de fusion `V'_esc = sqrt(2 G M' / R')` (éq. 53), `M' = m_t + α m_p`, densité moyenne de la cible.
fn merge_speed(input: &RegimeInput, alpha: f64) -> f64 {
    let m = input.m_t_kg + alpha * input.m_p_kg;
    let r = det_math::cbrt(3.0 * m / (4.0 * PI * input.target_mean_density_kg_m3));
    (2.0 * G * m / r).sqrt()
}

fn classify(input: &RegimeInput, speeds: [f64; 3], b_crit: f64) -> Regime {
    let [merge, erosion, supercat] = speeds;
    let v = input.speed_m_per_s;
    if input.gaseous_target {
        Regime::GaseousOutOfDomain
    } else if v < merge {
        Regime::PerfectMerge
    } else if v >= supercat {
        Regime::SuperCatastrophic
    } else if v >= erosion {
        Regime::Erosion
    } else if input.impact_parameter >= b_crit {
        Regime::HitAndRun
    } else if input.m_p_kg / input.m_t_kg <= CRATERING_GAMMA_MAX {
        Regime::Cratering
    } else {
        Regime::PartialAccretion
    }
}

/// Régime de collision et seuils (annexe 8.1 de L&S 2012, impacts.md § Calcul).
pub fn regime(input: &RegimeInput) -> RegimeResult {
    let (m_t, m_p) = (input.m_t_kg, input.m_p_kg);
    let total = m_t + m_p;
    let mu_red = (m_t * m_p) / total;
    let alpha = interacting_fraction(input.r_t_m, input.r_p_m, input.impact_parameter);
    let q_r = 0.5 * mu_red * input.speed_m_per_s * input.speed_m_per_s / total;
    let q_star_prime = disruption_energy(input, alpha);
    let merge = merge_speed(input, alpha);
    let erosion = (2.0 * (2.0 * q_star_prime * m_p / total) * total / mu_red).sqrt();
    let supercat = (2.0 * (1.8 * q_star_prime) * total / mu_red).sqrt();
    let b_crit = input.r_t_m / (input.r_t_m + input.r_p_m);
    let regime = classify(input, [merge, erosion, supercat], b_crit);
    let remnant = match regime {
        Regime::PerfectMerge => 1.0,
        Regime::HitAndRun => m_t / total,
        _ => largest_remnant_fraction(q_r, q_star_prime),
    };
    let second = matches!(regime, Regime::Erosion | Regime::SuperCatastrophic)
        .then(|| (3.0 - BETA) * (1.0 - N_LR * remnant) / (N_SLR * BETA));
    RegimeResult {
        regime,
        specific_energy_j_per_kg: q_r,
        disruption_energy_j_per_kg: q_star_prime,
        merge_speed_m_per_s: merge,
        erosion_speed_m_per_s: erosion,
        supercatastrophic_speed_m_per_s: supercat,
        alpha,
        b_crit,
        largest_remnant_fraction: remnant,
        second_remnant_fraction: second,
        out_of_calibration: m_p / m_t < CALIBRATION_GAMMA_MIN,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn material_switches_at_one_thousand_km() {
        assert_eq!(material_for_target_radius(1.0e6), PLANET_MATERIAL);
        assert_eq!(material_for_target_radius(9.99e5), SMALL_BODY_MATERIAL);
    }

    #[test]
    fn gaseous_target_is_out_of_domain_whatever_the_speed() {
        let r = regime(&RegimeInput {
            m_t_kg: 1.0e27,
            m_p_kg: 1.0e7,
            r_t_m: 7.0e7,
            r_p_m: 10.0,
            target_mean_density_kg_m3: 1300.0,
            speed_m_per_s: 6.0e4,
            impact_parameter: 0.5,
            material: PLANET_MATERIAL,
            gaseous_target: true,
        });
        assert_eq!(r.regime, Regime::GaseousOutOfDomain);
    }
}
