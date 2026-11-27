//! Lot P6a : rapport d'impact, tests a5, a7 et a9 du plan P6 (voir `p6a_impact_laws.rs`).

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
// a5 : cratère sans objet et mentions

#[test]
fn a5_crater_not_applicable_reasons() {
    // impacts.md § Cratère : cible sans surface solide, γ > 10⁻³, régime autre que fusion / accrétion, D_fr > R_t.
    let jupiter = small_body_rocky(6, "planet", Some("599"), MU_JUPITER, R_JUPITER);
    let r = hit(&jupiter, MU_JUPITER, R_JUPITER, 10.0, 20_000.0, PI / 4.0);
    assert!(has_warning(
        &r,
        "impact-crater-not-applicable-no-solid-surface"
    ));
    assert!(has_warning(&r, "impact-regime-gaseous-out-of-domain"));
    assert!(!keys(&r).iter().any(|k| k.starts_with("crater-")));

    let earth = small_body_rocky(3, "planet", Some("399"), MU_EARTH, R_EARTH);
    let mars = small_body_rocky(5, "planet", Some("499"), MU_MARS, R_MARS);
    let r = Scenario {
        survivor: &earth,
        absorbed: &mars,
        mu_survivor: Some(MU_EARTH),
        mu_absorbed: Some(MU_MARS),
        r_survivor: R_EARTH,
        r_absorbed: R_MARS,
        speed: 10_461.7,
        theta: PI / 4.0,
    }
    .report();
    assert!(has_warning(&r, "impact-crater-not-applicable-giant"));

    // Cérès contre un projectile de 5 × 10⁻⁴ m_t à 1000 km/s : γ <= 10⁻³ mais super-catastrophique.
    let ceres = small_body_rocky(11, "dwarf_planet", Some("1;"), MU_CERES, R_CERES);
    let gamma = 5.0e-4;
    let r_p = R_CERES * det_math::cbrt(gamma);
    let projectile = object(
        101,
        "asteroid",
        None,
        Some(gamma * MU_CERES),
        None,
        Some(r_p),
    );
    let r = Scenario {
        survivor: &ceres,
        absorbed: &projectile,
        mu_survivor: Some(MU_CERES),
        mu_absorbed: Some(gamma * MU_CERES),
        r_survivor: R_CERES,
        r_absorbed: r_p,
        speed: 1.0e6,
        theta: PI / 2.0,
    }
    .report();
    assert!(has_warning(&r, "impact-regime-super-catastrophic"));
    assert!(has_warning(&r, "impact-crater-not-applicable-regime"));
    assert!(has_warning(&r, "impact-icy-target-extrapolation"));

    // Corps de 1 km, projectile de 90 m à 10 m/s : cratère transitoire plus grand que la cible.
    let tiny_mass = sphere_mass_kg(3000.0, 1000.0);
    let tiny = object(12, "asteroid", None, None, Some(tiny_mass), Some(1000.0));
    let r = hit(&tiny, G * tiny_mass, 1000.0, 90.0, 10.0, PI / 2.0);
    assert!(
        has_warning(&r, "impact-regime-cratering"),
        "{:?}",
        warnings(&r)
    );
    assert!(has_warning(
        &r,
        "impact-crater-not-applicable-larger-than-target"
    ));
    assert!(!keys(&r).iter().any(|k| k.starts_with("crater-")));
}

