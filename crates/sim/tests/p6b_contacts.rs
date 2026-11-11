//! Lot P6b : détection des contacts dans `sim` (EF-24 ; ADR-0009 règle 5 ; masses-tests-pas-decouples.md § 8 règle 5
//! et § 8.1 ; modele-dynamique.md § Détection de collision continue).
//!
//! | Test | Critère |
//! |---|---|
//! | b1 `b1_*` | masse-test à 20 km/s vers un corps de type Lune, `b` = 0 à 0,99 `R_cap` : `|Δt| <= 1e-6 s` ou `|f| <= 1e-9 R` contre l'hyperbole à deux corps ; `b` = 1,05 `R_cap` : aucun contact |
//! | b2 `b2_*` | chute radiale dans le primaire ; traversée rasante du primaire en un sous-pas de 32 j : contact détecté |
//! | b3 `b3_*` | masse-test créée dans un corps, sur sa surface, ou à `R + R_p` : contact à `t_e`, aucune erreur |
//! | b4 `b4_*` | mêmes contacts pour 1, 2, 3, 6 fragments et trois cadences de validation : égalité de bits |
//! | b5 `b5_*` | région sans primaire : contact avec le corps restant, corps sans masse ignoré |
//! | b6 `b6_*` | `earliest_contact` (frontal, rasant, départ en recouvrement, plus précoce de trois corps), `overlapping_pairs` |
//! | b7 `b7_*` | `massive_encounter_limit_s` : valeurs exactes sur cas synthétiques |
//! | b8 `b8_*` (`p6b_state.rs`) | non-régression : scène `bench` sans limiteur (hachage CA-23), scène R1 avec limiteur sur 10 ans |
//! | b10 `b10_*` (`p6b_state.rs`) | propriétés et drapeau de contact : `snapshot_at`, `restore`, `rewind_to`, rejeu d'événements |
//! | b11 | indicatif, `#[ignore]`, release : `p3_testmass_perf::cost_per_simulated_year`, avant et après (`measurements/p6/p6b-throughput.md`) |
//!
//! Les corps sont immobiles (polynômes constants) : la solution à deux corps de référence est alors exacte. Valeurs :
//! GM de la Lune 4,902 800 118e12 m^3/s^2 (constantes.md § masses, GMB et EMRAT de DE440), rayon 1737,4 km
//! (constantes.md § rayons, [SATS]), rayon du Soleil 695 700 km (R☉ᴺ, IAU 2015 B3, constantes.md).

mod common;
mod p3_harness;
mod p6b_support;

use p6b_support::*;
use pandora_sim::collision::{
    earliest_contact, first_inward_crossing, massive_encounter_limit_s, overlapping_pairs,
};
use pandora_sim::constants::{
    AU_M, CONTACT_DISTANCE_RELATIVE_TOLERANCE, CONTACT_TIME_TOLERANCE_S, GM_SUN_M3_PER_S2,
    MASSIVE_ENCOUNTER_DT_MIN_S,
};
use pandora_sim::det_math::{cos, sin};
use pandora_sim::testmass::{TestMassContact, TestMassProps};
use pandora_sim::{BodyState, StepPolynomial};

// ---------------------------------------------------------------------------------------------------------
// b1

#[test]
fn b1_inbound_contact_matches_the_two_body_hyperbola_for_impact_parameters_up_to_0_99() {
    let (distance_m, speed) = (3.0e8, 20.0e3);
    let r_cap = capture_radius_m(MOON_GM, MOON_RADIUS_M, speed);
    for fraction in [0.0, 0.25, 0.5, 0.9, 0.99] {
        let (x, v) = inbound(distance_m, fraction * r_cap, speed);
        let mut prop = propagator(&[moon_at_origin()], None, &[particle(x, v)], 1);
        prop.advance_validated_to(BLOCK_S).expect("bloc");
        let contacts = prop.contacts();
        assert_eq!(
            contacts.len(),
            1,
            "b = {fraction} R_cap : un contact attendu"
        );
        let c = contacts[0];
        assert_eq!((c.body, c.particle), (0, 0));
        let expected = analytic_contact_time_s(MOON_GM, x, v, MOON_RADIUS_M).expect("contact");
        let dt = (c.t_tdb_s - expected).abs();
        let f = (analytic_radius_m(MOON_GM, x, v, c.t_tdb_s) - MOON_RADIUS_M).abs();
        println!(
            "b1 b = {fraction} R_cap : t_c = {:.6} s, |dt| = {dt:.3e} s, |f| = {f:.3e} m (1e-9 R = {:.3e} m)",
            c.t_tdb_s,
            CONTACT_DISTANCE_RELATIVE_TOLERANCE * MOON_RADIUS_M
        );
        assert!(
            dt <= CONTACT_TIME_TOLERANCE_S
                || f <= CONTACT_DISTANCE_RELATIVE_TOLERANCE * MOON_RADIUS_M,
            "b = {fraction} R_cap : dt = {dt:e} s, f = {f:e} m"
        );
        // L'état gelé est celui du contact : sur la sphère, à la précision de la localisation.
        let (xs, _) = prop.validated_state(0);
        let on_surface = (norm(xs) - MOON_RADIUS_M).abs();
        assert!(
            on_surface <= 1.0e-8 * MOON_RADIUS_M,
            "|r - R| = {on_surface:e} m"
        );
    }
}

