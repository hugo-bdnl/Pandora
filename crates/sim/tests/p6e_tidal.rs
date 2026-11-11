//! Lot P6e1 : détection des entrées sous la limite de Roche fluide (EF-29b ; impacts.md § Limite de Roche, § Règle
//! sans état R-1 à R-4 ; validation.md § Lot P6, cas A2).
//!
//! | Test | Critère |
//! |---|---|
//! | g0 | `a_fluide` d'une masse-test de 1 km, 3000 kg m^-3 autour de la Terre : 19 166,19 km (impacts.md) |
//! | g1 | survol à 0,9 et 1,1 `a_fluide` : une entrée à l'instant analytique ; aucune |
//! | g2 | créée à 0,9 `a_fluide` en s'éloignant, périastre sous la surface : une entrée à `t_e` (A2 cas 1) |
//! | g3 | créée à 0,9 `a_fluide` en approche, périastre sous la surface : aucune entrée (A2 cas 2) |
//! | g4 | sans rayon puis `set_particle_props` à `t_e` : aucune entrée avant, une à `t_e` (A2 cas 3) |
//! | g5 | `mu_S` = 0,2 `mu_Terre`, survol à 0,5 `a_fluide` : aucune entrée (A2 cas 4) |
//! | g6 | `contact_predicted` sous `mu_P` contre `mu_P + mu_S` : `q` différents, égaux à leur conique, 1e-12 (A2 cas 5) |
//! | g7 | orbite qui sort et revient : une entrée par passage (R-4) ; paires massives : idem, un pas à la fois |
//! | g8 | 1, 2, 3, 6 fragments : entrées bit à bit ; trajectoires identiques à celles sans propriétés (lecture seule) |
//! | g9 | `arm_tidal_check` après un changement du GM de `P` : une entrée à `t_e` (R-2 b) |
//!
//! Valeurs : GM de la Terre 3,986 004 355 07e14 m^3/s^2 (constantes.md : GMB x EMRAT / (1 + EMRAT), DE440), rayon
//! moyen 6371,0084 km (constantes.md § rayons, [PHYS]), GM de la Lune 4,902 800 118e12 (constantes.md), rayon 1737,4 km.
//! `G` = 6,674 30e-11 (CODATA 2022). Masse-test de 1 km et 3000 kg m^-3 : `mu_S` = 838,717 m^3 s^-2 (impacts.md).

mod common;
mod p3_harness;
mod p6b_support;

use p6b_support::*;
use pandora_sim::constants::GRAVITATIONAL_CONSTANT_M3_PER_KG_S2;
use pandora_sim::constants::{CONTACT_DISTANCE_RELATIVE_TOLERANCE, CONTACT_TIME_TOLERANCE_S};
use pandora_sim::det_math::sin;
use pandora_sim::testmass::{TestMassField, TestMassProps};
use pandora_sim::tidal::{
    TidalEntry, contact_predicted, fluid_roche_limit_m, osculating_periapsis_m,
    roche_pair_eligible, tidal_entries, tidal_entry_at,
};
use pandora_sim::{BodyState, StepPolynomial};

const EARTH_GM: f64 = 3.986_004_355_07e14;
const EARTH_RADIUS_M: f64 = 6.371_008_4e6;
const PARTICLE_RADIUS_M: f64 = 1.0e3;
const PARTICLE_DENSITY_KG_PER_M3: f64 = 3000.0;
/// Distance de départ des survols, m, et vitesse à l'infini approchée, m/s.
const START_DISTANCE_M: f64 = 1.0e8;
const FLYBY_SPEED_M_PER_S: f64 = 1.0e4;

fn earth() -> Body {
    Body {
        gm: EARTH_GM,
        radius_m: EARTH_RADIUS_M,
        position_m: [0.0; 3],
    }
}

fn particle_mu() -> f64 {
    let mass_kg = 4.0 / 3.0
        * std::f64::consts::PI
        * (PARTICLE_RADIUS_M * PARTICLE_RADIUS_M * PARTICLE_RADIUS_M)
        * PARTICLE_DENSITY_KG_PER_M3;
    GRAVITATIONAL_CONSTANT_M3_PER_KG_S2 * mass_kg
}

