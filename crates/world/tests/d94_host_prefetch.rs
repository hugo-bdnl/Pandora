//! D94, ADR-0028 amendement 1 (option 4a, D95) étape B : `request_frame` / `take_frame` et le fil `pandora-sampler`.
//!
//! | Test | Invariant |
//! |---|---|
//! | `take_without_a_request_samples_synchronously_like_latest_into` | sans demande : image de `latest_into`, `late` vrai |
//! | `a_taken_frame_has_the_bits_of_latest_into_for_the_same_view_and_instant` | mêmes bits que `latest_into`, instant et `clamped` de la demande |
//! | `an_identical_request_is_not_recomputed_and_keeps_the_frame` | même instant, même vue : aucun calcul, image inchangée ; autre instant : un calcul |
//! | `a_foreign_buffer_after_an_identical_request_is_resampled_not_left_stale` | l'appelant qui change de tampon reçoit tout de même la bonne image |
//! | `the_latest_request_wins_and_a_prompt_take_is_not_late` | une demande remplace la précédente ; image prête : `late` faux |
//! | `a_jump_and_a_pause_are_visible_in_the_next_requested_frame` | saut et pause visibles à la demande suivante |
//! | `stopping_with_a_request_in_flight_joins_and_takes_still_work` | arrêt propre avec demande en cours ; `take_frame` ensuite en synchrone |
//! | `buffers_are_swapped_without_per_frame_allocation` | au plus 3 tampons en circulation, capacités stables |

mod p5a_common;
mod support;

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

use p5a_common::{Fixture, default_policy, new_world, t};
use pandora_sim::constants::DAY_S;
use pandora_world::host::{HostCommand, HostHandle, spawn};
use pandora_world::{FrameState, World};

const WARP_S_PER_S: f64 = 128.0 * DAY_S;
const TIMEOUT: Duration = Duration::from_secs(60);

fn start(world: World) -> HostHandle {
    let fx = Fixture::load();
    spawn(world, fx.root, Arc::new(fx.ds)).expect("hôte")
}

