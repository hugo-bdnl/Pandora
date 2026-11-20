//! D94, ADR-0028 étape 4 : l'hôte publie la vue de publication, la présentation la lit sans le verrou du monde.
//!
//! | Test | Invariant |
//! |---|---|
//! | `the_presenter_reads_the_published_view_and_never_falls_back_to_the_stale_image` | à 128 j/s, toutes les images sont à l'instant voulu et l'instant affiché ne recule jamais |
//! | `a_created_object_is_visible_in_the_next_view_and_the_view_matches_the_world` | un événement appliqué est visible dans la vue suivante, égale au monde |
//! | `a_rewind_and_a_jump_publish_their_view_before_the_lock_is_released` | retour arrière et saut : la vue suivante est celle du monde d'après |
//! | `a_jump_notice_never_precedes_the_view_and_the_clock_it_describes` | la notice de saut confirmé arrive après la vue et l'horloge : l'image demandée à l'instant du saut est exacte dès la notice |
//! | `retired_views_are_freed_by_the_worker` | les vues retirées sont libérées par le `Worker` ; aucune n'est tenue à l'arrêt de la production |
//! | `the_presenter_does_not_wait_for_a_long_operation_under_the_world_lock` | une opération longue sous le verrou ne retient pas `latest_into` |

mod p5a_common;
mod support;

use std::sync::Arc;
use std::time::{Duration, Instant};

use p5a_common::{
    Fixture, anchor_only, default_policy, kind, modify_state, new_world, state_json, t, t0, tm_ids,
};
use pandora_sim::constants::DAY_S;
use pandora_world::World;
use pandora_world::host::{HostCommand, HostHandle, HostNotice, spawn};
use serde_json::json;

/// 128 j par seconde réelle : l'avance de production atteint le plafond de 32 j.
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

fn wait_notice(host: &HostHandle, seen: &mut Vec<HostNotice>, pred: impl Fn(&HostNotice) -> bool) {
    wait_until("notice", || {
        seen.extend(host.notices());
        seen.iter().any(&pred)
    });
}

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

#[test]
fn the_presenter_reads_the_published_view_and_never_falls_back_to_the_stale_image() {
    let fx = Fixture::load();
    let host = start(new_world(&fx, 2, default_policy()));
    host.send(HostCommand::SetWarp(WARP_S_PER_S)).unwrap();
    // Chauffe : la physique prend son avance de 32 j.
    wait_until("avance", || {
        host.time_tdb_s() - host.present_tdb_s().0 >= 20.0 * DAY_S
    });
    let mut frame = support::empty_frame();
    let (mut previous, mut frames, mut inexact) = (f64::NEG_INFINITY, 0_u32, 0_u32);
    let begun = Instant::now();
    while begun.elapsed() < Duration::from_millis(1500) {
        let (wanted, _) = host.present_tdb_s();
        let exact = host.latest_into(wanted, &mut frame);
        frames += 1;
        inexact += u32::from(!exact || frame.t_tdb_s != wanted);
        assert!(
            frame.t_tdb_s >= previous,
            "recul : {} < {previous}",
            frame.t_tdb_s
        );
        previous = frame.t_tdb_s;
        std::thread::sleep(Duration::from_millis(6));
    }
    println!("D94_FRAMES images={frames} inexactes={inexact}");
    assert!(frames > 100);
    assert_eq!(inexact, 0, "images périmées malgré la vue");
    host.stop().unwrap();
}