fn props() -> TestMassProps {
    TestMassProps {
        radius_m: PARTICLE_RADIUS_M,
        gm_m3_per_s2: particle_mu(),
    }
}

fn a_fluid_m() -> f64 {
    fluid_roche_limit_m(PARTICLE_RADIUS_M, EARTH_GM, particle_mu())
}

/// Survol en ligne : départ à `-START_DISTANCE_M` sur x, décalé de `b` sur y, vitesse `+x`, avec `b` tel que le
/// périastre de la conique soit `q_m` (`h^2 = 2 q mu + 2 E q^2`, `h = b v`).
fn flyby(q_m: f64) -> ([f64; 3], [f64; 3]) {
    let v = FLYBY_SPEED_M_PER_S;
    let energy = 0.5 * v * v - EARTH_GM / START_DISTANCE_M;
    let b = (2.0 * q_m * EARTH_GM + 2.0 * energy * q_m * q_m).sqrt() / v;
    ([-START_DISTANCE_M, b, 0.0], [v, 0.0, 0.0])
}

fn with_props(x: [f64; 3], v: [f64; 3]) -> Particle {
    Particle {
        x,
        v,
        props: props(),
    }
}

fn entries_of(prop: &pandora_sim::TestMassPropagator) -> Vec<TidalEntry> {
    prop.tidal_entries()
}

#[test]
fn g0_fluid_roche_limit_of_a_one_kilometre_rock_around_the_earth() {
    let a_km = a_fluid_m() / 1.0e3;
    println!("g0 a_fluide = {a_km:.3} km (impacts.md : 19 166,19)");
    assert!((a_km / 19_166.19 - 1.0).abs() < 1.0e-5, "{a_km}");
}

#[test]
fn g1_flyby_at_0_9_a_fluid_has_one_entry_and_at_1_1_none() {
    let a = a_fluid_m();
    let (x, v) = flyby(0.9 * a);
    let mut prop = propagator(&[earth()], Some(0), &[with_props(x, v)], 1);
    prop.advance_validated_to(BLOCK_S).expect("bloc");
    let entries = entries_of(&prop);
    assert_eq!(entries.len(), 1, "{entries:?}");
    assert_eq!((entries[0].primary, entries[0].secondary), (0, 0));
    let expected = analytic_contact_time_s(EARTH_GM, x, v, a).expect("entrée analytique");
    let dt = (entries[0].t_tdb_s - expected).abs();
    let f = (analytic_radius_m(EARTH_GM, x, v, entries[0].t_tdb_s) - a).abs();
    println!(
        "g1 0,9 a : t_e = {:.6} s, |dt| = {dt:.3e} s, |f| = {f:.3e} m",
        entries[0].t_tdb_s
    );
    assert!(dt <= CONTACT_TIME_TOLERANCE_S || f <= CONTACT_DISTANCE_RELATIVE_TOLERANCE * a);
    assert!(prop.contacts().is_empty());

    let (x, v) = flyby(1.1 * a);
    let mut prop = propagator(&[earth()], Some(0), &[with_props(x, v)], 1);
    prop.advance_validated_to(BLOCK_S).expect("bloc");
    assert!(entries_of(&prop).is_empty());
}

fn tangent_receding(r_m: f64, radial: f64, tangential: f64) -> ([f64; 3], [f64; 3]) {
    ([r_m, 0.0, 0.0], [radial, tangential, 0.0])
}

fn created_at(x: [f64; 3], v: [f64; 3]) -> (pandora_sim::TestMassPropagator, f64) {
    let mut prop = propagator(&[earth()], Some(0), &[], 1);
    prop.advance_validated_to(BLOCK_S).expect("bloc");
    let t_e = 0.5 * BLOCK_S;
    prop.add_particle_with(t_e, x, v, props()).expect("ajout");
    (prop, t_e)
}

