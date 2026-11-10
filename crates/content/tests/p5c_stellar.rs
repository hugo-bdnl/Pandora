//! Lot P5c : relations stellaires d'Eker et al. 2018 (`docs/physics/etoiles.md`), fonctions pures de `stellar`.
//!
//! | Test | Exigence |
//! |---|---|
//! | `values_equal_the_published_formulas_at_tol_28` | EF-18, `TOL-28` (1e-12 relatif contre la formule) |
//! | `values_match_the_rounded_table_of_etoiles_md_at_one_millionth` | EF-18, `TOL-28` (1e-6 contre la table arrondie) |
//! | `the_sun_anchor_returns_the_iau_nominal_values_at_its_reference_mass` | EF-18 : Soleil ancré, L, R, T nominaux IAU |
//! | `the_anchored_sun_does_not_depend_on_the_path` | EF-18 : aller-retour de masse, valeurs d'origine exactes |
//! | `the_domain_is_0_179_to_31_solar_masses_bounds_included` | EF-19 : bornes exactes et voisines |
//! | `outside_the_domain_the_nearest_piece_is_extrapolated` | EF-19 : morceau le plus proche, valeurs produites |
//! | `every_admissible_mass_gives_finite_positive_values` | EF-19 : jamais bloquant, 1 kg à 10^33 kg |
//!
//! Références du `TOL-28` : valeurs calculées HORS du dépôt par Python 3 (`math.log10`, `**`, `math.sqrt`, f64) le
//! 2026-11-10 avec les coefficients des Tables 4 et 5 d'etoiles.md, jamais par le code testé.

use pandora_content::stellar::{Anchor, Domain, SUN_ANCHOR, star_values, to_solar_masses};
use pandora_sim::constants::{
    GM_SUN_M3_PER_S2, GM_SUN_NOMINAL_M3_PER_S2, GRAVITATIONAL_CONSTANT_M3_PER_KG_S2,
};

/// `TOL-28`, contre la formule.
const TOL_28_FORMULA: f64 = 1.0e-12;
/// `TOL-28`, contre la table arrondie d'etoiles.md (7 chiffres significatifs).
const TOL_28_TABLE: f64 = 1.0e-6;

fn gm_of(solar_masses: f64) -> f64 {
    solar_masses * GM_SUN_NOMINAL_M3_PER_S2
}

fn rel(measured: f64, reference: f64) -> f64 {
    (measured / reference - 1.0).abs()
}

/// (M en M☉, R en m, L en W, T en K) : relations brutes, étoile créée.
#[rustfmt::skip]
const RAW: [(f64, f64, f64, f64); 15] = [
    (0.3,   179574084.0,            3.5202526466246663e+24, 3518.16310906033),
    (1.0,   690134400.0,            3.76679451285362e+26,   5771.9224360151275),
    (5.0,   2402818720.307469,      2.8105151863616548e+29, 16167.032913353245),
    (0.1,   88548696.0,             3.7929046850495144e+23, 2870.425232841633),
    (0.179, 121590938.28059998,     1.2352585708639444e+24, 3290.661468371789),
    (0.45,  263840746.5,            8.011003233672766e+24,  3564.88180349468),
    (0.72,  450075601.4399999,      6.7405619236013254e+25, 4648.636975256222),
    (1.05,  738029866.5,            4.9849645435708105e+26, 5986.498688048396),
    (1.5,   1237650300.0,           2.266057833411064e+27,  6750.145178319428),
    (2.4,   1678561723.6129088,     1.7334303431196652e+28, 9639.45061351079),
    (7.0,   3074378459.2333536,     1.0677654246420794e+30, 19954.214711323824),
    (31.0,  6599426631.428088,      9.135307739572152e+31,  41421.13879450786),
    (40.0,  7905143437.78994,       1.8961548632398886e+32, 45426.35762383652),
    (100.0, 17724526749.14962,      2.6180137857933165e+33, 58479.008414448),
    (0.05,  69601306.5,             9.30000319806593e+22,   2278.276446630711),
];

/// (M en M☉, R en m, L en W, T en K) : Soleil ancré.
#[rustfmt::skip]
const ANCHORED: [(f64, f64, f64, f64); 5] = [
    (0.5,  297355645.0349546,  1.2931913415050907e+25, 3785.0528256298867),
    (2.0,  1511205790.4615097, 8.000751462134445e+27,  8373.658248963118),
    (10.0, 3763249181.645085,  3.630545871030488e+30,  24490.96152161262),
    (0.1,  89262798.34917222,  3.854534421479241e+23,  2870.463805386982),
    (40.0, 7968894591.160613,  1.926964897805757e+32,  45426.96805960731),
];

