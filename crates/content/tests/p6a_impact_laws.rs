//! Lot P6a : lois d'impact (EF-26 à EF-29b), tests a1 à a9 de `docs/architecture/plan-p6.md`.
//!
//! Les valeurs attendues viennent de `docs/physics/` (section citée à chaque test), jamais de l'implémentation ;
//! les tolérances de `docs/physics/tolerances.md`. Les nombres affichés avec peu de chiffres sont comparés à la
//! précision affichée (demi-unité du dernier chiffre), voir `assert_displayed`.

// Les deux fichiers de test partagent les mêmes imports ; chacun n'en utilise qu'une partie.
#![allow(unused_imports)]

mod p6a_support;

use p6a_support::*;
use std::collections::BTreeMap;

use pandora_content::impact::crater::{
    Crater, CraterInput, CraterKind, crater, transition_diameter_m,
};
use pandora_content::impact::energy::{
    TNT_J_PER_KG, dissipated_energy_j, mutual_potential_energy_j, reduced_mass_kg,
    tnt_equivalent_kg, transferred_angular_momentum,
};
use pandora_content::impact::geometry::impact_geometry;
use pandora_content::impact::regime::{
    Material, Regime, RegimeInput, RegimeResult, interacting_fraction, largest_remnant_fraction,
    material_for_target_radius, regime,
};
use pandora_content::impact::report::{ImpactInputs, impact_mass_m3_per_s2, impact_report};
use pandora_content::impact::roche::fluid_roche_limit_m;
use pandora_events::Report;
use pandora_model::{
    CategoryId, EventId, Object, ObjectId, PropertyKey, Provenance, Quantity, RegionId,
    StateVector, Unit,
};
use pandora_sim::compensated_sum::kahan_add;
use pandora_sim::constants::GRAVITATIONAL_CONSTANT_M3_PER_KG_S2 as G;
use pandora_sim::det_math;
use pandora_sim::tidal::{self, impact_mass_m3_per_s2 as sim_impact_mass};

// ---------------------------------------------------------------------------------------------------------------
// a1 : énergie (EF-26, TOL-22)

#[test]
fn a1_dissipated_energy_matches_a_compensated_sum_and_the_tnt_factor() {
    // validation.md § Collisions et impacts, EF-26 : `Q_diss` contre `½ μ_red V_i²` recalculé indépendamment en somme
    // compensée. Recalcul : énergie cinétique de la paire dans son référentiel du centre de masse, composante par
    // composante, `Σ_i ½ m_i |v_i − v_cm|²` (impacts.md § Bilan d'énergie).
    let m_t = MU_MOON / G;
    let m_p = sphere_mass_kg(3000.0, 10.0);
    let v_p = [-14_142.135_623_730_95, 0.0, 14_142.135_623_730_95];
    let total = m_t + m_p;
    let v_cm: Vec<f64> = v_p.iter().map(|v| (m_p * v) / total).collect();
    let (mut sum, mut comp) = (0.0, 0.0);
    for k in 0..3 {
        kahan_add(&mut sum, &mut comp, 0.5 * m_t * v_cm[k] * v_cm[k]);
        let d = v_p[k] - v_cm[k];
        kahan_add(&mut sum, &mut comp, 0.5 * m_p * d * d);
    }
    let reference = sum - comp;
    let speed = 20_000.0;
    let q = dissipated_energy_j(m_t, m_p, speed);
    assert_rel(q, reference, 1e-9, "Q_diss (TOL-22)");
    assert_rel(
        q,
        0.5 * reduced_mass_kg(m_t, m_p) * speed * speed,
        1e-15,
        "Q_diss = ½ μ_red V²",
    );
    // impacts.md cas A : 2,5133 × 10¹⁵ J, 600,7 kt de TNT.
    assert_displayed(q, "2.5133e15", "cas A Q_diss");
    assert_eq!(
        TNT_J_PER_KG, 4.184e6,
        "1 t TNT = 4,184 × 10⁹ J (NIST SP 811)"
    );
    assert_displayed(tnt_equivalent_kg(q) / 1.0e3, "6.007e5", "TNT en t");
    assert_rel(tnt_equivalent_kg(4.184e9), 1.0e3, 1e-15, "1 t TNT");
}

// ---------------------------------------------------------------------------------------------------------------
// a2 : cratère, Collins et al. 2005, Table 6 (EF-27, TOL-25)