#[test]
fn g2_created_receding_below_the_limit_with_a_periapsis_under_the_surface_has_one_entry_at_t_e() {
    let (x, v) = tangent_receding(0.9 * a_fluid_m(), 4.0e3, 100.0);
    let q = osculating_periapsis_m(EARTH_GM, x, v);
    assert!(q < EARTH_RADIUS_M + PARTICLE_RADIUS_M, "q = {q}");
    let (prop, t_e) = created_at(x, v);
    let entries = entries_of(&prop);
    assert_eq!(entries.len(), 1, "{entries:?}");
    assert_eq!(entries[0].t_tdb_s, t_e);
    assert_eq!((entries[0].primary, entries[0].secondary), (0, 0));
}

#[test]
fn g3_created_approaching_below_the_limit_with_a_periapsis_under_the_surface_has_no_entry() {
    let (x, v) = tangent_receding(0.9 * a_fluid_m(), -4.0e3, 100.0);
    assert!(osculating_periapsis_m(EARTH_GM, x, v) < EARTH_RADIUS_M + PARTICLE_RADIUS_M);
    let (mut prop, _) = created_at(x, v);
    assert!(entries_of(&prop).is_empty());
    prop.advance_validated_to(2.0 * BLOCK_S).expect("bloc");
    assert_eq!(prop.contacts().len(), 1, "la particule touche la Terre");
    assert!(
        entries_of(&prop).is_empty(),
        "contact prévu : pas d'avertissement"
    );
}

#[test]
fn g4_a_particle_without_radius_gets_its_entry_when_the_properties_are_set() {
    let r = 0.9 * a_fluid_m();
    let circular = (EARTH_GM / r).sqrt();
    let mut prop = propagator(
        &[earth()],
        Some(0),
        &[particle([r, 0.0, 0.0], [0.0, circular, 0.0])],
        1,
    );
    prop.advance_validated_to(BLOCK_S).expect("bloc");
    assert!(entries_of(&prop).is_empty(), "sans rayon : pas de limite");
    prop.set_particle_props(0, props()).expect("propriétés");
    let entries = entries_of(&prop);
    assert_eq!(entries.len(), 1, "{entries:?}");
    assert_eq!(entries[0].t_tdb_s, prop.validated_time_tdb_s());
    // Sans rayon connu mais avec une masse seule : toujours pas de limite.
    let mut prop = propagator(
        &[earth()],
        Some(0),
        &[particle([r, 0.0, 0.0], [0.0, circular, 0.0])],
        1,
    );
    prop.advance_validated_to(BLOCK_S).expect("bloc");
    let mass_only = TestMassProps {
        radius_m: 0.0,
        gm_m3_per_s2: particle_mu(),
    };
    prop.set_particle_props(0, mass_only).expect("propriétés");
    assert!(entries_of(&prop).is_empty());
}

#[test]
fn g5_a_particle_heavier_than_a_tenth_of_the_primary_has_no_limit() {
    let (x, v) = flyby(0.5 * a_fluid_m());
    let heavy = Particle {
        x,
        v,
        props: TestMassProps {
            radius_m: PARTICLE_RADIUS_M,
            gm_m3_per_s2: 0.2 * EARTH_GM,
        },
    };
    let mut prop = propagator(&[earth()], Some(0), &[heavy], 1);
    prop.advance_validated_to(BLOCK_S).expect("bloc");
    assert!(entries_of(&prop).is_empty());
    // Témoin : le même survol avec la masse de 3000 kg m^-3 produit bien une entrée.
    let mut prop = propagator(&[earth()], Some(0), &[with_props(x, v)], 1);
    prop.advance_validated_to(BLOCK_S).expect("bloc");
    assert_eq!(entries_of(&prop).len(), 1);
    assert!(roche_pair_eligible(
        EARTH_GM,
        particle_mu(),
        EARTH_RADIUS_M,
        PARTICLE_RADIUS_M
    ));
    assert!(!roche_pair_eligible(
        EARTH_GM,
        0.2 * EARTH_GM,
        EARTH_RADIUS_M,
        PARTICLE_RADIUS_M
    ));
    assert!(roche_pair_eligible(
        EARTH_GM,
        0.1 * EARTH_GM,
        EARTH_RADIUS_M,
        PARTICLE_RADIUS_M
    ));
    assert!(!roche_pair_eligible(
        EARTH_GM,
        particle_mu(),
        0.0,
        PARTICLE_RADIUS_M
    ));
    assert!(!roche_pair_eligible(
        EARTH_GM,
        0.0,
        EARTH_RADIUS_M,
        PARTICLE_RADIUS_M
    ));
}