#[test]
fn b1_a_trajectory_that_misses_by_five_percent_of_the_capture_radius_has_no_contact() {
    let speed = 20.0e3;
    let r_cap = capture_radius_m(MOON_GM, MOON_RADIUS_M, speed);
    let (x, v) = inbound(3.0e8, 1.05 * r_cap, speed);
    assert!(analytic_contact_time_s(MOON_GM, x, v, MOON_RADIUS_M).is_none());
    let mut prop = propagator(&[moon_at_origin()], None, &[particle(x, v)], 1);
    prop.advance_validated_to(BLOCK_S).expect("bloc");
    assert!(prop.contacts().is_empty());
}

#[test]
fn b1_first_inward_crossing_finds_a_dip_between_samples_and_returns_the_contact_side() {
    // Parabole d(t) = 1 + 800 ((t / 1e5) - 0,3)^2 sur [0, 1e5] s : creux entre les échantillons 0,25 et 0,3125.
    let d = |t: f64| 1.0 + 800.0 * (t / 1.0e5 - 0.3) * (t / 1.0e5 - 0.3);
    let t = first_inward_crossing(&d, 1.5, 0.0, 1.0e5).expect("contact");
    let analytic = (0.3 - (0.5_f64 / 800.0).sqrt()) * 1.0e5;
    assert!(d(t) <= 1.5, "côté contact");
    // Critère d'EF-24 : |Δt| <= 1e-6 s ou |f| <= 1e-9 R.
    assert!(
        (t - analytic).abs() <= CONTACT_TIME_TOLERANCE_S
            || (d(t) - 1.5).abs() <= CONTACT_DISTANCE_RELATIVE_TOLERANCE * 1.5,
        "t = {t}, attendu {analytic}"
    );
    assert!(first_inward_crossing(&d, 0.9, 0.0, 1.0e5).is_none());
    assert_eq!(first_inward_crossing(&|_| 1.0, 2.0, 5.0, 10.0), Some(5.0));
}

#[test]
fn b12_bisection_terminates_on_the_contact_side_near_9e9_seconds() {
    // t ~ 9e9 s : l'ulp de t vaut 1,9e-6 s > 1e-6 s ; la tolérance en temps ne peut plus être atteinte, la bissection
    // s'arrête quand le milieu égale une borne (validation.md A1 cas 3). Distance linéaire, contact en t* = t0 + 40,3 s.
    let (t0, t_star, radius) = (9.0e9, 9.0e9 + 40.3, 1.0e3);
    let d = |t: f64| radius + 2.0e4 * (t_star - t);
    let t = first_inward_crossing(&d, radius, t0, t0 + 100.0).expect("contact");
    assert!(d(t) <= radius, "côté contact");
    let ulp = f64::from_bits(t.to_bits() + 1) - t;
    assert!(ulp > CONTACT_TIME_TOLERANCE_S);
    assert!(t - t_star <= 2.0 * ulp, "t - t* = {}", t - t_star);
}

// ---------------------------------------------------------------------------------------------------------
// b2

fn sun_with_gm(gm: f64) -> Body {
    Body {
        gm,
        radius_m: SUN_RADIUS_M,
        position_m: [0.0; 3],
    }
}