fn collins_crater(diameter_m: f64) -> Crater {
    crater(&CraterInput {
        projectile_density_kg_m3: 2700.0,
        target_density_kg_m3: 2750.0,
        projectile_diameter_m: diameter_m,
        speed_m_per_s: 20_000.0,
        surface_gravity_m_per_s2: 9.81,
        angle_from_horizontal_rad: PI / 4.0,
    })
}

#[test]
fn a2_collins_table_6_final_diameters_and_type() {
    // impacts.md § Cratère, cas de test publiés : 1,75 km -> 23,7 km ; 18 km -> 186 km ; complexes ; TOL-25 = 1 %.
    let small = collins_crater(1750.0);
    let large = collins_crater(18_000.0);
    assert_rel(small.final_diameter_m, 23_700.0, 0.01, "D_fr 1,75 km");
    assert_rel(large.final_diameter_m, 186_000.0, 0.01, "D_fr 18 km");
    assert_eq!(small.kind, CraterKind::Complex);
    assert_eq!(large.kind, CraterKind::Complex);
    // Même table : le cas simple se reconnaît à 1,25 D_tc <= D_c (Terre : D_tc <= 2,56 km).
    let tiny = collins_crater(100.0);
    assert!(tiny.transient_diameter_m < 2_560.0);
    assert_eq!(tiny.kind, CraterKind::Simple);
    assert_rel(
        tiny.final_diameter_m,
        1.25 * tiny.transient_diameter_m,
        1e-15,
        "D_fr simple = 1,25 D_tc",
    );
    // D_c : Terre 3,2 km (Collins) ; échelle en 1/g avec g_Terre = 9,82 (impacts.md § Cratère).
    assert_eq!(transition_diameter_m(9.82), 3200.0);
    assert_rel(
        transition_diameter_m(9.82 / 2.0),
        6400.0,
        1e-15,
        "D_c en 1/g",
    );
}

// ---------------------------------------------------------------------------------------------------------------
// a3 : cas de référence A, B, C, C' (EF-27 à EF-29, TOL-26)

#[test]
fn a3_case_a_demo_meteor_on_the_moon() {
    // impacts.md § Cas de référence chiffrés, cas A ; chaque grandeur à la précision affichée, régime identique.
    let m_t = MU_MOON / G;
    let m_p = sphere_mass_kg(3000.0, 10.0);
    let rho_t = mean_density(MU_MOON, R_MOON);
    assert_displayed(rho_t, "3343.88", "ρ_t");
    let g = MU_MOON / (R_MOON * R_MOON);
    assert_displayed(g, "1.6242", "g");
    let c = crater(&CraterInput {
        projectile_density_kg_m3: 3000.0,
        target_density_kg_m3: rho_t,
        projectile_diameter_m: 20.0,
        speed_m_per_s: 20_000.0,
        surface_gravity_m_per_s2: g,
        angle_from_horizontal_rad: PI / 4.0,
    });
    assert_displayed(c.transient_diameter_m, "724.2", "D_tc");
    assert_displayed(c.final_diameter_m, "905.3", "D_fr");
    assert_displayed(c.transient_volume_m3, "5.274e7", "V_tc");
    assert_displayed(rho_t * c.transient_volume_m3, "1.763e11", "M_ej");
    assert_eq!(c.kind, CraterKind::Simple);
    // Écart de la documentation : impacts.md donne D_c = 19,33 km, ce qui correspond à g_Terre = 9,81 ; la formule
    // écrite (3,2 km × 9,82 / g) et le tableau « Lune : 19,3 km » donnent 19,35 km. On applique la formule écrite et
    // on compare à 19,3 km (précision affichée du paragraphe « Lune : 19,3 km »).
    assert_displayed(c.transition_diameter_m, "1.93e4", "D_c Lune");
    let r = regime(&RegimeInput {
        m_t_kg: m_t,
        m_p_kg: m_p,
        r_t_m: R_MOON,
        r_p_m: 10.0,
        target_mean_density_kg_m3: rho_t,
        speed_m_per_s: 20_000.0,
        impact_parameter: det_math::cos(PI / 4.0),
        material: material_for_target_radius(R_MOON),
        gaseous_target: false,
    });
    assert_eq!(r.regime, Regime::Cratering);
    assert_displayed(r.merge_speed_m_per_s, "2375.7", "V'_esc");
    assert_eq!(material_for_target_radius(R_MOON).c_star, 1.9);
    assert!(r.out_of_calibration, "γ ~ 1,7e-16 < 2e-5");
    // M_deb ≈ 0 : fraction du plus gros fragment égale à 1 à l'arrondi.
    assert!((1.0 - r.largest_remnant_fraction).abs() < 1e-12);
}