/// Périastre par le vecteur excentricité : `q = h^2 / (mu (1 + |e|))`, chemin indépendant de l'énergie.
fn conic_periapsis_m(mu: f64, r: [f64; 3], v: [f64; 3]) -> f64 {
    let (rn, v2) = (norm(r), norm(v) * norm(v));
    let rv = r[0] * v[0] + r[1] * v[1] + r[2] * v[2];
    let e_vec = [0, 1, 2].map(|c| ((v2 - mu / rn) * r[c] - rv * v[c]) / mu);
    let h = norm(cross(r, v));
    h * h / (mu * (1.0 + norm(e_vec)))
}

#[test]
fn g6_contact_prediction_uses_the_relative_mu_of_the_pair() {
    let (r, v) = ([2.0e7, 3.0e6, 0.0], [-3.0e3, 1.0e3, 0.0]);
    let (mu_p, mu_s) = (EARTH_GM, 0.05 * EARTH_GM);
    let (q_alone, q_pair) = (
        osculating_periapsis_m(mu_p, r, v),
        osculating_periapsis_m(mu_p + mu_s, r, v),
    );
    let (c_alone, c_pair) = (
        conic_periapsis_m(mu_p, r, v),
        conic_periapsis_m(mu_p + mu_s, r, v),
    );
    println!("g6 q(mu_P) = {q_alone:.6} m, q(mu_P + mu_S) = {q_pair:.6} m");
    assert!((q_alone / c_alone - 1.0).abs() < 1.0e-12);
    assert!((q_pair / c_pair - 1.0).abs() < 1.0e-12);
    assert!(
        ((q_alone - q_pair) / q_alone).abs() > 1.0e-3,
        "q différents"
    );
    let between = 0.5 * (q_alone + q_pair);
    let (alone, pair) = (
        contact_predicted(mu_p, r, v, between),
        contact_predicted(mu_p + mu_s, r, v, between),
    );
    assert_ne!(alone, pair, "la somme des rayons les sépare");
    assert_eq!(alone, q_alone <= between);
    assert_eq!(pair, q_pair <= between);
    // `<=` : le périastre égal à la somme des rayons est un contact ; en s'éloignant, jamais.
    assert!(contact_predicted(mu_p, r, v, q_alone));
    assert!(!contact_predicted(
        mu_p,
        r,
        [-v[0], -v[1], 0.0],
        10.0 * q_alone
    ));
}

fn kepler_time_from_apoapsis_s(mu: f64, a_semi: f64, e: f64, r: f64) -> f64 {
    // Temps depuis l'apoapside jusqu'à l'entrée à `r` en descendant : M = 2 pi - (E_a - e sin E_a), M0 = pi.
    let big_e = acos((1.0 - r / a_semi) / e);
    let m_in = 2.0 * std::f64::consts::PI - (big_e - e * sin(big_e));
    let n = (mu / (a_semi * a_semi * a_semi)).sqrt();
    (m_in - std::f64::consts::PI) / n
}