#[test]
fn a_created_object_is_visible_in_the_next_view_and_the_view_matches_the_world() {
    let fx = Fixture::load();
    let events = || {
        [
            (
                kind("fake-add"),
                t(10.0),
                json!({ "state": state_json(0.0) }),
            ),
            (kind("remove-body"), t(15.0), json!({ "object": 0 })),
        ]
    };
    let mut reference = new_world(&fx, 2, default_policy());
    let tm = tm_ids(&reference);
    let mut payloads = Vec::new();
    for (k, epoch, mut payload) in events() {
        if k.0 == "remove-body" {
            payload = json!({ "object": tm[1].0 });
        }
        payloads.push((k.clone(), epoch, payload.clone()));
        reference.submit(k, epoch, payload).unwrap();
    }
    let host = start(new_world(&fx, 2, default_policy()));
    // Événements dans le futur du monde : ajout au journal seul, appliqués par la production.
    for (k, epoch, payload) in payloads {
        host.send(HostCommand::Submit {
            kind: k,
            epoch_tdb_s: epoch,
            payload,
        })
        .unwrap();
    }
    host.send(HostCommand::SetWarp(WARP_S_PER_S)).unwrap();
    wait_until("présent après les événements", || {
        host.present_tdb_s().0 >= t(20.0)
    });
    settled_pause(&host);
    let present = host.present_tdb_s().0;
    assert!(
        present > t(16.0),
        "la date présentée dépasse les deux événements"
    );
    // L'objet créé est dans l'image présentée, le retiré n'y est plus.
    let mut frame = support::empty_frame();
    assert!(host.latest_into(present, &mut frame));
    assert_eq!(frame.test_mass_positions.len(), 18, "+1 créée, -1 retirée");
    assert!(host.state_of(tm[1], present).is_none());
    // La vue de l'hôte égale, bit à bit, le monde de référence mené directement au même instant.
    reference.advance_to(host.time_tdb_s()).unwrap();
    let mut expected = support::empty_frame();
    reference.publish(present, &mut expected).unwrap();
    assert_eq!(frame, expected);
    assert_eq!(host.objects().len(), reference.objects().len());
    assert_eq!(host.state_hash(), reference.state_hash());
    host.stop().unwrap();
}

#[test]
fn a_rewind_and_a_jump_publish_their_view_before_the_lock_is_released() {
    let fx = Fixture::load();
    let host = start(new_world(&fx, 2, default_policy()));
    host.send(HostCommand::SetWarp(WARP_S_PER_S)).unwrap();
    wait_until("avance", || host.time_tdb_s() >= t(70.0));
    settled_pause(&host);
    let mut seen = Vec::new();
    host.notices();
    let mut frame = support::empty_frame();
    // Retour arrière.
    let target = t(20.0);
    host.send(HostCommand::Rewind(target)).unwrap();
    wait_notice(
        &host,
        &mut seen,
        |n| matches!(n, HostNotice::Progress { replay_fraction } if *replay_fraction == 1.0),
    );
    assert!(
        host.latest_into(target, &mut frame),
        "instant du retour arrière lisible"
    );
    assert_eq!(frame.t_tdb_s, target);
    assert!(host.time_tdb_s() <= target + 33.0 * DAY_S);
    // La vue ne montre pas le monde d'avant le retour arrière : aucun instant au-delà du monde actuel.
    let world_now = host.time_tdb_s();
    assert!(!host.latest_into(world_now + 5.0 * DAY_S, &mut frame));
    assert_eq!(
        frame.t_tdb_s, world_now,
        "repli sur l'instant du monde de la vue"
    );
    // Saut de date (nouvelle ancre).
    let jump = t(500.0);
    seen.clear();
    host.send(HostCommand::JumpConfirmed(jump)).unwrap();
    wait_until("saut", || {
        seen.extend(host.notices());
        host.earliest_tdb_s() == jump
    });
    assert!(
        host.latest_into(jump, &mut frame),
        "instant du saut lisible"
    );
    assert_eq!(frame.t_tdb_s, jump);
    assert!(t0() < jump);
    host.stop().unwrap();
}

#[test]
fn a_jump_notice_never_precedes_the_view_and_the_clock_it_describes() {
    let fx = Fixture::load();
    let mut w = new_world(&fx, 2, default_policy());
    let tm = tm_ids(&w);
    w.submit(kind("modify-body"), t(0.5), modify_state(tm[0], 0.0))
        .unwrap();
    w.advance_to(t(1.0)).unwrap();
    let host = start(w);
    settled_pause(&host);
    let target = t(300.0);
    host.send(HostCommand::JumpConfirmed(target)).unwrap();
    let mut seen = Vec::new();
    wait_notice(&host, &mut seen, |n| matches!(n, HostNotice::Notice { .. }));
    // Dès la notice : la vue, l'horloge et la borne basse sont celles du saut (pas d'attente supplémentaire).
    let mut frame = support::empty_frame();
    assert!(host.latest_into(target, &mut frame), "vue du saut publiée");
    assert_eq!(frame.t_tdb_s, target);
    assert_eq!(host.earliest_tdb_s(), target);
    assert_eq!(host.present_tdb_s().0, target, "horloge déjà au saut");
    host.stop().unwrap();
}

