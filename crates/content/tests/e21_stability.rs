//! Lot 1b-1 d'E2.1 : avertissements de stabilité S-1 à S-7 (CA-177, TOL-87), creation-astres.md § 6.

mod e21_support;

use e21_support::*;
use pandora_content::creator::{
    Criterion, Host, OrbitElements, Stability, SystemBody, assess_stability, is_moon, s3_hill_pair,
    s4_prograde_fraction, s5_retrograde_fraction, s6_limit_m, s7_limit_m,
};
use pandora_model::StateVector;
use pandora_sim::tidal::fluid_roche_limit_m;

const TOL_87_RELATIVE: f64 = 5.0e-4;
const TOL_87_S3: f64 = 1.0e-6;
const R_STAR: f64 = 6.901_344e8;
const P3: f64 = 3.0 * MEARTH;
const MOON: f64 = 1.23e-4 * MEARTH;
const R_MOON: f64 = 3.0e5;

#[test]
fn thresholds_match_the_table_tol_87_a() {
    let mut worst_s3 = 0.0_f64;
    // (M centre, m1, a1, e1, m2, a2, e2, p/a, crit) : cas A1 à A6 de CRA § 6.
    for (m1, a1, e1, m2, a2, e2, p_a, crit) in [
        (
            0.815 * MEARTH,
            0.7233,
            0.0,
            MEARTH,
            1.0,
            0.0,
            1.019_706,
            1.000_332,
        ),
        (MEARTH, 1.0, 0.0, MEARTH, 1.1, 0.0, 1.001_704, 1.000_357),
        (
            MJUPITER, 5.2, 0.05, MJUPITER, 9.6, 0.05, 1.069_475, 1.016_626,
        ),
        (MJUPITER, 5.2, 0.0, MJUPITER, 5.8, 0.0, 1.002_238, 1.016_626),
        (
            10.0 * MEARTH,
            1.0,
            0.0,
            10.0 * MEARTH,
            1.05,
            0.0,
            1.000_446,
            1.001_659,
        ),
        (MJUPITER, 1.0, 0.0, MJUPITER, 1.3, 0.4, 0.924_860, 1.016_626),
    ] {
        let (got_p, got_c) = s3_hill_pair(MSUN, (m1, a1 * AU, e1), (m2, a2 * AU, e2));
        worst_s3 = worst_s3.max((got_p - p_a).abs()).max((got_c - crit).abs());
        assert!(
            (got_p - p_a).abs() <= TOL_87_S3 && (got_c - crit).abs() <= TOL_87_S3,
            "{got_p} {got_c} / {p_a} {crit}"
        );
    }
    let mut worst = 0.0_f64;
    for (got, want) in [
        (s4_prograde_fraction(0.0, 0.0), 0.4031),
        (s4_prograde_fraction(0.5, 0.0), 0.1768),
        (s5_retrograde_fraction(0.0, 0.0), 0.9309),
        (s6_limit_m(20.0, 0.5, 0.5), 2.355),
        (s6_limit_m(10.0, 0.5, 0.0), 2.740),
        (s6_limit_m(40.0, 0.3 / 1.3, 0.2), 11.253),
        (s7_limit_m(0.2, 0.5, 0.0), 0.4775),
        (s7_limit_m(1.0, 0.5, 0.5), 3.603),
    ] {
        worst = worst.max(rel(got, want));
        assert!(rel(got, want) <= TOL_87_RELATIVE, "{got} contre {want}");
    }
    println!(
        "TOL-87 (a) : S-3 {worst_s3:e} (<= {TOL_87_S3:e}), S-4 à S-7 {worst:e} (<= {TOL_87_RELATIVE:e})"
    );
}

fn criteria(s: &Stability) -> Vec<Criterion> {
    s.warnings.iter().map(|w| w.criterion).collect()
}