#[test]
fn g7_an_orbit_that_leaves_and_comes_back_has_one_entry_per_pass() {
    let a = a_fluid_m();
    let (q, big_q) = (0.5 * a, 3.0 * a);
    let (a_semi, e) = (0.5 * (q + big_q), (big_q - q) / (big_q + q));
    let speed_apo = (EARTH_GM * (1.0 - e) / (a_semi * (1.0 + e))).sqrt();
    let n = (EARTH_GM / (a_semi * a_semi * a_semi)).sqrt();
    let period = 2.0 * std::f64::consts::PI / n;
    let first = kepler_time_from_apoapsis_s(EARTH_GM, a_semi, e, a);
    let end = BLOCK_S;
    let expected = ((end - first) / period).floor() as usize + 1;
    let mut prop = propagator(
        &[earth()],
        Some(0),
        &[with_props([big_q, 0.0, 0.0], [0.0, speed_apo, 0.0])],
        1,
    );
    prop.advance_validated_to(end).expect("bloc");
    let entries = entries_of(&prop);
    println!(
        "g7 {} entrées pour {expected} passages, période {period:.1} s",
        entries.len()
    );
    assert_eq!(entries.len(), expected);
    assert!(expected >= 40);
    let dt = (entries[0].t_tdb_s - first).abs();
    assert!(dt < 1.0e-3, "première entrée à {dt} s de Kepler");
    for w in entries.windows(2) {
        let gap = w[1].t_tdb_s - w[0].t_tdb_s;
        assert!(
            (gap - period).abs() < 1.0e-2 * period,
            "écart {gap} contre {period}"
        );
    }
}

fn moving_pair_step(t0: f64, start_x: f64, speed: f64, offset: f64) -> StepPolynomial {
    // Corps 0 (Terre) immobile à l'origine ; corps 1 (Lune) en ligne droite : polynôme sans accélération.
    let mut s = StepPolynomial::zeroed(6);
    s.t0_tdb_s = t0;
    s.dt_s = 3600.0;
    s.t1_tdb_s = t0 + 3600.0;
    s.position_m[3..6].copy_from_slice(&[start_x, offset, 0.0]);
    s.velocity_m_per_s[3..6].copy_from_slice(&[speed, 0.0, 0.0]);
    s
}

#[test]
fn g7_massive_pairs_have_one_entry_per_inward_crossing_and_none_when_starting_inside() {
    let gm = [EARTH_GM, MOON_GM];
    let radii = [EARTH_RADIUS_M, MOON_RADIUS_M];
    let a = fluid_roche_limit_m(MOON_RADIUS_M, EARTH_GM, MOON_GM);
    assert!((a / 1.0e3 / 18_485.28 - 1.0).abs() < 1.0e-5, "a = {a}");
    let (speed, offset) = (1.0e4, 0.9 * a);
    // Entrant : de x = -1,2 a vers +x à 10 km/s, décalé de 0,9 a (périastre conique 0,9 a environ > R_sum).
    let inbound = moving_pair_step(0.0, -1.2 * a, speed, offset);
    let first = tidal_entries(&inbound, &gm, &radii);
    assert_eq!(first.len(), 1, "{first:?}");
    assert_eq!((first[0].primary, first[0].secondary), (0, 1));
    let x_at = -1.2 * a + speed * first[0].t_tdb_s;
    let d = (x_at * x_at + offset * offset).sqrt();
    assert!((d / a - 1.0).abs() < 1.0e-9, "d/a = {}", d / a);
    // Déjà dedans au début du pas (et qui en sort) : aucune entrée ; puis un second passage : une entrée.
    let inside_to_out = moving_pair_step(3600.0, -0.2 * a, speed, offset);
    assert!(tidal_entries(&inside_to_out, &gm, &radii).is_empty());
    let second_pass = moving_pair_step(7200.0, -1.2 * a, speed, offset);
    assert_eq!(tidal_entries(&second_pass, &gm, &radii).len(), 1);
    // À 1,1 a : aucune. Paire non éligible (Lune plus lourde que 0,1 de la Terre) : aucune.
    assert!(
        tidal_entries(
            &moving_pair_step(0.0, -1.2 * a, speed, 1.1 * a),
            &gm,
            &radii
        )
        .is_empty()
    );
    assert!(tidal_entries(&inbound, &[EARTH_GM, 0.5 * EARTH_GM], &radii).is_empty());
    // P est le plus grand GM, quel que soit l'ordre des indices.
    let mut swapped = StepPolynomial::zeroed(6);
    swapped.t0_tdb_s = 0.0;
    swapped.dt_s = 3600.0;
    swapped.t1_tdb_s = 3600.0;
    swapped.position_m[0..3].copy_from_slice(&[-1.2 * a, offset, 0.0]);
    swapped.velocity_m_per_s[0..3].copy_from_slice(&[speed, 0.0, 0.0]);
    let reversed = tidal_entries(
        &swapped,
        &[MOON_GM, EARTH_GM],
        &[MOON_RADIUS_M, EARTH_RADIUS_M],
    );
    assert_eq!(reversed.len(), 1);
    assert_eq!((reversed[0].primary, reversed[0].secondary), (1, 0));
    // Un contact prévu (périastre conique sous R_sum, en approche) : aucune entrée (R-3).
    let head_on = moving_pair_step(0.0, -1.2 * a, speed, 0.0);
    assert!(tidal_entries(&head_on, &gm, &radii).is_empty());
}