#[test]
fn values_equal_the_published_formulas_at_tol_28() {
    for (m, r, l, t) in RAW {
        let v = star_values(gm_of(m), None);
        for (name, got, want) in [
            ("R", v.radius_m, r),
            ("L", v.luminosity_w, l),
            ("T", v.effective_temperature_k, t),
        ] {
            assert!(
                rel(got, want) <= TOL_28_FORMULA,
                "M = {m} M☉, {name} : {got} contre {want}, écart {:e}",
                rel(got, want)
            );
        }
    }
    for (m, r, l, t) in ANCHORED {
        let v = star_values(gm_of(m), Some(&SUN_ANCHOR));
        for (name, got, want) in [
            ("R", v.radius_m, r),
            ("L", v.luminosity_w, l),
            ("T", v.effective_temperature_k, t),
        ] {
            assert!(
                rel(got, want) <= TOL_28_FORMULA,
                "Soleil ancré, M = {m} M☉, {name} : {got} contre {want}, écart {:e}",
                rel(got, want)
            );
        }
    }
}

/// Table d'etoiles.md « Tests EF-18 » : M, L (W), R (m), T (K), recopiée telle qu'imprimée.
#[test]
fn values_match_the_rounded_table_of_etoiles_md_at_one_millionth() {
    let created = [
        (0.3, 3.520_253e24, 1.795_741e8, 3_518.163_1),
        (1.0, 3.766_795e26, 6.901_344e8, 5_771.922_4),
        (5.0, 2.810_515e29, 2.402_819e9, 16_167.032_9),
    ];
    let sun = [
        (0.5, 1.293_191e25, 2.973_556e8, 3_785.052_8),
        (2.0, 8.000_751e27, 1.511_206e9, 8_373.658_2),
        (10.0, 3.630_546e30, 3.763_249e9, 24_490.961_5),
    ];
    for (m, l, r, t) in created {
        let v = star_values(gm_of(m), None);
        assert!(rel(v.luminosity_w, l) <= TOL_28_TABLE, "créée {m} L");
        assert!(rel(v.radius_m, r) <= TOL_28_TABLE, "créée {m} R");
        assert!(
            rel(v.effective_temperature_k, t) <= TOL_28_TABLE,
            "créée {m} T"
        );
    }
    for (m, l, r, t) in sun {
        let v = star_values(gm_of(m), Some(&SUN_ANCHOR));
        assert!(rel(v.luminosity_w, l) <= TOL_28_TABLE, "Soleil {m} L");
        assert!(rel(v.radius_m, r) <= TOL_28_TABLE, "Soleil {m} R");
        assert!(
            rel(v.effective_temperature_k, t) <= TOL_28_TABLE,
            "Soleil {m} T"
        );
    }
}

#[test]
fn the_sun_anchor_returns_the_iau_nominal_values_at_its_reference_mass() {
    // Référence : GM du Soleil de DE440, rapporté au GM nominal IAU (etoiles.md : 1,000 000 000 311).
    assert!((to_solar_masses(GM_SUN_M3_PER_S2) - 1.000_000_000_311).abs() < 1.0e-12);
    assert_eq!(
        SUN_ANCHOR.mass_solar,
        GM_SUN_M3_PER_S2 / GM_SUN_NOMINAL_M3_PER_S2
    );
    let v = star_values(GM_SUN_M3_PER_S2, Some(&SUN_ANCHOR));
    assert!(rel(v.radius_m, 6.957e8) <= TOL_28_FORMULA, "R☉ nominal");
    assert!(
        rel(v.luminosity_w, 3.828e26) <= TOL_28_FORMULA,
        "L☉ nominal"
    );
    assert!(
        rel(v.effective_temperature_k, 5772.0) <= TOL_28_FORMULA,
        "T☉ nominal"
    );
    assert_eq!(v.domain, Domain::Inside);
    // Une masse saisie en kg puis reconvertie en GM (`mu = G m`) retombe à l'ulp près : même tolérance.
    let kg = GM_SUN_M3_PER_S2 / GRAVITATIONAL_CONSTANT_M3_PER_KG_S2;
    let back = star_values(GRAVITATIONAL_CONSTANT_M3_PER_KG_S2 * kg, Some(&SUN_ANCHOR));
    assert!(rel(back.luminosity_w, 3.828e26) <= TOL_28_FORMULA);
}