fn earth_mars_case_b() -> RegimeResult {
    // Cas B : GM Mars-système sur la Terre, R_p = 3389,5 km, V_i = 1,1 √(2 G M_tot / (R_t + R_p)), b = 0,7.
    let v_i = 1.1 * ((2.0 * (MU_EARTH + MU_MARS)) / (R_EARTH + R_MARS)).sqrt();
    assert_displayed(v_i, "10461.7", "V_i du cas B");
    regime(&RegimeInput {
        m_t_kg: MU_EARTH / G,
        m_p_kg: MU_MARS / G,
        r_t_m: R_EARTH,
        r_p_m: R_MARS,
        target_mean_density_kg_m3: mean_density(MU_EARTH, R_EARTH),
        speed_m_per_s: v_i,
        impact_parameter: 0.7,
        material: material_for_target_radius(R_EARTH),
        gaseous_target: false,
    })
}

#[test]
fn a3_case_b_mars_on_earth_is_a_perfect_merge() {
    let r = earth_mars_case_b();
    assert_displayed(r.alpha, "0.3985", "α");
    assert_displayed(r.b_crit, "0.6527", "b_crit");
    assert_displayed(r.merge_speed_m_per_s, "11343.6", "V'_esc");
    assert_eq!(r.regime, Regime::PerfectMerge);
    assert_eq!(material_for_target_radius(R_EARTH).c_star, 1.9);
}

fn ceres_vesta(speed: f64) -> RegimeResult {
    regime(&RegimeInput {
        m_t_kg: MU_CERES / G,
        m_p_kg: MU_VESTA / G,
        r_t_m: R_CERES,
        r_p_m: R_VESTA,
        target_mean_density_kg_m3: mean_density(MU_CERES, R_CERES),
        speed_m_per_s: speed,
        impact_parameter: 0.0,
        material: material_for_target_radius(R_CERES),
        gaseous_target: false,
    })
}

#[test]
fn a3_cases_c_and_c_prime_vesta_on_ceres() {
    let c = ceres_vesta(5000.0);
    assert_eq!(material_for_target_radius(R_CERES).c_star, 5.0);
    assert_displayed(c.disruption_energy_j_per_kg, "4.969e5", "Q'*_RD");
    assert_displayed(c.erosion_speed_m_per_s, "1592.6", "V_ero");
    assert_displayed(c.supercatastrophic_speed_m_per_s, "3248.5", "V_sc");
    assert_eq!(c.regime, Regime::SuperCatastrophic);
    assert_displayed(c.largest_remnant_fraction, "0.02742", "M_lr/M_tot");
    assert!(c.second_remnant_fraction.is_some());
    let slow = ceres_vesta(500.0);
    assert_displayed(slow.merge_speed_m_per_s, "560.1", "V'_esc du cas C'");
    assert_eq!(slow.regime, Regime::PerfectMerge);
    assert_eq!(slow.largest_remnant_fraction, 1.0);
}

// ---------------------------------------------------------------------------------------------------------------
// a4 : Leinhardt & Stewart 2012, Table 1 (EF-28, TOL-32 à TOL-34)

/// Cible PKDGRAV de la Table 1 (impacts.md § Régime, cas de test) : M = 4,2 × 10¹⁵ kg, R = 10 km, même densité.
const PKD_MASS_KG: f64 = 4.2e15;
const PKD_RADIUS_M: f64 = 10_000.0;

fn pkd_projectile_radius(gamma: f64) -> f64 {
    PKD_RADIUS_M * det_math::cbrt(gamma)
}