#[test]
fn g7_entry_at_an_instant_follows_the_events_that_change_the_pair() {
    let a = fluid_roche_limit_m(MOON_RADIUS_M, EARTH_GM, MOON_GM);
    let body = |x: f64, y: f64, vx: f64, gm: f64, radius_m: f64| BodyState {
        position_m: [x, y, 0.0],
        velocity_m_per_s: [vx, 0.0, 0.0],
        gm_m3_per_s2: gm,
        radius_m,
    };
    let radii = [EARTH_RADIUS_M, MOON_RADIUS_M];
    let at = |moon_x: f64, moon_vx: f64, earth_gm: f64| {
        let bodies = [
            body(0.0, 0.0, 0.0, earth_gm, EARTH_RADIUS_M),
            body(moon_x, 0.0, moon_vx, MOON_GM, MOON_RADIUS_M),
        ];
        (
            tidal_entry_at(5.0, &bodies, &radii, &[1]),
            tidal_entry_at(5.0, &bodies, &radii, &[0]),
        )
    };
    // Sous la limite, en s'éloignant, périastre osculateur sous la surface (vitesse purement radiale) : une entrée.
    let (moon, earth_changed) = at(0.9 * a, 1.0e3, EARTH_GM);
    assert_eq!(
        moon,
        vec![TidalEntry {
            t_tdb_s: 5.0,
            primary: 0,
            secondary: 1
        }]
    );
    assert_eq!(
        earth_changed, moon,
        "même paire, même entrée quel que soit le corps changé"
    );
    // En approche (contact prévu) : aucune. Hors limite : aucune. Corps non concerné : aucune.
    assert!(at(0.9 * a, -1.0e3, EARTH_GM).0.is_empty());
    assert!(at(1.1 * a, 1.0e3, EARTH_GM).0.is_empty());
    let bodies = [
        body(0.0, 0.0, 0.0, EARTH_GM, EARTH_RADIUS_M),
        body(0.9 * a, 0.0, 1.0e3, MOON_GM, MOON_RADIUS_M),
    ];
    assert!(tidal_entry_at(5.0, &bodies, &radii, &[]).is_empty());
    // GM de la Terre x 9000 : la Lune à 384 400 km passe sous la limite (impacts.md, R-2 b).
    let (moon, _) = at(3.844e8, 1.0e3, 9000.0 * EARTH_GM);
    assert_eq!(moon.len(), 1);
    assert!(at(3.844e8, 1.0e3, EARTH_GM).0.is_empty());
}

fn population() -> Vec<Particle> {
    let a = a_fluid_m();
    [0.5, 0.8, 0.9, 1.05, 1.3, 2.0]
        .iter()
        .map(|f| {
            let (x, v) = flyby(f * a);
            with_props(x, v)
        })
        .chain((1..=6).map(|k| {
            let r = (1.0 + 0.4 * k as f64) * a;
            Particle {
                x: [r, 0.0, 0.0],
                v: [0.0, 0.8 * (EARTH_GM / r).sqrt(), 0.0],
                props: props(),
            }
        }))
        .collect()
}