#[test]
fn b2_radial_fall_into_the_primary_is_a_contact_not_an_error() {
    let r0 = AU_M;
    let mut prop = propagator(
        &[sun_with_gm(GM_SUN_M3_PER_S2)],
        Some(0),
        &[particle([r0, 0.0, 0.0], [0.0; 3])],
        1,
    );
    prop.advance_validated_to(3.0 * BLOCK_S)
        .expect("aucune erreur");
    let contacts = prop.contacts();
    assert_eq!(contacts.len(), 1);
    // Chute libre depuis le repos : t = sqrt(r0^3 / 2 mu) (sqrt(x (1 - x)) + acos(sqrt x)), x = R / r0.
    let x = SUN_RADIUS_M / r0;
    let expected = (r0 * r0 * r0 / (2.0 * GM_SUN_M3_PER_S2)).sqrt()
        * ((x * (1.0 - x)).sqrt() + acos(x.sqrt()));
    let dt = (contacts[0].t_tdb_s - expected).abs();
    println!(
        "b2 chute radiale : t_c = {:.4} s, écart à la chute libre {dt:.3e} s",
        contacts[0].t_tdb_s
    );
    assert!(dt <= 1.0, "écart {dt} s");
    assert_eq!(contacts[0].body, 0);
    let (xs, _) = prop.validated_state(0);
    assert!(
        (norm(xs) - SUN_RADIUS_M).abs() <= 1.0,
        "|r| - R = {}",
        norm(xs) - SUN_RADIUS_M
    );
}

#[test]
fn b2_grazing_crossing_of_the_primary_inside_a_single_32_day_substep_is_detected() {
    // Primaire sans gravité (GM = 0 : la force est nulle, le pas naturel atteint le bloc entier de 32 j) ; à 10 km/s la
    // particule traverse la corde (0,87 R, 6e4 s) à l'intérieur d'un sous-pas de 2,8e6 s, entre deux échantillons.
    let (offset, speed, start) = (0.9 * SUN_RADIUS_M, 1.0e4, -1.0e11);
    let mut prop = propagator(
        &[sun_with_gm(0.0)],
        Some(0),
        &[particle([start, offset, 0.0], [speed, 0.0, 0.0])],
        1,
    );
    prop.advance_validated_to(5.0 * BLOCK_S)
        .expect("aucune erreur");
    assert_eq!(prop.stats().max_substep_s, BLOCK_S, "un sous-pas de 32 j");
    let contacts = prop.contacts();
    assert_eq!(contacts.len(), 1);
    let chord_half = (SUN_RADIUS_M * SUN_RADIUS_M - offset * offset).sqrt();
    let expected = (-start - chord_half) / speed;
    assert!(
        (3.0 * BLOCK_S..4.0 * BLOCK_S).contains(&expected),
        "la corde est dans le 4e bloc, sous-pas de 32 j entier"
    );
    let dt = (contacts[0].t_tdb_s - expected).abs();
    println!(
        "b2 rasant : t_c = {:.6} s, écart {dt:.3e} s",
        contacts[0].t_tdb_s
    );
    // Critère d'EF-24 : |Δt| <= 1e-6 s ou |f| <= 1e-9 R (f = distance au centre moins R à l'instant détecté).
    let t = contacts[0].t_tdb_s;
    let f = ({
        let along = start + speed * t;
        along * along
    } + offset * offset)
        .sqrt()
        - SUN_RADIUS_M;
    println!(
        "b2 rasant : |f| = {:.3e} m (1e-9 R = {:.3e} m)",
        f.abs(),
        1.0e-9 * SUN_RADIUS_M
    );
    assert!(
        dt <= CONTACT_TIME_TOLERANCE_S
            || f.abs() <= CONTACT_DISTANCE_RELATIVE_TOLERANCE * SUN_RADIUS_M,
        "écart {dt} s, f = {f} m"
    );
}

// ---------------------------------------------------------------------------------------------------------
// b3

