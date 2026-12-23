//! Lot 1b-1 d'E2.1 : valeurs par défaut (CA-170, TOL-81, TOL-28), température d'équilibre (CA-176, TOL-82), limite de
//! cohésion (TX-18). Références : `docs/physics/creation-astres.md` §§ 1, 2, 3 et 5, `docs/physics/etoiles.md`.
//! Les valeurs à 17 chiffres viennent d'une évaluation indépendante des mêmes formules (Python, double précision).

mod e21_support;

use e21_support::*;
use pandora_content::creator::{
    ValueMark, breakup_period_s, equilibrium_temperature_k, exceeds_cohesion_limit,
    planet_defaults, planet_radius_earths, star_defaults,
};
use pandora_model::emission::{Emission, luminosity_w};
use pandora_model::{Composition, CompositionClass};
use pandora_sim::constants::{EARTH_MASS_KG, GM_SUN_M3_PER_S2};

const TOL_81_FORMULA: f64 = 1.0e-12;
const TOL_81_TABLE: f64 = 1.0e-6;
const TOL_82_FORMULA: f64 = 1.0e-12;
const TOL_82_TABLE: f64 = 1.0e-6;
const TOL_28_TABLE: f64 = 1.0e-6;

fn comp(ice: f64, gas: f64) -> Composition {
    Composition::new(ice, gas).expect("composition")
}

/// (m, x_i, x_g, tableau de CRA § 2.1 à 6 décimales, évaluation indépendante)
#[rustfmt::skip]
const RADII: [(f64, f64, f64, f64, f64); 12] = [
    (1.0,    0.0,  0.0,   1.000000,  1.0),
    (1.0,    0.5,  0.0,   1.207228,  1.207_227_731_617_975_4),
    (1.0,    1.0,  0.0,   1.414455,  1.414_455_463_235_951),
    (0.1,    0.0,  0.0,   0.487367,  0.487_366_666_666_666_8),
    (0.001,  0.0,  0.0,   0.115421,  0.115_420_842_329_171_17),
    (5.0,    0.25, 0.0,   1.685407,  1.68540678679977),
    (5.0,    0.0,  0.05,  2.971508,  2.971_507_951_054_311),
    (10.0,   0.3,  0.1,   3.911773,  3.911_772_664_207_072_5),
    (18.5,   0.3,  0.1,   3.723387,  3.723_387_488_052_298),
    (30.0,   0.2,  0.3,   5.855372,  5.855_372_331_503_349),
    (95.16,  0.13, 0.737, 9.725590,  9.725_590_077_187_274),
    (317.83, 0.04, 0.92,  11.502851, 11.502_851_458_913_245),
];

#[test]
fn planet_radius_tol_81() {
    let (mut worst_formula, mut worst_table) = (0.0_f64, 0.0_f64);
    for (m, ice, gas, table, formula) in RADII {
        let got = planet_radius_earths(m, &comp(ice, gas));
        // Le tableau est à 6 décimales : l'arrondi de 0,115421 (1,4e-6 relatif) dépasse à lui seul TOL-81 ; pour ce seul
        // cas, l'écart au tableau est compté au-delà d'une demi-unité du dernier chiffre.
        let table_error = if m < 0.01 {
            println!(
                "TOL-81 : {m} M⊕, écart brut au tableau {:e}",
                rel(got, table)
            );
            ((got - table).abs() - 5.0e-7).max(0.0) / table
        } else {
            rel(got, table)
        };
        worst_formula = worst_formula.max(rel(got, formula));
        worst_table = worst_table.max(table_error);
        assert!(
            rel(got, formula) <= TOL_81_FORMULA,
            "({m}, {ice}, {gas}) : {got} contre {formula}"
        );
        assert!(
            table_error <= TOL_81_TABLE,
            "({m}, {ice}, {gas}) : {got} contre le tableau {table}"
        );
    }
    // Branches non couvertes par le tableau : noyau 0, m > 3594, gaz pur.
    for (m, ice, gas, formula) in [
        (77.0, 0.0, 0.5, 8.068_463_010_516_403),
        (5000.0, 0.1, 0.5, 7.678_034_757_958_091),
        (50.0, 0.0, 1.0, 11.081_562_145_213_061),
    ] {
        let got = planet_radius_earths(m, &comp(ice, gas));
        worst_formula = worst_formula.max(rel(got, formula));
        assert!(
            rel(got, formula) <= TOL_81_FORMULA,
            "({m}, {ice}, {gas}) : {got} contre {formula}"
        );
    }
    println!(
        "TOL-81 : écart formule {worst_formula:e} (<= {TOL_81_FORMULA:e}), tableau {worst_table:e} (<= {TOL_81_TABLE:e})"
    );
}