fn planets(list: &[(f64, f64, f64)]) -> Vec<SystemBody> {
    let mut system = vec![root_star()];
    for (n, (gm, a, e)) in list.iter().enumerate() {
        place(
            &mut system,
            1 + n as u64,
            *gm,
            RE,
            Host::Body(id(0)),
            orbit(a * AU, *e, 0.0, 45.0 * n as f64),
        );
    }
    system
}

/// Planète (1 M⊕ autour de 1 M☉ à 1 au, excentricité `e_p`) et une lune à `fraction` de `R_H`.
fn moon(fraction: f64, e_planet: f64, inclination_deg: f64) -> Vec<SystemBody> {
    let mut system = planets(&[(MEARTH, 1.0, e_planet)]);
    let r_h = AU * pandora_sim::det_math::cbrt(MEARTH / (3.0 * MSUN));
    place(
        &mut system,
        2,
        MOON,
        R_MOON,
        Host::Body(id(1)),
        orbit(fraction * r_h, 0.0, inclination_deg, 0.0),
    );
    system
}

/// Deux étoiles, puis une planète de 3 M⊕ autour de la première (série C) ou de la paire (série D).
fn binary(m_b: f64, a_b: f64, e_b: f64, a_planet: f64, around_pair: bool) -> Vec<SystemBody> {
    let mut system = vec![root_star()];
    place(
        &mut system,
        1,
        m_b * MSUN,
        R_STAR,
        Host::Body(id(0)),
        orbit(a_b * AU, e_b, 0.0, 0.0),
    );
    let host = if around_pair {
        Host::Pair(id(0), id(1))
    } else {
        Host::Body(id(0))
    };
    place(
        &mut system,
        2,
        P3,
        RE,
        host,
        orbit(a_planet * AU, 0.0, 0.0, 90.0),
    );
    system
}

fn case_set() -> Vec<(&'static str, Vec<SystemBody>, Option<Criterion>)> {
    use Criterion::{S3, S4, S5, S6, S7};
    let e = MEARTH;
    let j = MJUPITER;
    vec![
        (
            "A1",
            planets(&[(0.815 * e, 0.7233, 0.0), (e, 1.0, 0.0)]),
            None,
        ),
        ("A6", planets(&[(e, 1.0, 0.0), (e, 1.1, 0.0)]), None),
        ("A2", planets(&[(j, 5.2, 0.05), (j, 9.6, 0.05)]), None),
        ("A3", planets(&[(j, 5.2, 0.0), (j, 5.8, 0.0)]), Some(S3)),
        (
            "A4",
            planets(&[(10.0 * e, 1.0, 0.0), (10.0 * e, 1.05, 0.0)]),
            Some(S3),
        ),
        ("A5", planets(&[(j, 1.0, 0.0), (j, 1.3, 0.4)]), Some(S3)),
        ("B1", moon(0.257, 0.0, 0.0), None),
        ("B2", moon(0.35, 0.0, 0.0), None),
        ("B3", moon(0.55, 0.0, 0.0), Some(S4)),
        ("B7", moon(0.15, 0.5, 0.0), None),
        ("B4", moon(0.25, 0.5, 0.0), Some(S4)),
        ("B5", moon(0.6, 0.0, 180.0), None),
        ("B6", moon(1.1, 0.0, 180.0), Some(S5)),
        ("C1", binary(1.0, 20.0, 0.5, 1.0, false), None),
        ("C2", binary(1.0, 20.0, 0.5, 4.0, false), Some(S6)),
        ("C3", binary(1.0, 10.0, 0.0, 1.0, false), None),
        ("C4", binary(1.0, 10.0, 0.0, 5.2, false), Some(S6)),
        ("C5", binary(0.3, 40.0, 0.2, 5.2, false), None),
        ("D1", binary(1.0, 0.2, 0.0, 1.0, true), None),
        ("D2", binary(1.0, 0.2, 0.0, 0.36, true), Some(S7)),
        ("D3", binary(1.0, 1.0, 0.5, 5.0, true), None),
        ("D4", binary(1.0, 1.0, 0.5, 2.5, true), Some(S7)),
    ]
}