#[test]
fn retired_views_are_freed_by_the_worker() {
    let fx = Fixture::load();
    let host = start(new_world(&fx, 2, default_policy()));
    host.send(HostCommand::SetWarp(WARP_S_PER_S)).unwrap();
    let mut frame = support::empty_frame();
    let begun = Instant::now();
    // La présentation lit (et tient donc des vues un court instant) pendant que le monde produit.
    while begun.elapsed() < Duration::from_millis(1200) {
        let (wanted, _) = host.present_tdb_s();
        host.latest_into(wanted, &mut frame);
        std::thread::sleep(Duration::from_millis(3));
    }
    settled_pause(&host);
    // La production est arrêtée et la présentation ne tient plus rien : le `Worker` a tout libéré.
    wait_until("vues retirées libérées", || {
        host.view_diagnostics().retired_now == 0
    });
    let d = host.view_diagnostics();
    println!("D94_VIEWS {d:?}");
    assert!(d.retired_peak <= 3, "{d:?}");
    assert!(d.view_bytes > 0 && d.view_shared_bytes > 0, "{d:?}");
    host.stop().unwrap();
}

#[test]
fn the_presenter_does_not_wait_for_a_long_operation_under_the_world_lock() {
    // Un `Cancel` rejoue dix ans depuis l'ancre, sous le verrou du monde, pendant plusieurs secondes.
    let fx = Fixture::load();
    let mut world = new_world(&fx, 2, anchor_only());
    let tm = tm_ids(&world);
    let id = world
        .submit(kind("modify-body"), t(1.0), modify_state(tm[0], 0.0))
        .unwrap();
    world.advance_to(t(3_650.0)).unwrap();
    let host = start(world);
    host.send(HostCommand::Pause(true)).unwrap();
    host.send(HostCommand::Cancel(id)).unwrap();
    let mut frame = support::empty_frame();
    let (mut seen, mut calls, mut worst) = (Vec::new(), 0_u32, Duration::ZERO);
    let begun = Instant::now();
    let mut replaying = false;
    loop {
        assert!(begun.elapsed() < TIMEOUT, "rejeu sans fin : {seen:?}");
        seen.extend(host.notices());
        if seen.iter().any(
            |n| matches!(n, HostNotice::Progress { replay_fraction } if *replay_fraction == 1.0),
        ) {
            break;
        }
        replaying |= seen.iter().any(
            |n| matches!(n, HostNotice::Progress { replay_fraction } if *replay_fraction == 0.0),
        );
        if replaying {
            let (wanted, _) = host.present_tdb_s();
            let started = Instant::now();
            // La date présentée (T0) est hors des polynômes retenus d'un monde avancé de dix ans : l'image est celle de
            // l'instant de la vue, qui ne change pas pendant le rejeu (le monde est tenu, la vue d'avant reste lue).
            host.latest_into(wanted, &mut frame);
            worst = worst.max(started.elapsed());
            assert_eq!(frame.t_tdb_s, t(3_650.0), "la vue d'avant le rejeu");
            let _ = host.state_of(tm[0], wanted);
            let _ = host.objects();
            calls += 1;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    println!(
        "D94_LOCK appels={calls} pire_ms={:.3}",
        worst.as_secs_f64() * 1000.0
    );
    assert!(
        calls >= 5,
        "trop peu de lectures pendant le rejeu : {calls}"
    );
    // Jamais l'attente de `PRESENTER_PATIENCE` (4 ms) ni celle du rejeu (secondes).
    assert!(worst < Duration::from_millis(100), "{worst:?}");
    host.stop().unwrap();
}