#[test]
fn b3_particles_created_inside_on_the_surface_or_within_their_own_radius_are_in_contact_at_the_event_time()
 {
    let sun = sun_with_gm(GM_SUN_M3_PER_S2);
    let mut prop = propagator(&[sun], Some(0), &[], 1);
    prop.advance_validated_to(BLOCK_S).expect("bloc");
    let t_e = 0.5 * BLOCK_S;
    let v = [1.0e3, 0.0, 0.0];
    let own_radius = TestMassProps {
        radius_m: 1.0e3,
        gm_m3_per_s2: 0.0,
    };
    let cases = [
        ([0.5 * SUN_RADIUS_M, 0.0, 0.0], TestMassProps::default()),
        ([0.0, SUN_RADIUS_M, 0.0], TestMassProps::default()),
        ([0.0, 0.0, SUN_RADIUS_M + 500.0], own_radius),
    ];
    for (i, (x, props)) in cases.iter().enumerate() {
        let index = prop
            .add_particle_with(t_e, *x, v, *props)
            .expect("aucune erreur");
        assert_eq!(index, i);
    }
    let contacts = prop.contacts();
    assert_eq!(contacts.len(), 3);
    for (i, c) in contacts.iter().enumerate() {
        assert_eq!(
            (c.particle, c.body, c.t_tdb_s.to_bits()),
            (i, 0, t_e.to_bits())
        );
        assert_eq!(bits3(prop.validated_state(i).0), bits3(cases[i].0));
        assert_eq!(prop.particle_props(i), cases[i].1);
    }
    // Le propagateur continue sans erreur ; les particules gelées ne bougent plus.
    prop.advance_validated_to(2.0 * BLOCK_S)
        .expect("bloc suivant");
    assert_eq!(bits3(prop.validated_state(0).0), bits3(cases[0].0));
}

#[test]
fn b3_a_particle_created_inside_a_body_at_the_validated_time_is_flagged_immediately() {
    let mut prop = propagator(&[moon_at_origin()], None, &[], 1);
    prop.advance_validated_to(BLOCK_S).expect("bloc");
    let i = prop
        .add_particle_with(
            BLOCK_S,
            [1.0e5, 0.0, 0.0],
            [0.0; 3],
            TestMassProps::default(),
        )
        .expect("aucune erreur");
    assert_eq!(
        prop.contacts(),
        vec![TestMassContact {
            t_tdb_s: BLOCK_S,
            body: 0,
            particle: i
        }]
    );
}

// ---------------------------------------------------------------------------------------------------------
// b4

fn impact_population() -> Vec<Particle> {
    let speed = 20.0e3;
    let r_cap = capture_radius_m(MOON_GM, MOON_RADIUS_M, speed);
    let mut out = Vec::new();
    for k in 0..12 {
        let fraction = 0.15 * k as f64; // 0 à 1,65 : les huit premières touchent
        let angle = 0.37 * k as f64;
        let (x, v) = inbound(
            2.0e8 + 1.0e7 * k as f64,
            fraction * r_cap,
            speed - 100.0 * k as f64,
        );
        // Rotation autour de x pour varier le plan de la trajectoire.
        let rot = |a: [f64; 3]| {
            [
                a[0],
                a[1] * cos(angle) - a[2] * sin(angle),
                a[1] * sin(angle) + a[2] * cos(angle),
            ]
        };
        out.push(particle(rot(x), rot(v)));
    }
    out
}