/// Le même système sans les centres déclarés : la hiérarchie est retrouvée dans les états (position et vitesse).
fn undeclared(system: &[SystemBody]) -> Vec<SystemBody> {
    system
        .iter()
        .map(|b| SystemBody { centre: None, ..*b })
        .collect()
}

#[test]
fn case_set_is_classified_tol_87_b_ca_177() {
    let mut failures = Vec::new();
    let cases = case_set();
    for (name, system, expected) in &cases {
        for (how, system) in [
            ("déclaré", system.clone()),
            ("retrouvé", undeclared(system)),
        ] {
            let got = assess_stability(&system);
            println!(
                "TOL-87 (b) {name} ({how}) : attendu {expected:?}, obtenu {:?}",
                criteria(&got)
            );
            // Centre non déclaré : une lune déjà hors de la sphère de Hill (B6) n'est plus reconnue comme lune, le
            // critère nommé peut différer. TOL-87 (b) porte sur la présence d'un avertissement.
            let ok = match expected {
                None => got.warnings.is_empty() && got.not_evaluated.is_empty(),
                Some(c) if how == "déclaré" => criteria(&got) == vec![*c],
                Some(_) => !got.warnings.is_empty(),
            };
            if !ok {
                failures.push(format!("{name} ({how}) : {got:?}"));
            }
        }
    }
    println!(
        "TOL-87 (b) : {} cas, {} erreurs (100 % exigé)",
        cases.len(),
        failures.len()
    );
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn a_warning_names_the_bodies_and_ignores_untouched_pairs() {
    let system = planets(&[(MJUPITER, 5.2, 0.0), (MJUPITER, 5.8, 0.0)]);
    let got = assess_stability(&system);
    assert_eq!(got.warnings[0].bodies, vec![id(1), id(2)]);
    let untouched: Vec<SystemBody> = system
        .iter()
        .map(|b| SystemBody {
            changed: false,
            centre: None,
            ..*b
        })
        .collect();
    assert_eq!(assess_stability(&untouched), Stability::default());
}

/// Terre (réelle, non modifiée) autour du Soleil, puis une étoile de 1 M☉ posée autour du Soleil à `a_au`.
fn star_near_earth(a_au: f64) -> Vec<SystemBody> {
    let mut system = planets(&[(MEARTH, 1.0, 0.0)]);
    system[1] = SystemBody {
        changed: false,
        centre: None,
        ..system[1]
    };
    place(
        &mut system,
        2,
        MSUN,
        R_STAR,
        Host::Body(id(0)),
        orbit(a_au * AU, 0.0, 0.0, 130.0),
    );
    system
}

#[test]
fn a_new_star_examines_the_existing_planets() {
    // CA-178 (a) : à 2 au, S-6 cite la Terre.
    let got = assess_stability(&star_near_earth(2.0));
    assert_eq!(criteria(&got), vec![Criterion::S6]);
    assert_eq!(got.warnings[0].bodies[0], id(1));
    // Étoile ajoutée très serrée : la Terre tourne alors autour de la paire (configuration D1, stable).
    assert!(assess_stability(&star_near_earth(0.2)).warnings.is_empty());
    assert_eq!(
        criteria(&assess_stability(&star_near_earth(0.8))),
        vec![Criterion::S7]
    );
}

#[test]
fn a_star_given_by_position_and_velocity_next_to_the_earth_warns_or_says_it_cannot() {
    let mut base = planets(&[(MEARTH, 1.0, 0.0)]);
    base[1] = SystemBody {
        changed: false,
        centre: None,
        ..base[1]
    };
    let added = |offset_m: f64, speed_m_per_s: f64, gm: f64| {
        let mut system = base.clone();
        let earth = base[1].state;
        let p = earth.position_m;
        let v = earth.velocity_m_per_s;
        system.push(SystemBody {
            id: id(2),
            gm_m3_per_s2: gm,
            radius_m: R_STAR,
            state: StateVector {
                position_m: [p[0] + offset_m, p[1], p[2]],
                velocity_m_per_s: [v[0], v[1], v[2] + speed_m_per_s],
            },
            changed: true,
            centre: None,
        });
        assess_stability(&system)
    };
    // CA-178 (b) : 1 M☉ à 0,01 au de la Terre, à sa vitesse : contact.
    let got = added(0.01 * AU, 0.0, MSUN);
    assert!(criteria(&got).contains(&Criterion::S1), "{got:?}");
    // Étoile lourde de passage, liée à rien : non évaluée, jamais un silence.
    let got = added(50.0 * AU, 2.0e5, 5.0 * MSUN);
    assert_eq!(got.not_evaluated, vec![id(2)], "{got:?}");
}

#[test]
fn contact_and_roche_at_one_percent_ca_177() {
    let gm_p = MEARTH;
    let roche = fluid_roche_limit_m(3.0e5, gm_p, MOON);
    let around_earth = |q: f64, radius_m: f64| {
        let mut system = planets(&[(gm_p, 1.0, 0.0)]);
        // Périastre q, e = 0,5 (le corps part de son apoastre, loin de tout contact).
        place(
            &mut system,
            2,
            MOON,
            radius_m,
            Host::Body(id(1)),
            orbit(q / 0.5, 0.5, 0.0, 180.0),
        );
        criteria(&assess_stability(&system))
    };
    // S-2 : `R_S` = 300 km, limite ~ 24 000 km, bien au-dessus du contact.
    assert_eq!(around_earth(roche * 0.99, 3.0e5), vec![Criterion::S2]);
    assert!(around_earth(roche * 1.01, 3.0e5).is_empty());
    // S-1 : une « lune » de 3 000 km, sous R_centre + R_créé (S-2 est alors atteint aussi).
    let contact = RE + 3.0e6;
    assert!(around_earth(contact * 0.99, 3.0e6).contains(&Criterion::S1));
    assert!(!around_earth(contact * 1.01, 3.0e6).contains(&Criterion::S1));
}

#[test]
fn outside_the_eccentricity_domain_or_unbound_is_not_evaluated() {
    // S-6 : e <= 0,8 ; S-7 : e <= 0,7.
    for (system, subject) in [
        (binary(1.0, 100.0, 0.85, 1.0, false), 2),
        (binary(1.0, 1.0, 0.75, 20.0, true), 2),
    ] {
        let got = assess_stability(&system);
        assert!(got.warnings.is_empty(), "{got:?}");
        assert_eq!(got.not_evaluated, vec![id(subject)]);
    }
    let mut system = planets(&[(MEARTH, 1.0, 0.0)]);
    system.push(SystemBody {
        id: id(9),
        gm_m3_per_s2: MEARTH,
        radius_m: RE,
        state: StateVector {
            position_m: [3.0 * AU, 0.0, 0.0],
            velocity_m_per_s: [0.0, 9.0e4, 0.0],
        },
        changed: true,
        centre: None,
    });
    assert_eq!(assess_stability(&system).not_evaluated, vec![id(9)]);
}

#[test]
fn a_moon_is_recognised() {
    let system = moon(0.257, 0.0, 0.0);
    assert!(is_moon(&system, id(2)));
    assert!(!is_moon(&system, id(1)));
    assert!(!is_moon(&binary(0.3, 40.0, 0.2, 5.2, false), id(2)));
}

#[test]
fn assessment_is_deterministic() {
    let system = binary(1.0, 20.0, 0.5, 4.0, false);
    assert_eq!(assess_stability(&system), assess_stability(&system));
    let _ = OrbitElements {
        ..orbit(AU, 0.0, 0.0, 0.0)
    };
}