fn wait_until(what: &str, mut pred: impl FnMut() -> bool) {
    let begun = Instant::now();
    while !pred() {
        assert!(begun.elapsed() < TIMEOUT, "{what} : délai dépassé");
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Pause et attente que l'horloge et le monde ne bougent plus : la vue publiée est alors stable.
fn settled_pause(host: &HostHandle) {
    host.send(HostCommand::Pause(true)).unwrap();
    let mut last = (f64::NAN, f64::NAN);
    loop {
        std::thread::sleep(Duration::from_millis(40));
        let now = (host.present_tdb_s().0, host.time_tdb_s());
        if now == last {
            return;
        }
        last = now;
    }
}

/// Hôte en pause, monde en avance sur l'horloge : vue stable, instants lisibles.
fn paused_host() -> HostHandle {
    let fx = Fixture::load();
    let host = start(new_world(&fx, 2, default_policy()));
    host.send(HostCommand::SetWarp(WARP_S_PER_S)).unwrap();
    // Date présentée au moins 10 j après T0 : les instants jusqu'à 8 j avant elle sont lisibles.
    wait_until("avance", || {
        host.present_tdb_s().0 >= t(10.0)
            && host.time_tdb_s() - host.present_tdb_s().0 >= 10.0 * DAY_S
    });
    settled_pause(&host);
    host
}

#[test]
fn take_without_a_request_samples_synchronously_like_latest_into() {
    let host = paused_host();
    let mut reference = support::empty_frame();
    let mut taken = support::empty_frame();
    let (wanted, _) = host.present_tdb_s();
    assert!(host.latest_into(wanted, &mut reference));
    let info = host.take_frame(&mut taken);
    assert!(info.exact && info.late);
    assert_eq!(info.wanted_tdb_s, wanted);
    assert_eq!(taken, reference);
    host.stop().unwrap();
}

#[test]
fn a_taken_frame_has_the_bits_of_latest_into_for_the_same_view_and_instant() {
    let host = paused_host();
    let (present, _) = host.present_tdb_s();
    let mut taken = support::empty_frame();
    let mut reference = support::empty_frame();
    let mut exact_seen = 0;
    for (days, clamped) in [(0.0, false), (-1.0, true), (-3.0, false), (-7.5, false)] {
        let wanted = present + days * DAY_S;
        host.request_frame(wanted, clamped);
        let info = host.take_frame(&mut taken);
        let reference_exact = host.latest_into(wanted, &mut reference);
        assert_eq!((info.wanted_tdb_s, info.clamped), (wanted, clamped));
        assert_eq!(info.exact, reference_exact, "{days} j");
        assert_eq!(taken.t_tdb_s == wanted, info.exact);
        assert_eq!(taken, reference, "images différentes à {days} j");
        exact_seen += usize::from(info.exact);
    }
    assert!(exact_seen >= 2, "le banc doit couvrir des instants exacts");
    // Un instant futur au monde : même repli (instant du monde), `exact` faux, mêmes bits.
    let beyond = host.time_tdb_s() + 40.0 * DAY_S;
    host.request_frame(beyond, false);
    let info = host.take_frame(&mut taken);
    assert!(!host.latest_into(beyond, &mut reference));
    assert!(!info.exact);
    assert_eq!(taken, reference);
    assert_ne!(taken.t_tdb_s, beyond);
    host.stop().unwrap();
}

#[test]
fn an_identical_request_is_not_recomputed_and_keeps_the_frame() {
    let host = paused_host();
    let (present, _) = host.present_tdb_s();
    let mut taken = support::empty_frame();
    host.request_frame(present, false);
    assert!(host.take_frame(&mut taken).exact);
    let first = taken.clone();
    let computed = host.sampler_computations();
    for _ in 0..5 {
        host.request_frame(present, false);
        let info = host.take_frame(&mut taken);
        assert!(info.exact);
        assert_eq!(info.wanted_tdb_s, present);
        assert_eq!(taken, first);
    }
    assert_eq!(host.sampler_computations(), computed, "recalculée");
    // Un autre instant est calculé ; revenir au premier aussi (l'appelant ne tient plus le premier).
    host.request_frame(present - DAY_S, false);
    host.take_frame(&mut taken);
    assert_eq!(host.sampler_computations(), computed + 1);
    assert_ne!(taken, first);
    host.request_frame(present, false);
    host.take_frame(&mut taken);
    assert_eq!(host.sampler_computations(), computed + 2);
    assert_eq!(taken, first);
    host.stop().unwrap();
}

#[test]
fn a_foreign_buffer_after_an_identical_request_is_resampled_not_left_stale() {
    let host = paused_host();
    let (present, _) = host.present_tdb_s();
    let mut mine = support::empty_frame();
    host.request_frame(present, false);
    host.take_frame(&mut mine);
    let expected = mine.clone();
    // Demande identique, mais l'appelant donne un autre tampon (vide) : il doit recevoir l'image, pas du vide.
    let mut other = support::empty_frame();
    host.request_frame(present, false);
    let info = host.take_frame(&mut other);
    assert!(info.exact && info.late, "repli synchrone");
    assert_eq!(other, expected);
    host.stop().unwrap();
}

#[test]
fn the_latest_request_wins_and_a_prompt_take_is_not_late() {
    let host = paused_host();
    let (present, _) = host.present_tdb_s();
    let mut taken = support::empty_frame();
    host.request_frame(present - 5.0 * DAY_S, false);
    host.request_frame(present - 2.0 * DAY_S, true);
    // Laisse au fil le temps de finir (monde de test : quelques dizaines de µs ; marge large).
    std::thread::sleep(Duration::from_millis(200));
    let info = host.take_frame(&mut taken);
    assert_eq!(info.wanted_tdb_s, present - 2.0 * DAY_S);
    assert!(info.clamped && info.exact && !info.late);
    assert_eq!(taken.t_tdb_s, present - 2.0 * DAY_S);
    host.stop().unwrap();
}

#[test]
fn a_jump_and_a_pause_are_visible_in_the_next_requested_frame() {
    let fx = Fixture::load();
    let host = start(new_world(&fx, 2, default_policy()));
    let mut taken = support::empty_frame();
    let mut reference = support::empty_frame();
    // Une demande non récupérée, puis un saut : la demande suivante lit le monde d'après.
    host.request_frame(host.present_tdb_s().0, false);
    let target = t(200.0);
    host.send(HostCommand::Jump(target)).unwrap();
    wait_until("saut", || (host.present_tdb_s().0 - target).abs() < DAY_S);
    wait_until("monde au saut", || host.time_tdb_s() >= target);
    settled_pause(&host);
    let (present, clamped) = host.present_tdb_s();
    assert!(present >= target);
    host.request_frame(present, clamped);
    let info = host.take_frame(&mut taken);
    assert!(info.exact);
    assert_eq!(taken.t_tdb_s, present);
    assert!(host.latest_into(present, &mut reference));
    assert_eq!(taken, reference);
    // En pause, l'instant demandé ne bouge plus : demandes identiques, images identiques.
    let computed = host.sampler_computations();
    for _ in 0..3 {
        let (again, c) = host.present_tdb_s();
        assert_eq!(again, present);
        host.request_frame(again, c);
        assert!(host.take_frame(&mut taken).exact);
    }
    assert_eq!(host.sampler_computations(), computed);
    assert_eq!(taken, reference);
    host.stop().unwrap();
}

#[test]
fn stopping_with_a_request_in_flight_joins_and_takes_still_work() {
    let fx = Fixture::load();
    let mut host = start(new_world(&fx, 2, default_policy()));
    host.send(HostCommand::SetWarp(WARP_S_PER_S)).unwrap();
    wait_until("avance", || {
        host.time_tdb_s() - host.present_tdb_s().0 >= 10.0 * DAY_S
    });
    for _ in 0..50 {
        host.request_frame(host.present_tdb_s().0, false);
    }
    // Arrêt avec une demande peut-être en cours de calcul : jointure sans blocage, idempotent.
    host.shutdown().expect("arrêt");
    host.shutdown().expect("arrêt répété");
    // Après l'arrêt : demande sans effet, récupération synchrone sur la dernière vue.
    let mut taken = support::empty_frame();
    // La dernière demande a pu finir juste avant l'arrêt : cette image prête est rendue d'abord.
    let _ = host.take_frame(&mut taken);
    host.request_frame(host.present_tdb_s().0, false);
    let info = host.take_frame(&mut taken);
    assert!(info.late);
    assert!(!taken.test_mass_positions.is_empty());
    // Un hôte abandonné avec une demande en cours se joint aussi (`Drop`).
    let host2 = start(new_world(&fx, 2, default_policy()));
    host2.request_frame(host2.present_tdb_s().0, false);
    drop(host2);
}

#[test]
fn buffers_are_swapped_without_per_frame_allocation() {
    let fx = Fixture::load();
    let host = start(new_world(&fx, 2, default_policy()));
    host.send(HostCommand::SetWarp(WARP_S_PER_S)).unwrap();
    wait_until("avance", || {
        host.time_tdb_s() - host.present_tdb_s().0 >= 10.0 * DAY_S
    });
    let mut taken: FrameState = support::empty_frame();
    let mut pointers = BTreeSet::new();
    let mut capacities = BTreeSet::new();
    let (mut previous, mut inexact) = (f64::NEG_INFINITY, 0_u32);
    for frame in 0..300_u32 {
        let (wanted, clamped) = host.present_tdb_s();
        host.request_frame(wanted, clamped);
        std::thread::sleep(Duration::from_millis(2));
        let info = host.take_frame(&mut taken);
        inexact += u32::from(!info.exact || taken.t_tdb_s != info.wanted_tdb_s);
        assert!(taken.t_tdb_s >= previous, "recul");
        previous = taken.t_tdb_s;
        if frame >= 20 {
            pointers.insert(taken.test_mass_positions.as_ptr() as usize);
            capacities.insert(taken.test_mass_positions.capacity());
        }
    }
    assert!(pointers.len() <= 3, "tampons en circulation : {pointers:?}");
    assert_eq!(capacities.len(), 1, "capacités : {capacities:?}");
    assert_eq!(inexact, 0);
    host.stop().unwrap();
}