#[test]
fn a4_alpha_column_of_table_1() {
    // TOL-32 : ± 0,005 absolu.
    let rows = [
        (1.0, 0.35, 0.72),
        (1.0, 0.70, 0.22),
        (1.0, 0.90, 0.03),
        (0.25, 0.35, 0.93),
        (0.25, 0.70, 0.33),
        (0.25, 0.90, 0.05),
        (0.1, 0.70, 0.46),
        (0.1, 0.90, 0.07),
        (0.025, 0.70, 0.74),
        (0.025, 0.90, 0.12),
    ];
    for (gamma, b, expected) in rows {
        let alpha = interacting_fraction(PKD_RADIUS_M, pkd_projectile_radius(gamma), b);
        assert!(
            (alpha - expected).abs() <= 0.005,
            "γ={gamma} b={b} : α = {alpha} contre {expected}"
        );
    }
    // éq. 11 : α = 1 quand l >= 2 R_p (impact frontal).
    assert_eq!(interacting_fraction(10_000.0, 5_000.0, 0.0), 1.0);
}

#[test]
fn a4_universal_law_row_of_table_1() {
    // TOL-33 : ± 0,01 ; ligne γ = 0,25, b = 0, V = 30 m/s : Q_R = 72, Q'* = 130 -> 0,72.
    let f = largest_remnant_fraction(72.0, 130.0);
    assert!((f - 0.72).abs() <= 0.01, "M_lr/M_tot = {f}");
    // éq. 5 et 44 se raccordent à Q_R/Q'* = 1,8 : M_lr/M_tot = 0,1.
    let low = largest_remnant_fraction(1.8 * (1.0 - 1e-12), 1.0);
    let high = largest_remnant_fraction(1.8, 1.0);
    assert!((low - 0.1).abs() < 1e-9 && (high - 0.1).abs() < 1e-12);
    assert_eq!(largest_remnant_fraction(0.0, 1.0), 1.0);
}

#[test]
fn a4_disruption_energy_model_is_within_a_factor_2_of_table_1() {
    // TOL-34 : facteur 2 ; c* = 5,5 et μ̄ = 0,365 (meilleur ajustement PKDGRAV), b = 0.
    let material = Material {
        c_star: 5.5,
        mu_bar: 0.365,
    };
    for (gamma, empirical) in [(1.0, 110.0), (0.25, 130.0), (0.1, 160.0), (0.025, 640.0)] {
        let r = regime(&RegimeInput {
            m_t_kg: PKD_MASS_KG,
            m_p_kg: gamma * PKD_MASS_KG,
            r_t_m: PKD_RADIUS_M,
            r_p_m: pkd_projectile_radius(gamma),
            target_mean_density_kg_m3: PKD_MASS_KG / ((4.0 / 3.0) * PI * 1.0e12),
            speed_m_per_s: 30.0,
            impact_parameter: 0.0,
            material,
            gaseous_target: false,
        });
        let ratio = r.disruption_energy_j_per_kg / empirical;
        assert!(
            (0.5..=2.0).contains(&ratio),
            "γ={gamma} : modèle {} contre {empirical}",
            r.disruption_energy_j_per_kg
        );
    }
}

// ---------------------------------------------------------------------------------------------------------------
// a6 : limite de Roche (EF-29b)

#[test]
fn a6_fluid_roche_limit_values_in_gm_form() {
    // impacts.md § Règle sans état, valeurs de test (précision affichée), validation.md A2 cas 6.
    let moon_earth = fluid_roche_limit_m(R_MOON, MU_EARTH, MU_MOON);
    assert_displayed(moon_earth / 1e3, "18485.28", "Lune / Terre, km");
    let earth_sun = fluid_roche_limit_m(R_EARTH, MU_SUN, MU_EARTH);
    assert_displayed(earth_sun / 1e3, "1084495.7", "Terre / Soleil, km");
    let mu_s = G * sphere_mass_kg(3000.0, 1000.0);
    assert_displayed(mu_s, "838.717", "μ_S de la masse-test");
    let test_mass = fluid_roche_limit_m(1000.0, MU_EARTH, mu_s);
    assert_displayed(test_mass / 1e3, "19166.19", "masse-test / Terre, km");
    assert_eq!(
        tidal::fluid_roche_limit_m(1000.0, MU_EARTH, mu_s),
        test_mass
    );
    assert_eq!(tidal::fluid_roche_limit_m(0.0, MU_EARTH, mu_s), 0.0);
    assert_eq!(tidal::fluid_roche_limit_m(1000.0, MU_EARTH, 0.0), 0.0);
    assert_eq!(tidal::fluid_roche_limit_m(-1.0, MU_EARTH, mu_s), 0.0);
}

