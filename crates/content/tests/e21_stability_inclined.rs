//! Orbites rétrogrades et inclinées : seuils et bords des zones (creation-astres.md § 6, TOL-87). Le classement des cas
//! F à I est dans `e21_stability.rs`.

mod e21_support;

use e21_support::stability_cases::*;
use e21_support::*;
use pandora_content::creator::{
    Criterion, Host, Stability, SystemBody, assess_stability, q21_low_fraction,
    s5_retrograde_fraction, s6_retrograde_limit_m, s7_inclined_limits_m,
};
use pandora_model::StateVector;
use std::f64::consts::{FRAC_PI_2, FRAC_PI_3, PI};

const TOL_87_RELATIVE: f64 = 5.0e-4;

#[test]
fn inclined_thresholds_match_the_document_tol_87_a() {
    let mut worst = 0.0_f64;
    let mut check = |got: f64, want: f64| {
        worst = worst.max(rel(got, want));
        println!("seuil : {got:.6} contre {want}");
        assert!(rel(got, want) <= TOL_87_RELATIVE, "{got} contre {want}");
    };
    // Tableau F à I de CRA § 6.
    check(q21_low_fraction(0.0), 0.6684);
    check(s5_retrograde_fraction(0.0, 0.8), 0.2002);
    check(s6_retrograde_limit_m(20.0, 0.5, 0.0), 7.770);
    check(1.5 * s6_retrograde_limit_m(20.0, 0.5, 0.0), 11.655);
    check(s6_retrograde_limit_m(20.0, 0.5, 0.5), 3.325);
    check(1.5 * s6_retrograde_limit_m(20.0, 0.5, 0.5), 4.9875);
    for (e_b, i, inner, outer) in [
        (0.0, PI, 0.944_92, 1.186_23),
        (0.5, PI, 1.933_07, 2.675_70),
        (0.0, FRAC_PI_2, 1.943_49, 2.901_79),
    ] {
        let got = s7_inclined_limits_m(1.0, 0.5, e_b, 0.0, i);
        check(got.0, inner);
        check(got.1, outer);
    }
    // `e_p`, `μ` et `i` non nuls : valeurs de `s7_any`, tools/physics-lab/e21_retrograde_stability.py.
    for (mu, e_b, e_p, i, inner, outer) in [
        (0.1, 0.5, 0.4, FRAC_PI_3, 4.477_591, 8.306_415),
        (0.1, 0.9, 0.8, PI, 19.143_447, 29.121_478),
    ] {
        let got = s7_inclined_limits_m(1.0, mu, e_b, e_p, i);
        check(got.0, inner);
        check(got.1, outer);
    }
    println!("TOL-87 (a), inclinées : {worst:e} (<= {TOL_87_RELATIVE:e})");
}

fn verdict(s: &Stability) -> (Vec<Criterion>, Vec<u64>) {
    let mut skipped: Vec<u64> = s.not_evaluated.iter().map(|id| id.0).collect();
    skipped.sort_unstable();
    (s.warnings.iter().map(|w| w.criterion).collect(), skipped)
}

fn assessed(system: &[SystemBody]) -> (Vec<Criterion>, Vec<u64>) {
    verdict(&assess_stability(system))
}

fn warns(c: Criterion) -> (Vec<Criterion>, Vec<u64>) {
    (vec![c], vec![])
}

fn skips(ids: &[u64]) -> (Vec<Criterion>, Vec<u64>) {
    (vec![], ids.to_vec())
}

fn nothing() -> (Vec<Criterion>, Vec<u64>) {
    (vec![], vec![])
}

/// Zones : prograde sous 39,23°, rétrograde à partir de 150°.
#[test]
fn zone_limits_are_at_39_and_150_degrees() {
    for (i, s6, s3_reached, s3_wide) in [
        (39.0, nothing(), warns(Criterion::S3), nothing()),
        (40.0, skips(&[2]), skips(&[1, 2]), skips(&[1, 2])),
        (149.0, skips(&[2]), skips(&[1, 2]), skips(&[1, 2])),
        (151.0, nothing(), skips(&[1, 2]), nothing()),
    ] {
        let planet = inclined_binary(1.0, 20.0, 0.0, false, (2.0, 0.0, i));
        assert_eq!(assessed(&planet), s6, "S-6 à {i}°");
        assert_eq!(assessed(&twin_jupiters(5.8, i)), s3_reached, "S-3 à {i}°");
        assert_eq!(assessed(&twin_jupiters(10.4, i)), s3_wide, "S-3 à {i}°");
    }
}

