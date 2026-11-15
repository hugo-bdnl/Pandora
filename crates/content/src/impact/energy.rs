//! Énergie d'impact (EF-26), lot P6 : `Q_diss = ½ μ_red V_i²`, équivalent TNT, énergie potentielle mutuelle et moment
//! cinétique transféré (impacts.md § Bilan d'énergie et § Fusion parfaite).
//!
//! Toutes les expressions sont commutatives en `(t, p)` (produits, sommes, négations exactes) : échanger les deux
//! corps ne change aucun bit du résultat (validation.md A3 cas 4).

use pandora_sim::constants::GRAVITATIONAL_CONSTANT_M3_PER_KG_S2;

/// Énergie d'une tonne de TNT par kilogramme, J/kg : 1 t TNT = 4,184 x 10^9 J (NIST SP 811 ; constantes.md,
/// « Constantes fondamentales »).
pub const TNT_J_PER_KG: f64 = 4.184e6;

/// Masse réduite `m_t m_p / (m_t + m_p)`, kg.
pub fn reduced_mass_kg(m_t_kg: f64, m_p_kg: f64) -> f64 {
    (m_t_kg * m_p_kg) / (m_t_kg + m_p_kg)
}

/// Énergie dissipée `½ μ_red V_i²`, J : énergie cinétique de la paire dans son référentiel du centre de masse au
/// contact ; une fusion parfaite la dissipe entièrement (EF-26).
pub fn dissipated_energy_j(m_t_kg: f64, m_p_kg: f64, speed_m_per_s: f64) -> f64 {
    0.5 * reduced_mass_kg(m_t_kg, m_p_kg) * speed_m_per_s * speed_m_per_s
}

/// Masse de TNT d'énergie équivalente, kg (`E / 4,184 x 10^6 J/kg`).
pub fn tnt_equivalent_kg(energy_j: f64) -> f64 {
    energy_j / TNT_J_PER_KG
}

/// Énergie potentielle mutuelle `G m_t m_p / (R_t + R_p)`, J, en GM : `μ_t μ_p / (G (R_t + R_p))`. Disparaît de la
/// somme d'énergie N-corps quand les deux points deviennent un seul (impacts.md § Bilan d'énergie).
pub fn mutual_potential_energy_j(mu_t: f64, mu_p: f64, r_t_m: f64, r_p_m: f64) -> f64 {
    (mu_t * mu_p) / (GRAVITATIONAL_CONSTANT_M3_PER_KG_S2 * (r_t_m + r_p_m))
}

/// `ΔL = μ_red (r_p - r_t) × (v_p - v_t)`, kg m² s⁻¹ (μ_red en kg) : part du moment cinétique orbital qui passe dans
/// la rotation du corps fusionné, non simulée en R1 (impacts.md § Fusion parfaite). `r_rel` et `v_rel` sont les
/// vecteurs relatifs du projectile par rapport à la cible.
pub fn transferred_angular_momentum(
    m_t_kg: f64,
    m_p_kg: f64,
    r_rel_m: [f64; 3],
    v_rel_m_per_s: [f64; 3],
) -> [f64; 3] {
    let mu = reduced_mass_kg(m_t_kg, m_p_kg);
    let (r, v) = (r_rel_m, v_rel_m_per_s);
    [
        mu * (r[1] * v[2] - r[2] * v[1]),
        mu * (r[2] * v[0] - r[0] * v[2]),
        mu * (r[0] * v[1] - r[1] * v[0]),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_masses_dissipate_a_quarter_of_m_v_squared() {
        assert_eq!(
            dissipated_energy_j(2.0, 2.0, 3.0),
            0.25 * 2.0 * 9.0 * 2.0 / 2.0 * 2.0 / 2.0
        );
        assert_eq!(reduced_mass_kg(2.0, 2.0), 1.0);
    }

    #[test]
    fn angular_momentum_is_orthogonal_to_both_vectors() {
        let l = transferred_angular_momentum(5.0, 3.0, [1.0, 2.0, 3.0], [-1.0, 0.5, 2.0]);
        let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        assert!(dot(l, [1.0, 2.0, 3.0]).abs() < 1e-12);
        assert!(dot(l, [-1.0, 0.5, 2.0]).abs() < 1e-12);
    }

    #[test]
    fn mutual_potential_is_the_newton_energy_of_the_masses() {
        let (m_t, m_p) = (4.0e22, 1.0e7);
        let direct = GRAVITATIONAL_CONSTANT_M3_PER_KG_S2 * m_t * m_p / 1.0e6;
        let from_gm = mutual_potential_energy_j(
            GRAVITATIONAL_CONSTANT_M3_PER_KG_S2 * m_t,
            GRAVITATIONAL_CONSTANT_M3_PER_KG_S2 * m_p,
            9.0e5,
            1.0e5,
        );
        assert!((from_gm / direct - 1.0).abs() < 1e-14);
    }
}