#[test]
fn a6_roche_applies_up_to_a_ratio_of_exactly_one_tenth() {
    // R1 d'impacts.md : μ_S <= 0,1 μ_P ; A2 cas 4 : 0,2 μ_P non éligible.
    assert!(tidal::roche_applies(MU_EARTH, 0.1 * MU_EARTH));
    let just_above = f64::from_bits((0.1 * MU_EARTH).to_bits() + 1);
    assert!(!tidal::roche_applies(MU_EARTH, just_above));
    assert!(!tidal::roche_applies(MU_EARTH, 0.2 * MU_EARTH));
    assert!(tidal::roche_applies(MU_EARTH, MU_MOON));
    assert!(
        !tidal::roche_applies(MU_EARTH, 0.0),
        "μ_S nul : pas de limite"
    );
}

/// Périastre de la conique à deux corps par le vecteur excentricité (formule indépendante de l'implémentation, qui
/// passe par l'énergie) : `q = h² / (μ (1 + e))`.
fn conic_periapsis(mu: f64, r: [f64; 3], v: [f64; 3]) -> f64 {
    let rn = (r[0] * r[0] + r[1] * r[1] + r[2] * r[2]).sqrt();
    let v2 = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
    let rv = r[0] * v[0] + r[1] * v[1] + r[2] * v[2];
    let h = [
        r[1] * v[2] - r[2] * v[1],
        r[2] * v[0] - r[0] * v[2],
        r[0] * v[1] - r[1] * v[0],
    ];
    let h2 = h[0] * h[0] + h[1] * h[1] + h[2] * h[2];
    let e: Vec<f64> = (0..3)
        .map(|k| ((v2 - mu / rn) * r[k] - rv * v[k]) / mu)
        .collect();
    let e_norm = (e[0] * e[0] + e[1] * e[1] + e[2] * e[2]).sqrt();
    h2 / (mu * (1.0 + e_norm))
}

#[test]
fn a6_osculating_periapsis_follows_the_given_mu() {
    // validation.md A2 cas 5 : μ_rel = μ_P (masse-test) contre μ_P + μ_S (paire massive), même état : valeurs
    // différentes, chacune égale à la conique à deux corps correspondante, 10⁻¹² relatif.
    let r = [2.0e7, 3.0e6, -1.0e6];
    let v = [-1500.0, 4200.0, 600.0];
    let mu_p = MU_EARTH;
    let mu_s = 0.1 * MU_EARTH;
    let q_test_mass = tidal::osculating_periapsis_m(mu_p, r, v);
    let q_massive = tidal::osculating_periapsis_m(mu_p + mu_s, r, v);
    assert_rel(
        q_test_mass,
        conic_periapsis(mu_p, r, v),
        1e-12,
        "q sous μ_P",
    );
    assert_rel(
        q_massive,
        conic_periapsis(mu_p + mu_s, r, v),
        1e-12,
        "q sous μ_P + μ_S",
    );
    assert!((q_test_mass - q_massive).abs() / q_massive > 1e-3);
}

#[test]
fn a6_impact_mass_rule_of_a5() {
    // validation.md A5 : gm = 446 300 (Eros) ; gm = 0 et mass = 10¹² kg ; ni l'un ni l'autre ; gm prime sur mass.
    assert_eq!(sim_impact_mass(446_300.0, 0.0), Some(446_300.0));
    assert_eq!(sim_impact_mass(0.0, 1.0e12), Some(G * 1.0e12));
    assert_eq!(sim_impact_mass(0.0, 0.0), None);
    assert_eq!(sim_impact_mass(446_300.0, 1.0e20), Some(446_300.0));
    assert_eq!(sim_impact_mass(f64::NAN, f64::NAN), None);
    let eros = object(
        20,
        "test_mass",
        Some("433;"),
        Some(446_300.0),
        None,
        Some(8_420.0),
    );
    assert_eq!(impact_mass_m3_per_s2(&eros), Some(446_300.0));
    let with_mass = object(21, "test_mass", None, None, Some(1.0e12), None);
    assert_eq!(impact_mass_m3_per_s2(&with_mass), Some(G * 1.0e12));
    let unknown = object(22, "test_mass", None, None, None, Some(1.0));
    assert_eq!(impact_mass_m3_per_s2(&unknown), None);
}