#[test]
fn planet_radius_is_continuous_at_17_and_20_and_at_zero_gas() {
    let mut worst = 0.0_f64;
    for (ice, gas) in [(0.0, 0.05), (0.3, 0.1), (0.2, 0.7), (0.0, 1.0)] {
        for m in [17.0, 20.0] {
            let c = comp(ice, gas);
            let below = planet_radius_earths(m * (1.0 - 1.0e-14), &c);
            let above = planet_radius_earths(m * (1.0 + 1.0e-14), &c);
            worst = worst.max(rel(above, below));
        }
    }
    // x_g -> 0 : continu jusqu'à 17 M⊕ (branche N) et aux masses des colonnes de la table. Entre deux colonnes, la loi
    // de CRA § 2.1 n'est PAS continue (voir `zero_gas_jump_between_the_columns`).
    for m in [0.5, 1.0, 5.0, 17.0, 28.0, 46.0, 318.0] {
        for ice in [0.0, 0.4] {
            let solid = planet_radius_earths(m, &comp(ice, 0.0));
            let trace = planet_radius_earths(m, &comp(ice, 1.0e-24));
            worst = worst.max(rel(trace, solid));
        }
    }
    println!("TOL-81 continuité : pire {worst:e} (<= {TOL_81_FORMULA:e})");
    assert!(worst <= TOL_81_FORMULA);
}

/// Constat consigné : entre les colonnes de la branche G, `x_g -> 0` interpole `r_c(m_j)` en `ln m` au lieu de `r_c(m)`.
#[test]
fn zero_gas_jump_between_the_columns() {
    let mut worst = 0.0_f64;
    for k in 0..2990 {
        let m = 17.0 + 0.1 * f64::from(k);
        let solid = planet_radius_earths(m, &comp(0.0, 0.0));
        let trace = planet_radius_earths(m, &comp(0.0, 1.0e-24));
        worst = worst.max(rel(trace, solid));
    }
    println!(
        "saut à x_g -> 0 entre les colonnes, 17 à 316 M⊕ : {worst:e} (erreur publiée du rayon : 1,5e-1)"
    );
    assert!(worst > 1.0e-4 && worst < 1.1e-3);
}

#[test]
fn planet_domain_marks_the_radius_extrapolated_ca_170() {
    let mark = |m: f64, ice: f64, gas: f64| {
        planet_defaults(m * EARTH_MASS_KG, &comp(ice, gas))
            .radius_m
            .mark
    };
    for (m, ice, gas) in [
        (0.0101, 0.0, 0.0),
        (100.0, 0.5, 0.0),
        (1.0, 0.0, 1.0e-4),
        (16.9, 0.0, 0.2),
        (3594.0, 0.0, 0.98),
        (17.0, 0.0, 0.5),
    ] {
        assert_eq!(mark(m, ice, gas), ValueMark::Law, "({m}, {ice}, {gas})");
    }
    for (m, ice, gas) in [
        (0.009, 0.0, 0.0),
        (101.0, 0.0, 0.0),
        (0.9, 0.0, 0.05),
        (5.0, 0.0, 0.21),
        (5.0, 0.0, 9.0e-5),
        (3600.0, 0.0, 0.99),
        (317.0, 0.0, 0.5),
    ] {
        assert_eq!(
            mark(m, ice, gas),
            ValueMark::Extrapolated,
            "({m}, {ice}, {gas})"
        );
    }
}

#[test]
fn planet_defaults_by_class_are_conventions() {
    let hour = 3600.0;
    for (ice, gas, class, albedo, period_h) in [
        (0.0, 0.0, CompositionClass::Rock, 0.250, 23.934_471),
        (0.5, 0.0, CompositionClass::Ice, 0.72, 23.934_471),
        (0.3, 0.1, CompositionClass::Gas, 0.503, 9.924_920),
    ] {
        let d = planet_defaults(EARTH_MASS_KG, &comp(ice, gas));
        assert_eq!(d.class, class);
        assert_eq!(
            (d.bond_albedo.value, d.bond_albedo.mark),
            (albedo, ValueMark::Convention)
        );
        assert_eq!(d.rotation_period_s.value, period_h * hour);
        assert_eq!(d.rotation_period_s.mark, ValueMark::Convention);
        assert_eq!(
            (d.obliquity_rad.value, d.obliquity_rad.mark),
            (0.0, ValueMark::Convention)
        );
    }
    let earth = planet_defaults(EARTH_MASS_KG, &comp(0.0, 0.0));
    assert_eq!(earth.radius_m.value, RE);
}