#[test]
fn the_anchored_sun_does_not_depend_on_the_path() {
    let at_rest = star_values(GM_SUN_M3_PER_S2, Some(&SUN_ANCHOR));
    for m in [0.1, 0.5, 2.0, 40.0, 1.0e-3] {
        let _ = star_values(gm_of(m), Some(&SUN_ANCHOR));
    }
    let again = star_values(GM_SUN_M3_PER_S2, Some(&SUN_ANCHOR));
    assert_eq!(at_rest, again);
    // Contrôle négatif : l'étoile créée de même masse n'a PAS les valeurs nominales (L = 0,984 L☉ à 1 M☉).
    let raw = star_values(GM_SUN_M3_PER_S2, None);
    assert!(rel(raw.luminosity_w, 3.828e26) > 1.0e-2);
    // Une ancre propre à une autre étoile se règle de la même façon.
    let other = Anchor {
        mass_solar: 2.0,
        radius_m: 1.0e9,
        luminosity_w: 1.0e28,
        effective_temperature_k: 8000.0,
    };
    let v = star_values(gm_of(2.0), Some(&other));
    assert!(rel(v.radius_m, 1.0e9) <= TOL_28_FORMULA);
    assert!(rel(v.luminosity_w, 1.0e28) <= TOL_28_FORMULA);
    assert!(rel(v.effective_temperature_k, 8000.0) <= TOL_28_FORMULA);
}

#[test]
fn the_domain_is_0_179_to_31_solar_masses_bounds_included() {
    let m_lo = 0.179_f64;
    let m_hi = 31.0_f64;
    let cases = [
        (m_lo.next_down(), Domain::BelowRange),
        (m_lo, Domain::Inside),
        (m_lo.next_up(), Domain::Inside),
        (1.0, Domain::Inside),
        (m_hi.next_down(), Domain::Inside),
        (m_hi, Domain::Inside),
        (m_hi.next_up(), Domain::AboveRange),
        (0.1, Domain::BelowRange),
        (40.0, Domain::AboveRange),
    ];
    for (m, want) in cases {
        let v = star_values(m * GM_SUN_NOMINAL_M3_PER_S2, None);
        // Le rapport reconverti peut différer d'un ulp de `m` : la borne se juge sur ce rapport, comme le monde.
        let seen = to_solar_masses(m * GM_SUN_NOMINAL_M3_PER_S2);
        let expected = if seen < m_lo {
            Domain::BelowRange
        } else if seen > m_hi {
            Domain::AboveRange
        } else {
            Domain::Inside
        };
        assert_eq!(v.domain, expected, "M = {m:e}");
        if seen == m {
            assert_eq!(v.domain, want, "M = {m:e}");
        }
        assert_eq!(v.is_extrapolated(), v.domain != Domain::Inside);
    }
}

#[test]
fn outside_the_domain_the_nearest_piece_is_extrapolated() {
    // Sous 0,179 : MLR ultra-faible masse et MRR de 0,179 à 1,5 ; au-dessus de 31 : MLR très forte masse, MTR de 1,5 à 31.
    // Les lignes `RAW` de 0,1, 0,05, 40 et 100 M☉ sont des références indépendantes du même choix de morceau.
    for (m, r, l, t) in RAW.into_iter().filter(|r| r.0 < 0.179 || r.0 > 31.0) {
        let v = star_values(gm_of(m), None);
        assert_ne!(v.domain, Domain::Inside, "M = {m}");
        assert!(v.is_extrapolated());
        assert!(rel(v.radius_m, r) <= TOL_28_FORMULA, "R à {m}");
        assert!(rel(v.luminosity_w, l) <= TOL_28_FORMULA, "L à {m}");
        assert!(
            rel(v.effective_temperature_k, t) <= TOL_28_FORMULA,
            "T à {m}"
        );
    }
}

#[test]
fn every_admissible_mass_gives_finite_positive_values() {
    // De 1 kg (plancher d'un corps massif) à 10^33 kg (borne des saisies), par pas géométriques.
    let mut kg = 1.0_f64;
    while kg <= 1.0e33 {
        let gm = GRAVITATIONAL_CONSTANT_M3_PER_KG_S2 * kg;
        for anchor in [None, Some(&SUN_ANCHOR)] {
            let v = star_values(gm, anchor);
            for (name, x) in [
                ("R", v.radius_m),
                ("L", v.luminosity_w),
                ("T", v.effective_temperature_k),
            ] {
                assert!(x.is_finite() && x > 0.0, "{name} = {x} à {kg:e} kg");
            }
        }
        kg *= 3.0;
    }
}