#[test]
fn a5_mentions_grazing_atmosphere_ice_and_calibration() {
    let moon = moon();
    let steep = hit(
        &moon,
        MU_MOON,
        R_MOON,
        10.0,
        20_000.0,
        20.0_f64.to_radians(),
    );
    for key in [
        "impact-grazing-unreliable",
        "impact-atmosphere-not-modelled",
        "impact-icy-target-extrapolation",
    ] {
        assert!(!has_warning(&steep, key), "{key} à 20°");
    }
    let at_limit = hit(
        &moon,
        MU_MOON,
        R_MOON,
        10.0,
        20_000.0,
        15.5_f64.to_radians(),
    );
    assert!(
        !has_warning(&at_limit, "impact-grazing-unreliable"),
        "θ_C = 15,5° n'est pas rasant (seuil 15°)"
    );
    let grazing = hit(
        &moon,
        MU_MOON,
        R_MOON,
        10.0,
        20_000.0,
        14.5_f64.to_radians(),
    );
    assert!(has_warning(&grazing, "impact-grazing-unreliable"));
    assert!(has_warning(&grazing, "impact-out-of-ls-calibration"));

    for (id, horizons, mu, radius) in [
        (3, "399", MU_EARTH, R_EARTH),
        (2, "299", 324_858_592_000_000.1, 6_051_800.0),
        (5, "499", MU_MARS, R_MARS),
    ] {
        let body = small_body_rocky(id, "planet", Some(horizons), mu, radius);
        let r = hit(&body, mu, radius, 100.0, 20_000.0, PI / 4.0);
        assert!(
            has_warning(&r, "impact-atmosphere-not-modelled"),
            "{horizons}"
        );
    }
    let pluto = small_body_rocky(
        10,
        "dwarf_planet",
        Some("999"),
        975_500_000_000.000_2,
        1_188_300.0,
    );
    let r = hit(
        &pluto,
        975_500_000_000.000_2,
        1_188_300.0,
        100.0,
        5_000.0,
        PI / 4.0,
    );
    assert!(has_warning(&r, "impact-icy-target-extrapolation"));
    assert!(!has_warning(&r, "impact-atmosphere-not-modelled"));
    // Cas A : hors calibration L&S (γ ~ 10⁻¹⁶) mais ni rasant, ni atmosphère, ni glace.
    let a = case_a_report();
    assert!(has_warning(&a, "impact-out-of-ls-calibration"));
    assert!(!has_warning(&a, "impact-grazing-unreliable"));
    assert!(!has_warning(&a, "impact-atmosphere-not-modelled"));
}

// ---------------------------------------------------------------------------------------------------------------
// a7 : rapport (EF-29, EF-44)

#[test]
fn a7_report_keys_units_and_provenance() {
    use pandora_model::BadgeKind::{Derived, Estimated};
    let report = case_a_report();
    assert_eq!(report.title.0, "event-report-impact");
    let expected = [
        ("impact-speed", Unit::MPerS, Derived),
        ("impact-angle", Unit::Rad, Derived),
        ("impact-energy", Unit::J, Derived),
        ("impact-energy-tnt", Unit::Kg, Derived),
        ("impact-mutual-potential", Unit::J, Derived),
        ("impact-third-body-energy", Unit::J, Derived),
        ("impact-angular-momentum", Unit::KgM2PerS, Derived),
        ("crater-transient-diameter", Unit::M, Estimated),
        ("crater-transient-depth", Unit::M, Estimated),
        ("crater-transient-volume", Unit::M3, Estimated),
        ("crater-final-diameter", Unit::M, Estimated),
        ("crater-excavated-mass", Unit::Kg, Estimated),
        ("regime-specific-energy", Unit::JPerKg, Estimated),
        ("regime-disruption-energy", Unit::JPerKg, Estimated),
        ("regime-merge-speed", Unit::MPerS, Estimated),
        ("debris-unbound-mass", Unit::Kg, Estimated),
    ];
    for (key, unit, badge) in expected {
        let q = item(&report, key);
        assert_eq!(q.unit, unit, "{key}");
        assert_eq!(q.provenance.badge(), badge, "{key}");
        assert!(q.value_si.is_finite(), "{key}");
        assert!(
            q.provenance
                .is_complete(&pandora_model::SourceTable::default()),
            "{key}"
        );
    }
    assert!(has_warning(&report, "impact-regime-cratering"));
    assert!(has_warning(
        &report,
        "impact-regime-estimated-not-simulated"
    ));
    assert!(
        has_warning(&report, "impact-estimate"),
        "débris : mention d'estimation"
    );
    // Valeurs du cas A (impacts.md) à la précision affichée.
    assert_displayed(item(&report, "impact-speed").value_si, "20000", "V_i");
    assert_displayed(
        item(&report, "impact-energy").value_si,
        "2.5133e15",
        "Q_diss",
    );
    assert_displayed(
        item(&report, "crater-final-diameter").value_si,
        "905.3",
        "D_fr",
    );
    assert_displayed(
        item(&report, "regime-merge-speed").value_si,
        "2375.7",
        "V'_esc",
    );
    assert!(item(&report, "debris-unbound-mass").value_si.abs() < 1e-12 * (MU_MOON / G));
    assert!(
        (item(&report, "impact-angle").value_si - PI / 4.0).abs() < 1e-14,
        "θ_C = 45°"
    );
}