#[test]
fn s3_not_evaluated_cites_the_changed_planets_or_both_when_only_the_centre_is() {
    let mut system = twin_jupiters(5.8, 180.0);
    system[1].changed = false;
    assert_eq!(assessed(&system), skips(&[2]));
    system[2].changed = false;
    assert_eq!(assessed(&system), nothing());
    system[0].changed = true;
    assert_eq!(assessed(&system), skips(&[1, 2]));
}

#[test]
fn inclined_moons_use_the_low_limit_of_q21() {
    // `f_bas` = 0,2554 à `e_p` = 0,5.
    assert_eq!(assessed(&moon(0.27, 0.5, 60.0)), warns(Criterion::S4));
    assert_eq!(assessed(&moon(0.27, 0.5, 120.0)), warns(Criterion::S5));
    assert_eq!(assessed(&moon(0.24, 0.5, 60.0)), skips(&[2]));
    // Rétrograde : l'apoastre (0,72) dépasse `f_bas`, le demi-grand axe (0,6) reste sous `f_haut` = 0,748.
    assert_eq!(assessed(&eccentric_moon(0.6, 0.0, 180.0, 0.2)), skips(&[2]));
    // `e_p` > 0,8 : hors de [Q21] pour une lune non prograde.
    assert_eq!(assessed(&moon(0.72, 0.85, 60.0)), skips(&[2]));
    assert_eq!(assessed(&moon(0.9, 0.85, 180.0)), skips(&[2]));
}

#[test]
fn inclined_planets_of_a_pair_follow_their_own_domains() {
    let s_type = |e_b: f64, a: f64, e_p: f64| {
        assessed(&inclined_binary(1.0, 20.0, e_b, false, (a, e_p, 180.0)))
    };
    // L_r = 7,77 au : l'apoastre de la planète compte.
    assert_eq!(s_type(0.0, 7.0, 0.0), nothing());
    assert_eq!(s_type(0.0, 7.0, 0.2), skips(&[2]));
    assert_eq!(s_type(0.85, 1.0, 0.0), skips(&[2]));
    let p_type = |e_b: f64, a: f64, e_p: f64| {
        assessed(&inclined_binary(1.0, 1.0, e_b, true, (a, e_p, 180.0)))
    };
    // [G24] va jusqu'à `e` = 0,9 pour la paire et `e_p` = 0,8 pour la planète.
    assert_eq!(p_type(0.85, 20.0, 0.0), nothing());
    assert_eq!(p_type(0.95, 20.0, 0.0), skips(&[2]));
    assert_eq!(p_type(0.0, 20.0, 0.85), skips(&[2]));
}

/// « Corps non lié à la paire → S-7 » passe avant l'inclinaison.
#[test]
fn a_planet_unbound_from_the_pair_warns_at_any_inclination() {
    let mut system = vec![root_star()];
    place(
        &mut system,
        1,
        MEARTH,
        RE,
        Host::Body(id(0)),
        orbit(AU, 0.0, 180.0, 0.0),
    );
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
        orbit(0.2 * AU, 0.0, 0.0, 0.0),
    );
    assert_eq!(assessed(&system), warns(Criterion::S7));
}

/// Moment cinétique nul (orbite rectiligne ou vitesse relative nulle) : périastre nul, S-1 ; ni panique ni silence.
#[test]
fn zero_angular_momentum_is_contact_never_silence() {
    for velocity in [[0.0; 3], [1.0e3, 0.0, 0.0]] {
        let body = |n: u64, gm: f64, radius_m: f64| SystemBody {
            id: id(n),
            gm_m3_per_s2: gm,
            radius_m,
            state: StateVector {
                position_m: [n as f64 * AU, 0.0, 0.0],
                velocity_m_per_s: velocity,
            },
            changed: true,
            centre: Some(Host::Body(id(0))),
        };
        for system in [
            vec![root_star(), body(1, MEARTH, RE)],
            vec![root_star(), body(1, MSUN, R_STAR), body(2, MEARTH, RE)],
        ] {
            let judged = system[system.len() - 1].id;
            let got = assess_stability(&system);
            assert!(
                got.warnings
                    .iter()
                    .any(|w| w.criterion == Criterion::S1 && w.bodies[0] == judged),
                "{got:?}"
            );
            assert!(!got.not_evaluated.contains(&judged), "{got:?}");
        }
    }
}