#[test]
fn b4_contacts_are_bit_identical_for_1_2_3_6_shards_and_three_validation_cadences() {
    let population = impact_population();
    let mut reference: Option<Outcome> = None;
    for shards in [1, 2, 3, 6] {
        for cadence in 0..3 {
            let mut prop = propagator(&[moon_at_origin()], None, &population, shards);
            match cadence {
                0 => prop.advance_validated_to(4.0 * BLOCK_S).expect("blocs"),
                1 => {
                    for k in 1..=4 {
                        prop.advance_validated_to(k as f64 * BLOCK_S).expect("bloc");
                    }
                }
                _ => {
                    for t in [0.3, 1.7, 1.7, 3.2, 4.0] {
                        prop.advance_validated_to(t * BLOCK_S).expect("tranche");
                    }
                }
            }
            let got = outcome(&prop);
            match &reference {
                None => {
                    assert!(got.0.len() >= 6, "{} contacts", got.0.len());
                    reference = Some(got);
                }
                Some(r) => assert_eq!(&got, r, "{shards} fragment(s), cadence {cadence}"),
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------------------
// b5

#[test]
fn b5_without_a_primary_the_particle_hits_the_remaining_body_and_ignores_a_massless_one() {
    let massless = Body {
        gm: 0.0,
        radius_m: 5.0e6,
        position_m: [-1.0e8, 0.0, 0.0],
    };
    let moon = Body {
        gm: MOON_GM,
        radius_m: MOON_RADIUS_M,
        position_m: [0.0; 3],
    };
    // Trajectoire le long de l'axe x : traverse le centre du corps sans masse (non candidat), puis touche la Lune.
    let (x, v) = inbound(3.0e8, 0.0, 20.0e3);
    let mut prop = propagator(&[massless, moon], None, &[particle(x, v)], 1);
    prop.advance_validated_to(BLOCK_S).expect("bloc");
    let contacts = prop.contacts();
    assert_eq!(contacts.len(), 1);
    assert_eq!(contacts[0].body, 1);
    let expected = analytic_contact_time_s(MOON_GM, x, v, MOON_RADIUS_M).expect("contact");
    assert!(
        (contacts[0].t_tdb_s - expected).abs() <= 1.0e-3,
        "{}",
        contacts[0].t_tdb_s - expected
    );
}

// ---------------------------------------------------------------------------------------------------------
// b6

fn two_bodies_polynomial(
    t0: f64,
    dt: f64,
    second_position: [f64; 3],
    second_velocity: [f64; 3],
) -> StepPolynomial {
    let mut p = StepPolynomial::zeroed(6);
    p.t0_tdb_s = t0;
    p.dt_s = dt;
    p.t1_tdb_s = t0 + dt;
    p.position_m[3..6].copy_from_slice(&second_position);
    p.velocity_m_per_s[3..6].copy_from_slice(&second_velocity);
    p
}

const T0: f64 = 1.0e9;

#[test]
fn b6_head_on_and_grazing_massive_pairs_are_detected_with_the_b1_precision() {
    let (gm, radii) = ([1.0e10, 1.0e10], [1.0e6, 1.0e6]);
    let head_on = two_bodies_polynomial(T0, 1.0e5, [1.0e9, 0.0, 0.0], [-2.0e4, 0.0, 0.0]);
    let c = earliest_contact(&head_on, &gm, &radii).expect("frontal");
    assert_eq!((c.a, c.b), (0, 1));
    assert!(
        (c.t_tdb_s - (T0 + (1.0e9 - 2.0e6) / 2.0e4)).abs() <= 1.0e-6,
        "{}",
        c.t_tdb_s
    );
    // Rasant : b = 1,5e6 < R_i + R_j = 2e6, la corde est plus étroite qu'un intervalle d'échantillonnage.
    let grazing = two_bodies_polynomial(T0, 1.0e5, [1.0e9, 1.5e6, 0.0], [-2.0e4, 0.0, 0.0]);
    let c = earliest_contact(&grazing, &gm, &radii).expect("rasant");
    let expected = T0 + (1.0e9 - (4.0e12_f64 - 2.25e12).sqrt()) / 2.0e4;
    assert!(
        (c.t_tdb_s - expected).abs() <= 1.0e-6,
        "{}",
        c.t_tdb_s - expected
    );
    let miss = two_bodies_polynomial(T0, 1.0e5, [1.0e9, 2.5e6, 0.0], [-2.0e4, 0.0, 0.0]);
    assert!(earliest_contact(&miss, &gm, &radii).is_none());
    let overlapping = two_bodies_polynomial(T0, 1.0e5, [1.5e6, 0.0, 0.0], [0.0; 3]);
    assert_eq!(
        earliest_contact(&overlapping, &gm, &radii).map(|c| c.t_tdb_s),
        Some(T0)
    );
}

#[test]
fn b6_the_earliest_of_several_contacts_wins() {
    let mut p = StepPolynomial::zeroed(9);
    p.t0_tdb_s = T0;
    p.dt_s = 1.0e5;
    p.t1_tdb_s = T0 + 1.0e5;
    // Corps 0 immobile ; corps 1 à 1e9 m (contact à ~49 900 s) ; corps 2 à 4e8 m, même vitesse (contact plus tôt).
    p.position_m[3] = 1.0e9;
    p.position_m[6] = 4.0e8;
    p.velocity_m_per_s[3] = -2.0e4;
    p.velocity_m_per_s[6] = -2.0e4;
    let c = earliest_contact(&p, &[1.0e10; 3], &[1.0e6; 3]).expect("contact");
    assert_eq!((c.a, c.b), (0, 2));
    assert!((c.t_tdb_s - (T0 + (4.0e8 - 2.0e6) / 2.0e4)).abs() <= 1.0e-6);
}

fn at(x: f64, y: f64, radius_m: f64) -> BodyState {
    BodyState {
        position_m: [x, y, 0.0],
        velocity_m_per_s: [0.0; 3],
        gm_m3_per_s2: 1.0,
        radius_m,
    }
}

#[test]
fn b6_overlapping_pairs_is_exact_at_the_touching_boundary() {
    // 3-4-5 : (0, 0, R 3) et (3, 4, R 2) se touchent exactement ; (100, 0, R 1) est loin ; (0, 5, R 2.5) recouvre le 0.
    let bodies = [
        at(0.0, 0.0, 3.0),
        at(3.0, 4.0, 2.0),
        at(100.0, 0.0, 1.0),
        at(0.0, 5.0, 2.5),
    ];
    assert_eq!(overlapping_pairs(&bodies), vec![(0, 1), (0, 3), (1, 3)]);
    let apart = [at(0.0, 0.0, 3.0), at(3.0, 4.0, 1.999_999_999)];
    assert!(overlapping_pairs(&apart).is_empty());
}

// ---------------------------------------------------------------------------------------------------------
// b7

fn flat(points: &[[f64; 3]]) -> Vec<f64> {
    points.iter().flatten().copied().collect()
}

#[test]
fn b7_massive_encounter_limit_is_half_the_remaining_gap_over_the_closing_speed_with_a_1_ms_floor() {
    let (gm, radii) = ([1.0e12, 1.0e12], [1.0e6, 1.0e6]);
    let x = flat(&[[0.0; 3], [1.0e9, 0.0, 0.0]]);
    let v = flat(&[[0.0; 3], [-1.0e3, 0.0, 0.0]]);
    // (1e9 - 2e6) / 1e3 s de rapprochement, moitié : 499 000 s.
    assert_eq!(massive_encounter_limit_s(&x, &v, &gm, &radii), 499_000.0);
    // Écart de 1 m : 0,5 ms < 1 ms.
    let close = flat(&[[0.0; 3], [2_000_001.0, 0.0, 0.0]]);
    assert_eq!(
        massive_encounter_limit_s(&close, &v, &gm, &radii),
        MASSIVE_ENCOUNTER_DT_MIN_S
    );
    // Recul, ou paramètre d'impact au-delà de 2 R_cap : pas de limite.
    let receding = flat(&[[0.0; 3], [1.0e3, 0.0, 0.0]]);
    assert_eq!(
        massive_encounter_limit_s(&x, &receding, &gm, &radii),
        f64::INFINITY
    );
    let wide = flat(&[[0.0; 3], [1.0e9, 1.0e8, 0.0]]);
    assert_eq!(
        massive_encounter_limit_s(&wide, &v, &gm, &radii),
        f64::INFINITY
    );
}

#[test]
fn b7_gravitational_focusing_widens_the_candidate_window() {
    // 100 m/s : R_cap = R sqrt(1 + 2 mu / (R v^2)) = 2e6 sqrt(201) ~ 2,8e7 ; b = 4e7 < 2 R_cap = 5,7e7 mais > 2 R.
    let (gm, radii) = ([1.0e12, 1.0e12], [1.0e6, 1.0e6]);
    let x = flat(&[[0.0; 3], [1.0e9, 4.0e7, 0.0]]);
    let v = flat(&[[0.0; 3], [-100.0, 0.0, 0.0]]);
    let d = (1.0e9_f64 * 1.0e9 + 4.0e7 * 4.0e7).sqrt();
    let expected = 0.5 * (d - 2.0e6) / 100.0;
    let got = massive_encounter_limit_s(&x, &v, &gm, &radii);
    assert!(
        (got - expected).abs() <= 1.0e-12 * expected,
        "{got} contre {expected}"
    );
    // Sans focalisation (GM nuls), le même cas est hors fenêtre.
    assert_eq!(
        massive_encounter_limit_s(&x, &v, &[0.0, 0.0], &radii),
        f64::INFINITY
    );
}

#[test]
fn b7_the_smallest_limit_over_all_pairs_is_returned() {
    let (gm, radii) = ([1.0e12; 3], [1.0e6; 3]);
    let x = flat(&[[0.0; 3], [1.0e9, 0.0, 0.0], [4.0e8, 0.0, 0.0]]);
    let v = flat(&[[0.0; 3], [-1.0e3, 0.0, 0.0], [-1.0e3, 0.0, 0.0]]);
    assert_eq!(
        massive_encounter_limit_s(&x, &v, &gm, &radii),
        0.5 * (4.0e8 - 2.0e6) / 1.0e3
    );
}

// ---------------------------------------------------------------------------------------------------------

// ---------------------------------------------------------------------------------------------------------
// B1 (revue) : minimum de distance près d'une extrémité du pas

#[test]
fn b1r_a_distance_minimum_near_either_end_of_the_interval_is_found() {
    // d(t) = 1000 |t - t_m|, R = 1 : la distance s'annule en t_m, le contact commence en t_m - 1e-3.
    for t_m in [0.97, 0.99, 0.995, 0.03, 0.01, 0.0, 1.0] {
        let d = |t: f64| 1000.0 * (t - t_m).abs();
        let t = first_inward_crossing(&d, 1.0, 0.0, 1.0)
            .unwrap_or_else(|| panic!("t_m = {t_m} : contact manqué"));
        assert!(d(t) <= 1.0, "t_m = {t_m} : côté contact");
        assert!(
            t >= (t_m - 1.0e-3 - 1.0e-6).max(0.0),
            "t_m = {t_m} : t = {t}"
        );
    }
}

#[test]
fn b1r_a_dip_narrower_than_a_sampling_interval_is_seen_when_the_distance_is_unimodal() {
    // Creux de largeur 2e-4 (un seizième de pas = 0,0625) placé entre deux échantillons sans minimum d'échantillon.
    for t_m in [0.0311, 0.5003, 0.9689] {
        let d = |t: f64| 5000.0 * (t - t_m).abs();
        assert!(
            first_inward_crossing(&d, 1.0, 0.0, 1.0).is_some(),
            "t_m = {t_m}"
        );
    }
}

#[test]
fn b1r_the_primary_chord_in_the_last_or_first_thirty_second_of_a_substep_is_detected() {
    // Même géométrie que b2 (primaire GM = 0, sous-pas de 32 j), corde centrée à 98,5 % puis 1,5 % du 4e bloc.
    let (offset, speed) = (0.9 * SUN_RADIUS_M, 1.0e4);
    for fraction in [0.985, 0.015] {
        let t_center = (3.0 + fraction) * BLOCK_S;
        let start = -speed * t_center;
        let mut prop = propagator(
            &[sun_with_gm(0.0)],
            Some(0),
            &[particle([start, offset, 0.0], [speed, 0.0, 0.0])],
            1,
        );
        prop.advance_validated_to(5.0 * BLOCK_S)
            .expect("aucune erreur");
        assert_eq!(prop.stats().max_substep_s, BLOCK_S);
        let contacts = prop.contacts();
        assert_eq!(contacts.len(), 1, "fraction {fraction}");
        let chord_half = (SUN_RADIUS_M * SUN_RADIUS_M - offset * offset).sqrt();
        let expected = t_center - chord_half / speed;
        assert!(
            (contacts[0].t_tdb_s - expected).abs() <= 1.0e-3,
            "fraction {fraction}"
        );
    }
}

#[test]
fn b1r_a_massive_pair_whose_closest_approach_is_near_either_end_of_the_step_is_detected() {
    let (gm, radii) = ([1.0e10, 1.0e10], [1.0e6, 1.0e6]);
    // Vitesse 2e4 m/s, pas de 1e5 s ; approche minimale (b = 1,5e6 < 2e6) à 99 % puis 1 % du pas.
    for fraction in [0.99, 0.995, 0.01, 0.003] {
        let x0 = 2.0e4 * fraction * 1.0e5;
        let p = two_bodies_polynomial(T0, 1.0e5, [x0, 1.5e6, 0.0], [-2.0e4, 0.0, 0.0]);
        let c = earliest_contact(&p, &gm, &radii)
            .unwrap_or_else(|| panic!("fraction {fraction} : contact manqué"));
        let expected = T0 + fraction * 1.0e5 - (4.0e12_f64 - 2.25e12).sqrt() / 2.0e4;
        assert!(
            (c.t_tdb_s - expected).abs() <= 1.0e-6_f64.max(1.0e-3),
            "fraction {fraction}"
        );
    }
}