#[test]
fn a7_report_of_a_massive_collision_carries_the_debris_estimates() {
    let ceres = small_body_rocky(11, "dwarf_planet", Some("1;"), MU_CERES, R_CERES);
    let vesta = small_body_rocky(13, "asteroid", Some("4;"), MU_VESTA, R_VESTA);
    let report = Scenario {
        survivor: &ceres,
        absorbed: &vesta,
        mu_survivor: Some(MU_CERES),
        mu_absorbed: Some(MU_VESTA),
        r_survivor: R_CERES,
        r_absorbed: R_VESTA,
        speed: 5000.0,
        theta: PI / 2.0,
    }
    .report();
    assert!(has_warning(&report, "impact-regime-super-catastrophic"));
    assert!(has_warning(&report, "impact-estimate"));
    let deb = item(&report, "debris-unbound-mass");
    let total = (MU_CERES + MU_VESTA) / G;
    assert_displayed(
        deb.value_si / total,
        "0.9726",
        "M_deb / M_tot = 1 - M_lr/M_tot",
    );
    assert!(item(&report, "debris-second-remnant-mass").value_si > 0.0);
    assert_eq!(
        item(&report, "debris-second-remnant-mass")
            .provenance
            .badge(),
        pandora_model::BadgeKind::Estimated
    );
    // Roche : a_fluide(Vesta autour de Cérès) > R_t + R_p -> mention ; μ_S/μ_P = 0,276 > 0,1 : pas de limite.
    assert!(!has_warning(
        &report,
        "impact-tidal-disruption-not-simulated"
    ));
}

#[test]
fn a7_report_mentions_tidal_disruption_when_the_limit_exceeds_the_contact_distance() {
    let report = case_a_report();
    // Lune : a_fluide(météore, Lune) = 2,456 R_p (μ_Lune/μ_p)^{1/3} >> R_t + R_p, μ_S/μ_P = 1,7e-16 <= 0,1.
    assert!(has_warning(
        &report,
        "impact-tidal-disruption-not-simulated"
    ));
    assert!(item(&report, "roche-fluid-limit").value_si > R_MOON + 10.0);
}

#[test]
fn a7_unknown_mass_reports_only_speed_angle_and_the_mention() {
    // D62 : masse-test sans masse connue absorbée sans transfert ; plan P6a règles du rapport.
    let moon = moon();
    let unknown = object(102, "test_mass", None, None, None, Some(10.0));
    let report = Scenario {
        survivor: &moon,
        absorbed: &unknown,
        mu_survivor: Some(MU_MOON),
        mu_absorbed: impact_mass_m3_per_s2(&unknown),
        r_survivor: R_MOON,
        r_absorbed: 10.0,
        speed: 20_000.0,
        theta: PI / 4.0,
    }
    .report();
    assert_eq!(keys(&report), ["impact-speed", "impact-angle"]);
    assert_eq!(warnings(&report), ["impact-mass-unknown"]);
    assert_displayed(item(&report, "impact-speed").value_si, "20000", "V_i");
}

// ---------------------------------------------------------------------------------------------------------------
// a9 : rôles (A3)

#[test]
fn a9_heavier_test_mass_is_the_target_of_the_laws_and_the_survivor_is_lighter() {
    // validation.md A3 cas 1 : masse-test de 10²⁴ kg, R = 500 km, sur la Lune.
    let moon = moon();
    let heavy_mass = 1.0e24;
    let heavy = object(
        103,
        "test_mass",
        None,
        None,
        Some(heavy_mass),
        Some(500_000.0),
    );
    let mu_heavy = G * heavy_mass;
    let report = Scenario {
        survivor: &moon,
        absorbed: &heavy,
        mu_survivor: Some(MU_MOON),
        mu_absorbed: Some(mu_heavy),
        r_survivor: R_MOON,
        r_absorbed: 500_000.0,
        speed: 5_000.0,
        theta: PI / 4.0,
    }
    .report();
    assert!(has_warning(&report, "impact-survivor-lighter"));
    // `t` = masse-test : V'_esc calculé avec sa densité moyenne (m / (4/3 π R³)) et γ = μ_Lune / μ_masse-test.
    let expected = regime(&RegimeInput {
        m_t_kg: heavy_mass,
        m_p_kg: MU_MOON / G,
        r_t_m: 500_000.0,
        r_p_m: R_MOON,
        target_mean_density_kg_m3: sphere_density(heavy_mass, 500_000.0),
        speed_m_per_s: 5_000.0,
        impact_parameter: det_math::cos(PI / 4.0),
        material: material_for_target_radius(500_000.0),
        gaseous_target: false,
    });
    assert_eq!(
        item(&report, "regime-merge-speed").value_si,
        expected.merge_speed_m_per_s
    );
    let moon_as_target = regime(&RegimeInput {
        m_t_kg: MU_MOON / G,
        m_p_kg: heavy_mass,
        r_t_m: R_MOON,
        r_p_m: 500_000.0,
        target_mean_density_kg_m3: mean_density(MU_MOON, R_MOON),
        speed_m_per_s: 5_000.0,
        impact_parameter: det_math::cos(PI / 4.0),
        material: material_for_target_radius(R_MOON),
        gaseous_target: false,
    });
    assert_ne!(
        expected.merge_speed_m_per_s,
        moon_as_target.merge_speed_m_per_s
    );
    // Cas inverse : survivant le plus lourd, pas de mention.
    assert!(!has_warning(&case_a_report(), "impact-survivor-lighter"));
    // Les mentions de surface se lisent sur `t` : une masse-test plus lourde que Mars, sans atmosphère, sur Mars.
    let mars = small_body_rocky(5, "planet", Some("499"), MU_MARS, R_MARS);
    let heavier = 1.0e25;
    let projectile = object(
        104,
        "test_mass",
        None,
        None,
        Some(heavier),
        Some(1_000_000.0),
    );
    let r = Scenario {
        survivor: &mars,
        absorbed: &projectile,
        mu_survivor: Some(MU_MARS),
        mu_absorbed: Some(G * heavier),
        r_survivor: R_MARS,
        r_absorbed: 1_000_000.0,
        speed: 8_000.0,
        theta: PI / 4.0,
    }
    .report();
    assert!(has_warning(&r, "impact-survivor-lighter"));
    assert!(!has_warning(&r, "impact-atmosphere-not-modelled"));
}

