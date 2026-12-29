//! `TOL-89` (a) à (c), `TOL-91`, `TOL-99` (a) à (c) : fonctions pures contre les tableaux d'EVA § 1.

use pandora_model::emission::{LUMINOSITY_SUN_NOMINAL_W, luminosity_w};
use pandora_sim::constants::{AU_M, GM_SUN_NOMINAL_M3_PER_S2};

use super::*;

/// `(M0, nature, M_reste, M_bar, f_fb, M_ej, M_nu, rayon m)` d'EVA § 1.3 (lignes prévues et forcées).
type Row = (f64, Nature, f64, f64, f64, f64, f64, f64);

const NS: Nature = Nature::NeutronStar;
const BH: Nature = Nature::BlackHole;
#[rustfmt::skip]
const FORCED: [Row; 8] = [
    (8.25, NS, 1.107936, 1.2, 0.029591, 7.05, 0.092064, 12_450.0),
    (10.0, NS, 1.107936, 1.2, 0.024093, 8.8, 0.092064, 12_450.0),
    (15.0, NS, 1.314028, 1.443528, 0.050516, 13.556472, 0.129500, 12_450.0),
    (20.0, NS, 1.701225, 1.918288, 0.123376, 18.081712, 0.217063, 12_450.0),
    (23.0, NS, 1.896497, 2.166250, 0.165332, 20.833750, 0.269753, 12_450.0),
    (28.0, NS, 1.107936, 1.2, 0.026323, 26.8, 0.092064, 12_450.0),
    (40.0, BH, 5.923078, 6.581198, 0.632574, 33.418802, 0.658120, 17_492.3),
    (60.0, BH, 5.501857, 6.113175, 0.623558, 53.886825, 0.611318, 16_248.4),
];

fn check(label: &str, p: &Products, row: &Row) -> f64 {
    let (_, nature, remnant, baryonic, f_fb, ejected, neutrino, radius) = *row;
    assert_eq!(p.nature, nature, "{label}");
    let mut worst = 0.0_f64;
    for (got, want) in [
        (p.remnant_solar, remnant),
        (p.baryonic_solar, baryonic),
        (p.fallback_fraction, f_fb),
        (p.ejected_solar, ejected),
        (p.neutrino_solar, neutrino),
    ] {
        worst = worst.max((got - want).abs());
    }
    assert!(worst <= 1.0e-6, "{label} : {worst:e} ({p:?})");
    let got = remnant::values(nature, p.remnant_solar * GM_SUN_NOMINAL_M3_PER_S2).radius_m;
    let relative = (got / radius - 1.0).abs();
    assert!(relative <= 1.0e-5, "{label} : rayon {got}");
    println!("{label} : masses {worst:.1e} M☉, rayon {relative:.1e}");
    worst
}

#[test]
fn tol89a_nature_masses_and_radius_match_the_table() {
    let mut worst = 0.0_f64;
    for row in &FORCED {
        let end = end_of_life(row.0);
        worst = worst.max(check(&format!("M0 = {}", row.0), &end.forced, row));
    }
    // 28 M☉ : prévu sans explosion.
    let collapse = end_of_life(28.0).collapse.expect("effondrement direct");
    #[rustfmt::skip]
    let predicted = (28.0, BH, 7.7382, 8.598, 1.0, 28.0 - 8.598, 8.598 - 7.7382, 22_852.8);
    worst = worst.max(check("28 M☉ prévu", &collapse, &predicted));
    println!("TOL-89 (a) : pire écart {worst:.2e} M☉ (tolérance 1e-6)");
    let light = end_of_life(8.0);
    assert_eq!(light.fate, ModelFate::BelowThreshold);
    assert_eq!(light.forced.nature, Nature::Destroyed);
    assert_eq!(light.forced.remnant_solar, 0.0);
    assert_eq!(light.forced.ejected_solar, 8.0);
}

