//! Lot P5a (correction de revue) : le test `d <= R` du primaire (`encounter_limit_s`, règle 5 de
//! `masses-tests-pas-decouples.md`) ne change aucun bit d'une orbite qui ne touche pas le primaire, et signale en contact toute
//! orbite dont le périhélie `q` est dans le primaire (lot P6b).
//!
//! | Test | Critère |
//! |---|---|
//! | `orbits_that_miss_the_primary_are_bit_identical_with_and_without_the_check` | q/R = 1,5 et 5, trois apohélies, trois périodes : bits égaux à ceux du primaire de rayon nul (test désactivé, `d <= 0` ne se produit jamais) |
//! | `every_periapsis_inside_the_primary_is_a_contact_for_three_speeds` | q/R de 0 à 0,999, trois apohélies (donc trois vitesses de rentrée) : un contact avec le primaire, état gelé sur la sphère (lot P6b : c'était une erreur « dans le primaire » au lot P5a) |
//!
//! Aucune tolérance : égalité de bits, ou erreur.

mod common;
mod p3_harness;

use p3_harness::{Harness, Options, bits};
use pandora_sim::constants::{AU_M, GM_SUN_M3_PER_S2};
use pandora_sim::integrator::{Integrator, step_natural};
use pandora_sim::{BodyState, SimError, State};

const SUN_RADIUS_M: f64 = 6.957e8;
/// Apohélies (m) : trois vitesses de rentrée différentes.
const APHELIA_AU: [f64; 3] = [0.2, 1.0, 3.0];

fn sun_alone(radius_m: f64) -> State {
    State {
        t_tdb_s: 0.0,
        bodies: vec![BodyState {
            position_m: [0.0; 3],
            velocity_m_per_s: [0.0; 3],
            gm_m3_per_s2: GM_SUN_M3_PER_S2,
            radius_m,
        }],
    }
}

/// Départ à l'apohélie `big_q` sur l'axe x, vitesse tangentielle de périhélie `q` (q = 0 : chute radiale).
fn from_aphelion(big_q: f64, q: f64) -> ([f64; 3], [f64; 3]) {
    let v = (2.0 * GM_SUN_M3_PER_S2 * q / (big_q * (big_q + q))).sqrt();
    ([big_q, 0.0, 0.0], [0.0, v, 0.0])
}

fn period_s(big_q: f64, q: f64) -> f64 {
    let a = 0.5 * (big_q + q);
    2.0 * std::f64::consts::PI * (a * a * a / GM_SUN_M3_PER_S2).sqrt()
}

fn harness(radius_m: f64, big_q: f64, q: f64) -> Harness {
    let (x, v) = from_aphelion(big_q, q);
    Harness::new(
        &sun_alone(radius_m),
        &[x],
        &[v],
        &Options {
            solar_1pn: false,
            ..Options::default()
        },
    )
}

/// Comme `Harness::advance`, mais rend l'erreur au lieu de paniquer.
fn try_advance(h: &mut Harness, t_tdb_s: f64) -> Result<(), SimError> {
    let need = h.prop.coverage_needed_tdb_s(t_tdb_s);
    while h.massive.time_tdb_s() < need {
        step_natural(&mut h.massive)?;
        h.prop.push_polynomial(h.massive.step_polynomial())?;
    }
    h.prop.advance_validated_to(t_tdb_s)
}

#[test]
fn orbits_that_miss_the_primary_are_bit_identical_with_and_without_the_check() {
    for aphelion_au in APHELIA_AU {
        for ratio in [1.5, 5.0] {
            let (big_q, q) = (aphelion_au * AU_M, ratio * SUN_RADIUS_M);
            let end = 3.0 * period_s(big_q, q);
            let (mut with, mut without) = (harness(SUN_RADIUS_M, big_q, q), harness(0.0, big_q, q));
            try_advance(&mut with, end).expect("l'orbite ne touche pas le primaire");
            try_advance(&mut without, end).expect("référence sans contrôle");
            let t = with.prop.validated_time_tdb_s();
            assert_eq!(
                bits(&with.sample(t)),
                bits(&without.sample(t)),
                "Q = {aphelion_au} au, q/R = {ratio}"
            );
        }
    }
}

#[test]
fn every_periapsis_inside_the_primary_is_a_contact_for_three_speeds() {
    // Lot P6b : la « surface = erreur » du lot P5a est devenue un contact (règle 5 levée ; EF-24 inclut le primaire).
    for aphelion_au in APHELIA_AU {
        for ratio in [0.0, 0.1, 0.25, 0.5, 0.75, 0.9, 0.99, 0.999] {
            let (big_q, q) = (aphelion_au * AU_M, ratio * SUN_RADIUS_M);
            let mut h = harness(SUN_RADIUS_M, big_q, q);
            let label = format!("Q = {aphelion_au} au, q/R = {ratio}");
            try_advance(&mut h, 1.2 * period_s(big_q, q))
                .unwrap_or_else(|e| panic!("{label} : {e:?}"));
            let contacts = h.prop.contacts();
            assert_eq!(contacts.len(), 1, "{label}");
            assert_eq!(contacts[0].body, 0, "{label}");
            let (x, _) = h.prop.validated_state(0);
            let r = (x[0] * x[0] + x[1] * x[1] + x[2] * x[2]).sqrt();
            assert!(
                (r - SUN_RADIUS_M).abs() <= 1.0e-8 * SUN_RADIUS_M,
                "{label} : |r| - R = {} m",
                r - SUN_RADIUS_M
            );
        }
    }
}