#[test]
fn a9_created_star_on_the_sun_is_the_law_target_and_the_regime_is_out_of_domain() {
    // validation.md A3 cas 2 : étoile créée de 2 M☉ qui percute le Soleil (primaire).
    let sun = object(0, "star", Some("10"), Some(MU_SUN), None, Some(R_SUN));
    let created = object(105, "star", None, Some(2.0 * MU_SUN), None, Some(1.6e9));
    let report = Scenario {
        survivor: &sun,
        absorbed: &created,
        mu_survivor: Some(MU_SUN),
        mu_absorbed: Some(2.0 * MU_SUN),
        r_survivor: R_SUN,
        r_absorbed: 1.6e9,
        speed: 1.0e6,
        theta: PI / 3.0,
    }
    .report();
    assert!(has_warning(&report, "impact-regime-gaseous-out-of-domain"));
    assert!(has_warning(&report, "impact-survivor-lighter"));
    assert!(has_warning(
        &report,
        "impact-crater-not-applicable-no-solid-surface"
    ));
    assert!(has_warning(
        &report,
        "impact-regime-estimated-not-simulated"
    ));
    assert!(
        !keys(&report)
            .iter()
            .any(|k| k.starts_with("crater-") || k.starts_with("debris-"))
    );
}

#[test]
fn a9_swapping_survivor_and_absorbed_gives_bit_identical_energy_potential_and_angular_momentum() {
    // validation.md A3 cas 4 : produits et sommes commutatifs, négations exactes.
    let (m_t, m_p) = (7.345_789e22, 1.2566e7);
    let r_rel = [1_737_410.0, 12.5, -3.25];
    let v_rel = [-14_142.1, 3.5, 14_142.2];
    let neg = |v: [f64; 3]| [-v[0], -v[1], -v[2]];
    assert_eq!(
        dissipated_energy_j(m_t, m_p, 2.0e4).to_bits(),
        dissipated_energy_j(m_p, m_t, 2.0e4).to_bits()
    );
    assert_eq!(
        mutual_potential_energy_j(MU_MOON, 838.7, R_MOON, 10.0).to_bits(),
        mutual_potential_energy_j(838.7, MU_MOON, 10.0, R_MOON).to_bits()
    );
    let a = transferred_angular_momentum(m_t, m_p, r_rel, v_rel);
    let b = transferred_angular_momentum(m_p, m_t, neg(r_rel), neg(v_rel));
    for k in 0..3 {
        assert_eq!(a[k].to_bits(), b[k].to_bits(), "ΔL[{k}]");
    }
    // Idem à travers le rapport : on échange les rôles des entrées.
    let moon = moon();
    let meteor = meteor();
    let direct = case_a_report();
    let (survivor_state, absorbed_state) = states(R_MOON + 10.0, 20_000.0, PI / 4.0);
    let swapped = impact_report(&ImpactInputs {
        survivor: &meteor,
        absorbed: &moon,
        survivor_state: absorbed_state,
        absorbed_state: survivor_state,
        mu_survivor_m3_per_s2: impact_mass_m3_per_s2(&meteor),
        mu_absorbed_m3_per_s2: Some(MU_MOON),
        r_survivor_m: 10.0,
        r_absorbed_m: R_MOON,
        third_body_energy_j: 0.0,
        event: EventId(7),
    });
    for key in [
        "impact-energy",
        "impact-mutual-potential",
        "impact-angular-momentum",
    ] {
        assert_eq!(
            item(&direct, key).value_si.to_bits(),
            item(&swapped, key).value_si.to_bits(),
            "{key}"
        );
    }
    assert!(has_warning(&swapped, "impact-survivor-lighter"));
}