#[test]
fn tol89_threshold_islands_and_domain() {
    assert!(!explodes(8.203307) && explodes(8.203309));
    for (m0, fate, nature) in [
        (8.21, ModelFate::Explodes, NS),
        (23.38, ModelFate::Explodes, NS),
        (23.40, ModelFate::DirectCollapse, NS),
        (33.16, ModelFate::DirectCollapse, NS),
        (33.18, ModelFate::Explodes, BH),
        (50.69, ModelFate::Explodes, BH),
        (50.71, ModelFate::DirectCollapse, NS),
        (59.69, ModelFate::DirectCollapse, NS),
        (59.71, ModelFate::Explodes, BH),
    ] {
        let end = end_of_life(m0);
        assert_eq!((end.fate, end.forced.nature), (fate, nature), "{m0}");
    }
    assert!(!end_of_life(50.0).extrapolated);
    assert!(end_of_life(50.1).extrapolated && !end_of_life(50.1).beyond_model);
    let huge = end_of_life(300.0);
    assert!(huge.beyond_model);
    assert_eq!(table_at(300.0), table_at(100.0));
    assert_eq!(
        huge.forced.ejected_solar,
        300.0 - huge.forced.baryonic_solar
    );
}

#[test]
fn tol89b_the_mass_balance_closes() {
    let mut worst = 0.0_f64;
    for i in 1..=4000 {
        let m0 = 0.1 + 0.05 * f64::from(i);
        let p = end_of_life(m0).forced;
        let sum = p.remnant_solar + p.ejected_solar + p.neutrino_solar;
        worst = worst.max((m0 - sum).abs() / m0);
    }
    println!("TOL-89 (b) : {worst:.2e} (tolérance 1e-12)");
    assert!(worst <= 1.0e-12);
}

#[test]
fn tol89c_the_kick_law_over_1e5_seeds() {
    let n = 100_000_u32;
    let (mut sum, mut square) = (0.0, 0.0);
    let mut direction = [0.0; 3];
    for seed in 0..u64::from(n) {
        let d = kick::draw(seed);
        assert!(d.z.abs() <= 3.0);
        let ln_v = det_math::ln(kick::speed_m_per_s(d.z, 1.0) / 1000.0);
        sum += ln_v;
        square += ln_v * ln_v;
        let norm: f64 = d.direction.iter().map(|x| x * x).sum::<f64>();
        assert!((norm - 1.0).abs() < 1.0e-12);
        for (s, x) in direction.iter_mut().zip(d.direction) {
            *s += x;
        }
    }
    let n = f64::from(n);
    let mean = sum / n;
    let deviation = (square / n - mean * mean).sqrt();
    let components = direction.map(|s| s / n);
    println!("TOL-89 (c) : moyenne {mean:.5}, écart type {deviation:.5}, n {components:?}");
    assert!((mean - 5.6).abs() <= 0.010);
    assert!((deviation - 0.671).abs() <= 0.008);
    assert!(components.iter().all(|c| c.abs() <= 0.01));
    assert_eq!(kick::draw(7), kick::draw(7));
    assert_ne!(kick::draw(7), kick::draw(8));
}

#[test]
fn tol99c_the_reduction_and_the_shown_speed_match_the_table() {
    let mut worst = 0.0_f64;
    for (m0, f, v_km_s) in [
        (10.0, 1.0, 270.4264),
        (15.0, 0.949484, 256.7656),
        (20.0, 0.876624, 237.0623),
        (28.0, 1.0, 270.4264),
        (40.0, 0.367426, 99.3618),
    ] {
        let reduction = end_of_life(m0).kick_reduction;
        let speed = kick::speed_m_per_s(0.0, reduction) / 1000.0;
        worst = worst.max((speed / v_km_s - 1.0).abs());
        assert!((reduction - f).abs() <= 1.0e-6, "{m0} : f = {reduction}");
    }
    println!("TOL-99 (c) : {worst:.2e} (tolérance 1e-6)");
    assert!(worst <= 1.0e-6);
}

