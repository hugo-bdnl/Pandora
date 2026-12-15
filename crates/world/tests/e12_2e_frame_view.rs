//! Lot 2e d'E1.2 (revue m1) : `HostHandle::frame_view` rend la vue sur laquelle l'image tenue a été échantillonnée, portée en
//! `Arc` avec l'image (jamais un `Weak::upgrade` : une vue retirée ne gagne aucun compte, invariant de `Worker::free_retired`).
//!
//! | Test | Invariant |
//! |---|---|
//! | `the_frame_view_stays_the_one_of_the_held_image_after_the_world_is_replaced` | un saut publie une autre vue ; l'image tenue garde SA vue ; la suivante prend la nouvelle |
//! | `the_synchronous_path_reports_the_view_it_used` | `take_frame` sans demande : la vue du repli synchrone |
//! | `holding_the_frame_view_retains_at_most_one_extra_view` | la rétention reste bornée et tout est libéré par le fil de simulation |

mod p5a_common;
mod support;

use std::sync::Arc;
use std::time::{Duration, Instant};

use p5a_common::{Fixture, default_policy, new_world, t};
use pandora_sim::constants::DAY_S;
use pandora_world::host::{HostCommand, HostHandle, spawn};

const TIMEOUT: Duration = Duration::from_secs(60);

fn start() -> HostHandle {
    let fx = Fixture::load();
    let world = new_world(&fx, 2, default_policy());
    spawn(world, fx.root, Arc::new(fx.ds)).expect("hôte")
}

fn wait_until(what: &str, mut pred: impl FnMut() -> bool) {
    let begun = Instant::now();
    while !pred() {
        assert!(begun.elapsed() < TIMEOUT, "{what} : délai dépassé");
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn pause(host: &HostHandle) {
    host.send(HostCommand::Pause(true)).unwrap();
    wait_until("pause", || host.clock().is_paused());
    std::thread::sleep(Duration::from_millis(100));
}

#[test]
fn the_frame_view_stays_the_one_of_the_held_image_after_the_world_is_replaced() {
    let host = start();
    pause(&host);
    let mut frame = support::empty_frame();
    let (now, clamped) = host.present_tdb_s();
    host.request_frame(now, clamped);
    host.take_frame(&mut frame);
    let first = host.frame_view().expect("vue de l'image");
    // Un saut remplace la vue publiée ; aucune demande : l'image tenue est inchangée, sa vue aussi.
    let target = t(300.0);
    host.send(HostCommand::JumpConfirmed(target)).unwrap();
    wait_until("saut publié", || host.earliest_tdb_s() == target);
    assert!(
        Arc::ptr_eq(&first, &host.frame_view().expect("vue")),
        "la vue de l'image tenue ne change pas avec le monde"
    );
    // Image suivante : la vue du nouveau monde.
    host.request_frame(target, false);
    host.take_frame(&mut frame);
    assert_eq!(frame.t_tdb_s, target);
    let second = host.frame_view().expect("vue");
    assert!(!Arc::ptr_eq(&first, &second), "autre vue après le saut");
    assert!(second.time_tdb_s() >= target);
    host.stop().unwrap();
}

#[test]
fn the_synchronous_path_reports_the_view_it_used() {
    let host = start();
    pause(&host);
    let mut frame = support::empty_frame();
    assert!(host.frame_view().is_none(), "aucune image remise");
    let info = host.take_frame(&mut frame); // sans demande : repli synchrone
    assert!(info.late);
    let view = host.frame_view().expect("vue du repli synchrone");
    assert!(
        view.time_tdb_s() >= frame.t_tdb_s,
        "la vue contient l'instant de l'image"
    );
    host.stop().unwrap();
}

#[test]
fn holding_the_frame_view_retains_at_most_one_extra_view() {
    let host = start();
    host.send(HostCommand::SetWarp(128.0 * DAY_S)).unwrap();
    let mut frame = support::empty_frame();
    let begun = Instant::now();
    while begun.elapsed() < Duration::from_millis(1200) {
        let (wanted, clamped) = host.present_tdb_s();
        host.request_frame(wanted, clamped);
        host.take_frame(&mut frame);
        let _held = host.frame_view();
        std::thread::sleep(Duration::from_millis(3));
    }
    pause(&host);
    // Production arrêtée : seule la vue de l'image tenue peut rester retirée ; le fil de simulation libère le reste.
    wait_until("vues retirées libérées", || {
        host.view_diagnostics().retired_now <= 1
    });
    let d = host.view_diagnostics();
    println!("E12_2E_VIEWS {d:?}");
    assert!(d.retired_peak <= 4, "{d:?}");
    host.stop().unwrap();
}
