//! Lot 1d d'E1.2, CA-105 : déterminisme et couplage à sens unique du monde à sous-systèmes (ADR-0029).
//!
//! | Test | Contrôle |
//! |---|---|
//! | `the_d7_hash_is_identical_for_1_2_3_and_6_threads_at_one_year` | hachage D7, 10^4 masses-tests, 1 an |
//! | `the_d7_hash_is_identical_for_1_2_3_and_6_threads_at_100_years` (ignoré) | idem, 100 ans |
//! | `massive_bodies_do_not_depend_on_the_test_masses` | EF-03 : états des 26 corps, avec et sans masses-tests |
//! | `the_global_integration_never_reads_the_subsystems` | sens unique : le global est identique bit à bit si un état de lune change |

mod e12_1d_common;

use e12_1d_common::shifted::world_with_shifted_io;
use e12_1d_common::{IO, JUPITER, T0_TDB_S, hash_hex, position, product_world};
use pandora_sim::constants::DAY_S;

const YEAR_S: f64 = 365.25 * DAY_S;

fn hashes_for_threads(years: f64) -> Vec<(usize, String)> {
    [1_usize, 2, 3, 6]
        .into_iter()
        .map(|threads| {
            let mut world = product_world(true, true, threads);
            world.advance_to(T0_TDB_S + years * YEAR_S).expect("avance");
            (threads, hash_hex(&world))
        })
        .collect()
}

fn assert_all_equal(hashes: &[(usize, String)]) {
    for (threads, hash) in hashes {
        println!("fils {threads} : {hash}");
        assert_eq!(
            hash, &hashes[0].1,
            "{threads} fils : hachage D7 différent de celui d'un fil"
        );
    }
}

#[test]
fn the_d7_hash_is_identical_for_1_2_3_and_6_threads_at_one_year() {
    assert_all_equal(&hashes_for_threads(1.0));
}

#[test]
#[ignore = "100 ans, quatre mondes : profil release (nextest --release --run-ignored ignored-only)"]
fn the_d7_hash_is_identical_for_1_2_3_and_6_threads_at_100_years() {
    assert_all_equal(&hashes_for_threads(100.0));
}

#[test]
fn massive_bodies_do_not_depend_on_the_test_masses() {
    let t = T0_TDB_S + 0.5 * YEAR_S;
    let mut with = product_world(true, true, 2);
    let mut without = product_world(true, false, 2);
    with.advance_to(t).expect("avance avec masses-tests");
    without.advance_to(t).expect("avance sans masse-test");
    let ids: Vec<_> = without.objects().iter().map(|o| o.id).collect();
    assert_eq!(ids.len(), 26);
    for id in ids {
        let (a, b) = (position(&with, id, t), position(&without, id, t));
        assert_eq!(
            a.map(f64::to_bits),
            b.map(f64::to_bits),
            "objet {} : position différente avec et sans masses-tests (EF-03)",
            id.0
        );
    }
}

#[test]
fn the_global_integration_never_reads_the_subsystems() {
    let t = T0_TDB_S + 0.5 * YEAR_S;
    let mut reference = world_with_shifted_io(0.0, 1);
    let mut shifted = world_with_shifted_io(1.0e5, 1);
    reference.advance_to(t).expect("avance");
    shifted.advance_to(t).expect("avance");
    let mut global = 0;
    for o in reference.objects().iter() {
        let (a, b) = (position(&reference, o.id, t), position(&shifted, o.id, t));
        // Les membres du système de Jupiter (planète comprise) bougent ; tout ce qui n'en est pas membre est identique.
        let jovian = o.id == JUPITER || (14..=17).contains(&o.id.0);
        if jovian {
            continue;
        }
        global += 1;
        assert_eq!(
            a.map(f64::to_bits),
            b.map(f64::to_bits),
            "objet {} : le global a lu un sous-système",
            o.id.0
        );
    }
    assert!(global >= 14, "{global} corps du global contrôlés");
    assert_ne!(
        position(&reference, IO, t).map(f64::to_bits),
        position(&shifted, IO, t).map(f64::to_bits),
        "le décalage d'Io doit changer Io"
    );
}