#[test]
fn tol91_received_energy_matches_the_formula_and_the_table() {
    let (earth_r, earth_gm) = (6.371e6, 3.986_004e14);
    let (jupiter_r, jupiter_gm) = (6.9911e7, 1.266_865e17);
    let mut worst = 0.0_f64;
    for (distance_au, radius, gm, fluence, energy, binding, ratio) in [
        (
            1.0,
            earth_r,
            earth_gm,
            7.218307e20,
            9.204529e34,
            2.241883e32,
            410.571,
        ),
        (
            2.0,
            earth_r,
            earth_gm,
            1.804577e20,
            2.301132e34,
            2.241883e32,
            102.643,
        ),
        (
            30.0,
            earth_r,
            earth_gm,
            8.020341e17,
            1.022725e32,
            2.241883e32,
            0.45619,
        ),
        (
            5.2,
            jupiter_r,
            jupiter_gm,
            2.669492e19,
            4.098921e35,
            2.063768e36,
            0.198613,
        ),
    ] {
        let d = distance_au * AU_M;
        let r = energy::received(d, radius, gm);
        let formula = energy::EXPLOSION_ENERGY_J / (4.0 * std::f64::consts::PI * d * d);
        assert!((r.fluence_j_per_m2 / formula - 1.0).abs() <= 1.0e-12);
        for (got, want) in [
            (r.fluence_j_per_m2, fluence),
            (r.energy_j, energy),
            (r.binding_j, binding),
            (r.ratio, ratio),
        ] {
            worst = worst.max((got / want - 1.0).abs());
        }
    }
    println!("TOL-91 (a) : écart au tableau {worst:.2e} (tolérance 1e-5)");
    assert!(worst <= 1.0e-5);
    let far = 4.2465 * 9.460_730_472_580_8e15;
    let fluence = energy::received(far, earth_r, earth_gm).fluence_j_per_m2;
    assert!((fluence / 1.0009e10 - 1.0).abs() <= 1.0e-4, "{fluence:e}");
    let near = energy::received(AU_M, earth_r, earth_gm);
    let twice = energy::received(2.0 * AU_M, earth_r, earth_gm);
    assert!((near.fluence_j_per_m2 / twice.fluence_j_per_m2 / 4.0 - 1.0).abs() <= 1.0e-12);
    assert!(energy::received(20.26 * AU_M, earth_r, earth_gm).destruction_possible());
    assert!(!energy::received(20.27 * AU_M, earth_r, earth_gm).destruction_possible());
}

#[test]
fn tol99ab_neutron_star_temperature_and_luminosity() {
    let mut worst = 0.0_f64;
    for (mass, l, t) in [
        (1.107936, 2.141443, 1_650_552.0),
        (1.314028, 2.399384, 1_698_156.0),
        (1.701225, 2.850173, 1_772_844.0),
        (1.896497, 3.064301, 1_805_242.0),
    ] {
        let v = remnant::values(NS, mass * GM_SUN_NOMINAL_M3_PER_S2);
        let formula = 0.02 * det_math::pow(mass, 2.0 / 3.0) / 0.01;
        let got_l = remnant::neutron_star_luminosity_w(mass) / LUMINOSITY_SUN_NOMINAL_W;
        assert!((got_l / formula - 1.0).abs() <= 1.0e-12);
        let formula_t = 5772.0
            * det_math::pow(
                formula / ((12_450.0 / 6.957e8) * (12_450.0 / 6.957e8)),
                0.25,
            );
        assert!((v.temperature_k / formula_t - 1.0).abs() <= 1.0e-12);
        worst = worst
            .max((got_l / l - 1.0).abs())
            .max((v.temperature_k / t - 1.0).abs());
        // (b) : la forme normalisée redonne la luminosité.
        let back = luminosity_w(v.radius_m, v.temperature_k);
        assert!((back / remnant::neutron_star_luminosity_w(mass) - 1.0).abs() <= 1.0e-12);
    }
    println!("TOL-99 (a) : écart au tableau {worst:.2e} (tolérance 1e-6)");
    assert!(worst <= 1.0e-6);
    let hole = remnant::values(BH, 5.0 * GM_SUN_NOMINAL_M3_PER_S2);
    assert_eq!((hole.temperature_k, hole.luminosity_w), (0.0, 0.0));
}