#[test]
fn g8_entries_do_not_depend_on_the_fragment_count_and_never_change_a_trajectory() {
    let pop = population();
    let bare: Vec<Particle> = pop.iter().map(|p| particle(p.x, p.v)).collect();
    let run = |particles: &[Particle], shards: usize| {
        let mut prop = propagator(&[earth()], Some(0), particles, shards);
        prop.advance_validated_to(3.0 * BLOCK_S).expect("blocs");
        prop
    };
    let reference = run(&pop, 1);
    let ref_entries = entries_of(&reference);
    assert!(!ref_entries.is_empty());
    for shards in [1, 2, 3, 6] {
        let other = run(&pop, shards);
        let bits = |e: &[TidalEntry]| -> Vec<(u64, usize, usize)> {
            e.iter()
                .map(|t| (t.t_tdb_s.to_bits(), t.primary, t.secondary))
                .collect()
        };
        assert_eq!(
            bits(&entries_of(&other)),
            bits(&ref_entries),
            "{shards} fragments"
        );
        assert_eq!(outcome(&other), outcome(&reference), "{shards} fragments");
    }
    // Lecture seule : mêmes états (hors contacts, qui dépendent du rayon) que sans propriétés pour les particules
    // qui ne touchent pas la Terre.
    let plain = run(&bare, 1);
    let mut compared = 0;
    for i in 0..pop.len() {
        if reference.contacts().iter().any(|c| c.particle == i)
            || plain.contacts().iter().any(|c| c.particle == i)
        {
            continue;
        }
        compared += 1;
        let (a, b) = (reference.validated_state(i), plain.validated_state(i));
        assert_eq!(
            (bits3(a.0), bits3(a.1)),
            (bits3(b.0), bits3(b.1)),
            "particule {i}"
        );
    }
    println!(
        "g8 : {compared} particules comparées, {} entrées",
        ref_entries.len()
    );
    assert!(compared >= 6);
}

#[test]
fn g9_a_changed_gm_of_the_primary_arms_the_check_of_the_particles_around_it() {
    let a = a_fluid_m();
    let r = 1.5 * a;
    let circular = (EARTH_GM / r).sqrt();
    let mut prop = propagator(
        &[earth()],
        Some(0),
        &[with_props([r, 0.0, 0.0], [0.0, circular, 0.0])],
        1,
    );
    prop.advance_validated_to(BLOCK_S).expect("bloc");
    assert!(entries_of(&prop).is_empty());
    let t_e = prop.validated_time_tdb_s();
    prop.reanchor(t_e).expect("ré-ancrage");
    let bigger = TestMassField {
        gm_m3_per_s2: vec![8.0 * EARTH_GM],
        radius_m: vec![EARTH_RADIUS_M],
        primary: Some(0),
        solar_1pn: false,
    };
    prop.rebuild_for_field(bigger, BLOCK_S).expect("champ");
    assert!(
        entries_of(&prop).is_empty(),
        "rebuild_for_field n'est pas une entrée"
    );
    // Un corps non modifié : rien. Le primaire modifié : une entrée, à l'instant de l'événement.
    prop.arm_tidal_check(t_e, None, Some(&[]))
        .expect("armement");
    prop.arm_tidal_check(t_e, Some(&[]), None)
        .expect("armement");
    let body = Body {
        gm: 8.0 * EARTH_GM,
        ..earth()
    };
    for k in 1..RING_STEPS {
        prop.push_polynomial(&ring_polynomial(&[body], k))
            .expect("anneau");
    }
    prop.propagate_exact_to(t_e).expect("examen à l'instant");
    assert!(entries_of(&prop).is_empty());
    prop.arm_tidal_check(t_e, None, Some(&[0]))
        .expect("armement");
    prop.propagate_exact_to(t_e).expect("examen à l'instant");
    let entries = entries_of(&prop);
    assert_eq!(entries.len(), 1, "{entries:?}");
    assert_eq!(entries[0].t_tdb_s, t_e);
}