#[test]
fn star_defaults_match_etoiles_md_tol_28_ca_170() {
    // etoiles.md « Tests EF-18 » : M, L (W), R (m), T (K), étoile créée.
    let mut worst = 0.0_f64;
    for (m, l, r, t) in [
        (0.3, 3.520_253e24, 1.795_741e8, 3_518.163_1),
        (1.0, 3.766_795e26, 6.901_344e8, 5_771.922_4),
        (5.0, 2.810_515e29, 2.402_819e9, 16_167.032_9),
    ] {
        let d = star_defaults(m * MSUN);
        let lum = luminosity_w(d.radius_m.value, d.effective_temperature_k.value);
        for (got, want) in [
            (d.radius_m.value, r),
            (d.effective_temperature_k.value, t),
            (lum, l),
        ] {
            worst = worst.max(rel(got, want));
            assert!(
                rel(got, want) <= TOL_28_TABLE,
                "M = {m} : {got} contre {want}"
            );
        }
        assert_eq!(d.radius_m.mark, ValueMark::Law);
        assert_eq!(d.effective_temperature_k.mark, ValueMark::Law);
        // 25,379 995 j (CRA § 1), convention.
        assert_eq!(d.rotation_period_s.mark, ValueMark::Convention);
        assert!(rel(d.rotation_period_s.value / 86_400.0, 25.379_995) <= 2.0e-8);
    }
    println!("TOL-28 (étoiles créées) : pire {worst:e} (<= {TOL_28_TABLE:e})");
    for m in [0.1, 40.0] {
        let d = star_defaults(m * MSUN);
        assert_eq!(d.radius_m.mark, ValueMark::Extrapolated, "{m}");
        assert_eq!(
            d.effective_temperature_k.mark,
            ValueMark::Extrapolated,
            "{m}"
        );
        assert!(d.radius_m.value > 0.0 && d.effective_temperature_k.value > 0.0);
    }
}

fn star(luminosity: f64) -> Emission {
    Emission {
        radius_m: 6.957e8,
        effective_temperature_k: 5772.0,
        luminosity_w: luminosity,
    }
}

#[test]
fn equilibrium_temperature_tol_82_ca_176() {
    let sun = luminosity_w(6.957e8, 5772.0);
    let created = |m: f64| {
        let d = star_defaults(m * MSUN);
        Emission {
            radius_m: d.radius_m.value,
            effective_temperature_k: d.effective_temperature_k.value,
            luminosity_w: luminosity_w(d.radius_m.value, d.effective_temperature_k.value),
        }
    };
    let (one, small, big) = (created(1.0), created(0.3), created(5.0));
    // (A, étoiles (émission, distance en au), tableau à 7 chiffres, évaluation indépendante)
    type Case = (f64, Vec<(Emission, f64)>, f64, Option<f64>);
    let cases: [Case; 6] = [
        (
            0.306,
            vec![(star(sun), 1.0)],
            254.0386,
            Some(254.038_620_581_454_8),
        ),
        (
            0.294,
            vec![(star(sun), 1.0)],
            255.1297,
            Some(255.129_720_649_628_55),
        ),
        (0.25, vec![(one, 1.0)], 257.9736, None),
        (0.25, vec![(one, 1.0), (small, 0.5)], 260.3514, None),
        (0.25, vec![(one, 1.0), (big, 50.0)], 275.3795, None),
        (
            0.25,
            vec![(star(sun), 0.05)],
            1158.351,
            Some(1_158.351_037_372_239_7),
        ),
    ];
    let (mut worst_formula, mut worst_table) = (0.0_f64, 0.0_f64);
    for (albedo, stars, table, formula) in cases {
        let at: Vec<(Emission, f64)> = stars.iter().map(|(e, d)| (*e, d * AU)).collect();
        let got = equilibrium_temperature_k(albedo, &at).expect("température");
        worst_table = worst_table.max(rel(got, table));
        assert!(rel(got, table) <= TOL_82_TABLE, "{got} contre {table}");
        if let Some(formula) = formula {
            worst_formula = worst_formula.max(rel(got, formula));
            assert!(
                rel(got, formula) <= TOL_82_FORMULA,
                "{got} contre {formula}"
            );
        }
        let mut reversed = at.clone();
        reversed.reverse();
        assert_eq!(equilibrium_temperature_k(albedo, &reversed), Some(got));
    }
    println!(
        "TOL-82 : formule {worst_formula:e} (<= {TOL_82_FORMULA:e}), tableau {worst_table:e} (<= {TOL_82_TABLE:e})"
    );
    assert_eq!(equilibrium_temperature_k(0.3, &[]), None);
    assert_eq!(
        equilibrium_temperature_k(1.0, &[(star(sun), AU)]),
        Some(0.0)
    );
}

#[test]
fn cohesion_limit_tx_18() {
    // CRA § 5 : 1,41 h (Terre), 2,87 h (Jupiter), 2,78 h (1 M☉), à 2 décimales.
    for (name, radius, gm, hours) in [
        ("Terre", RE, MEARTH, 1.41),
        ("Jupiter", 6.9911e7, MJUPITER, 2.87),
        ("Soleil", 6.957e8, GM_SUN_M3_PER_S2, 2.78),
    ] {
        let p = breakup_period_s(radius, gm) / 3600.0;
        println!("cohésion {name} : {p:.4} h contre {hours} h (<= 0,005 h)");
        assert!((p - hours).abs() <= 0.005, "{name} : {p}");
    }
    let limit = breakup_period_s(RE, MEARTH);
    assert!(exceeds_cohesion_limit(limit * 0.999, RE, MEARTH));
    assert!(!exceeds_cohesion_limit(limit * 1.001, RE, MEARTH));
}