#[test]
fn geometry_of_a_contact() {
    let (t, p) = states(R_MOON + 10.0, 20_000.0, PI / 4.0);
    let g = impact_geometry(&t, &p).expect("positions distinctes");
    assert_rel(g.speed_m_per_s, 20_000.0, 1e-15, "V_i");
    assert!((g.angle_from_horizontal_rad - PI / 4.0).abs() < 1e-14);
    assert_rel(
        g.impact_parameter,
        det_math::cos(PI / 4.0),
        1e-14,
        "b = cos θ_C",
    );
    assert_eq!(g.normal, [1.0, 0.0, 0.0]);
    assert_eq!(impact_geometry(&t, &t), None, "positions confondues");
}

fn all_items_finite(report: &Report) {
    for (k, q) in &report.items {
        assert!(q.value_si.is_finite(), "{} = {}", k.0, q.value_si);
    }
}

#[test]
fn p1_tangent_contact_gives_only_finite_items() {
    // Revue P6a point 1 : b = 1 (θ = 0) -> α = 0 ; aucun élément de régime infini.
    let (moon, meteor) = (moon(), meteor());
    for theta in [0.0, 1e-9] {
        let r = Scenario {
            survivor: &moon,
            absorbed: &meteor,
            mu_survivor: Some(MU_MOON),
            mu_absorbed: impact_mass_m3_per_s2(&meteor),
            r_survivor: R_MOON,
            r_absorbed: 10.0,
            speed: 20_000.0,
            theta,
        }
        .report();
        all_items_finite(&r);
        assert!(
            has_warning(&r, "impact-regime-estimated-not-simulated")
                || has_warning(&r, "impact-regime-cratering")
        );
    }
}

#[test]
fn p2_unknown_radius_emits_no_potential_and_a_dedicated_mention() {
    // Revue P6a point 2 : rayon 0 ou NaN.
    let moon = moon();
    for bad in [0.0, f64::NAN] {
        let meteor = object(100, "test_mass", None, None, Some(1.0e7), None);
        let (survivor_state, absorbed_state) = states(R_MOON + 10.0, 20_000.0, PI / 4.0);
        let r = impact_report(&ImpactInputs {
            survivor: &moon,
            absorbed: &meteor,
            survivor_state,
            absorbed_state,
            mu_survivor_m3_per_s2: Some(MU_MOON),
            mu_absorbed_m3_per_s2: Some(G * 1.0e7),
            r_survivor_m: R_MOON,
            r_absorbed_m: bad,
            third_body_energy_j: 0.0,
            event: EventId(7),
        });
        all_items_finite(&r);
        assert!(!keys(&r).contains(&"impact-mutual-potential".to_owned()));
        assert!(
            has_warning(&r, "impact-regime-not-applicable-unknown-radius"),
            "{:?}",
            warnings(&r)
        );
        assert!(has_warning(
            &r,
            "impact-crater-not-applicable-unknown-radius"
        ));
        assert!(!keys(&r).iter().any(|k| k.starts_with("crater-")));
    }
}

#[test]
fn p4_non_finite_or_non_positive_mu_is_an_unknown_mass() {
    let (moon, meteor) = (moon(), meteor());
    for bad in [0.0, f64::NAN, -1.0, f64::INFINITY] {
        for (s, a) in [(Some(bad), Some(1.0e3)), (Some(MU_MOON), Some(bad))] {
            let r = Scenario {
                survivor: &moon,
                absorbed: &meteor,
                mu_survivor: s,
                mu_absorbed: a,
                r_survivor: R_MOON,
                r_absorbed: 10.0,
                speed: 20_000.0,
                theta: PI / 4.0,
            }
            .report();
            assert_eq!(keys(&r), ["impact-speed", "impact-angle"]);
            assert_eq!(warnings(&r), ["impact-mass-unknown"]);
        }
    }
}
