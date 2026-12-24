//! Lot 1b-1 d'E2.1 : débit estimé (TX-09, CA-194). Les trois scènes mesurées par
//! `measurements/e21-entree/official-n2-32fc241` (monde sans rendu). La formule est CALÉE sur ces chiffres : ce test
//! vérifie le calage et les cas non mesurés restent à mesurer au lot 6.

mod e21_support;

use e21_support::*;
use pandora_content::creator::{
    Host, Stability, SystemBody, ThroughputInput, assess_stability, estimate_years_per_s,
    warns_slowdown,
};

const FACTOR: f64 = 2.0;

/// Scène de référence de la spec 005 § 5, posée autour d'une étoile A (le Soleil du test est à 1 000 au).
fn scene(tight: bool, moon: bool) -> Vec<SystemBody> {
    let mut system = vec![root_star()];
    place(
        &mut system,
        1,
        MSUN,
        6.9e8,
        Host::Body(id(0)),
        orbit(1000.0 * AU, 0.0, 0.0, 0.0),
    );
    place(
        &mut system,
        2,
        0.3 * MSUN,
        1.8e8,
        Host::Body(id(1)),
        orbit(40.0 * AU, 0.0, 0.0, 0.0),
    );
    let planets = [
        (1.0, 0.4),
        (1.0, 0.7),
        (1.0, 1.0),
        (1.0, 1.5),
        (1.0, 2.2),
        (17.0, 3.2),
        (17.0, 4.1),
        (17.0, 5.2),
    ];
    for (n, (m, a)) in planets.into_iter().enumerate() {
        place(
            &mut system,
            3 + n as u64,
            m * MEARTH,
            RE,
            Host::Body(id(1)),
            orbit(a * AU, 0.0, 0.0, 45.0 * n as f64),
        );
    }
    if tight {
        place(
            &mut system,
            11,
            MEARTH,
            RE,
            Host::Body(id(1)),
            orbit(0.05 * AU, 0.0, 0.0, 0.0),
        );
    }
    if moon {
        let r_h = AU * pandora_sim::det_math::cbrt(MEARTH / (3.0 * MSUN));
        place(
            &mut system,
            12,
            1.23e-4 * MEARTH,
            3.0e5,
            Host::Body(id(5)),
            orbit(0.257 * r_h, 0.0, 0.0, 0.0),
        );
    }
    system
}

fn estimate(system: &[SystemBody], added: usize, test_masses: usize) -> f64 {
    estimate_years_per_s(&ThroughputInput {
        system,
        primary: Some(system[0].id),
        added_bodies: added,
        test_masses,
    })
}

#[test]
fn the_three_measured_scenes_within_a_factor_of_two_ca_194() {
    let base = vec![root_star()];
    let (reference, tight) = (scene(false, false), scene(true, false));
    let mut worst = 1.0_f64;
    for (name, system, added, test_masses, measured) in [
        ("e12", &base, 0, 10_000, 2.0220),
        ("référence", &reference, 10, 10_000, 1.5004),
        ("serrée", &tight, 11, 10_000, 0.3980),
        ("e12 sans masses-tests", &base, 0, 0, 3.0209),
        ("référence sans masses-tests", &reference, 10, 0, 2.5282),
        ("serrée sans masses-tests", &tight, 11, 0, 0.9906),
    ] {
        let got = estimate(system, added, test_masses);
        let factor = (got / measured).max(measured / got);
        worst = worst.max(factor);
        println!(
            "débit {name} : estimé {got:.4} an/s, mesuré {measured} an/s, facteur {factor:.4} (<= {FACTOR})"
        );
        assert!(factor <= FACTOR, "{name}");
    }
    println!(
        "débit : pire facteur {worst:.4} (<= {FACTOR}) ; chiffres de calage, pas une validation"
    );
}

#[test]
fn the_reference_and_tight_scenes_raise_no_stability_warning() {
    for system in [scene(false, false), scene(true, false), scene(false, true)] {
        let got = assess_stability(&system);
        // L'étoile B (identifiant 2) forme avec A et le Soleil un système triple : non évaluée (CRA § 6).
        let expected = Stability {
            warnings: Vec::new(),
            not_evaluated: vec![id(2)],
        };
        assert_eq!(got, expected, "{got:?}");
    }
}

#[test]
fn building_the_reference_scene_never_warns_and_the_variants_do_ca_194() {
    let reference = scene(false, false);
    for n in 2..=reference.len() {
        let rate = estimate(&reference[..n], n - 1, 10_000);
        assert!(!warns_slowdown(rate, false), "{n} corps : {rate}");
    }
    let tight = estimate(&scene(true, false), 11, 10_000);
    assert!(warns_slowdown(tight, false), "{tight}");
    let moon = estimate(&scene(false, true), 11, 10_000);
    println!("débit variante lune (non mesurée) : {moon:.4} an/s");
    assert!(warns_slowdown(moon, true));
}

/// Étoile créée près du système solaire (spec 005 P4, règle D165) : débits de la première année de
/// evenements-corps-massifs.md § 6.4 (monde sans rendu, 12 fils, 10^4 masses-tests, 2026-12-24). La planète (a = 2,5 au,
/// e = 0,4) et l'étoile (1 M☉, circulaire) sont créées autour du Soleil, sans le système livré : seuls les cas dominés par
/// les impacts (2 et 5 au) et l'étoile lointaine sont comparés ici. À 10 et 30 au, l'estimation dépend des planètes
/// livrées : elle est contrôlée sur le monde du produit (`crates/app/tests/e21_close_star_cost.rs`).
#[test]
fn a_star_created_near_the_solar_system_within_a_factor_of_one_and_a_half_ca_194() {
    for (a_au, planet, measured) in [
        (2.0, false, 0.049),
        (2.0, true, 0.047),
        (5.0, false, 0.147),
        (5.0, true, 0.169),
        // Mesure du 2026-12-23 ; la règle D165 n'y change rien (`dt_max` = 32 j, pas d'impact).
        (1000.0, false, 1.87),
    ] {
        let mut system = vec![root_star()];
        place(
            &mut system,
            2,
            MSUN,
            6.957e8,
            Host::Body(id(0)),
            orbit(a_au * AU, 0.0, 0.0, 0.0),
        );
        if planet {
            place(
                &mut system,
                1,
                MEARTH,
                RE,
                Host::Body(id(0)),
                orbit(2.5 * AU, 0.4, 0.0, 0.0),
            );
        }
        let got = estimate(&system, 1 + usize::from(planet), 10_000);
        let factor = (got / measured).max(measured / got);
        println!(
            "débit étoile à {a_au} au, planète {planet} : estimé {got:.4} an/s, mesuré {measured} an/s, facteur {factor:.3}"
        );
        assert!(factor <= 1.5, "étoile à {a_au} au : facteur {factor}");
    }
}
