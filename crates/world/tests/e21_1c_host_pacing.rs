//! D163 (CA-202), lot 1c d'E2.1 : la cadence de présentation BRANCHÉE, avec le vrai `Worker`, ses vraies attentes et
//! le fil `pandora-sampler`. La cadence elle-même se prouve avec une production simulée (`host/pacing_tests.rs`).
//!
//! | Test | Invariant |
//! |---|---|
//! | `the_presented_date_never_goes_back_whatever_the_worker_does` | vitesses tenue et non tenue, pause, événement massif : aucun recul |
//! | `a_massive_event_never_publishes_a_view_before_the_clock_can_read_it` | m3 : horloge relevée avant la publication |
//! | `the_real_waits_keep_a_speed_the_computation_holds` | vraies durées d'attente : vitesse tenue et affichée (mesure du temps réel) |

mod p5a_common;
mod support;

use std::sync::Arc;
use std::time::{Duration, Instant};

use p5a_common::{Fixture, default_policy, kind, new_world, t};
use pandora_sim::constants::{DAY_S, JULIAN_YEAR_S};
use pandora_world::host::{HostCommand, HostHandle, HostNotice, spawn};
use pandora_world::time::WARP_MAX_S_PER_S;
use serde_json::json;

const TIMEOUT: Duration = Duration::from_secs(120);
const JUPITER: u64 = 6;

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

/// Attend la notice qui dit qu'un événement est appliqué, ou la fin d'un rejeu.
fn wait_applied(host: &HostHandle) {
    let mut seen = Vec::new();
    wait_until("événement", || {
        seen.extend(host.notices());
        seen.iter().any(|n| {
            matches!(n, HostNotice::EventApplied(_))
                || matches!(n, HostNotice::Progress { replay_fraction } if *replay_fraction == 1.0)
        })
    });
}

/// Images prises comme le produit les prend (demande, puis récupération à l'image suivante) pendant `seconds`.
fn watch(host: &HostHandle, seconds: f64, shown: &mut f64) {
    let mut frame = support::empty_frame();
    let begun = Instant::now();
    while begun.elapsed().as_secs_f64() < seconds {
        let (wanted, clamped) = host.present_tdb_s();
        host.request_frame(wanted, clamped);
        std::thread::sleep(Duration::from_millis(4));
        host.take_frame(&mut frame);
        assert!(
            frame.t_tdb_s >= *shown,
            "recul de {} s",
            *shown - frame.t_tdb_s
        );
        *shown = frame.t_tdb_s;
    }
}

#[test]
fn the_presented_date_never_goes_back_whatever_the_worker_does() {
    let host = start();
    let mut shown = f64::NEG_INFINITY;
    for warp in [128.0 * DAY_S, WARP_MAX_S_PER_S, DAY_S, JULIAN_YEAR_S] {
        host.send(HostCommand::SetWarp(warp)).unwrap();
        watch(&host, 0.6, &mut shown);
    }
    host.send(HostCommand::Pause(true)).unwrap();
    watch(&host, 0.2, &mut shown);
    host.send(HostCommand::Pause(false)).unwrap();
    watch(&host, 0.3, &mut shown);
    host.send(HostCommand::SubmitNow {
        kind: kind("remove-body"),
        payload: json!({ "object": JUPITER }),
    })
    .unwrap();
    watch(&host, 1.0, &mut shown);
    assert!(shown > t(100.0), "le temps présenté a avancé : {shown}");
    host.stop().unwrap();
}

#[test]
fn a_massive_event_never_publishes_a_view_before_the_clock_can_read_it() {
    let host = start();
    host.send(HostCommand::SetWarp(128.0 * DAY_S)).unwrap();
    wait_until("avance", || host.present_tdb_s().0 >= t(40.0));
    host.send(HostCommand::Pause(true)).unwrap();
    let mut last = (f64::NAN, f64::NAN);
    wait_until("monde en avance, au repos", || {
        std::thread::sleep(Duration::from_millis(40));
        let now = (host.present_tdb_s().0, host.time_tdb_s());
        let settled = now == last;
        last = now;
        settled
    });
    let (present, world) = last;
    assert!(world > present + DAY_S, "le monde est en avance");
    let before = host.view_diagnostics().unreadable_publications;
    // Événement massif entre la date présentée et l'instant du monde : rejeu, puis anneau vidé à son instant.
    host.send(HostCommand::Submit {
        kind: kind("remove-body"),
        epoch_tdb_s: present + 0.5 * (world - present),
        payload: json!({ "object": JUPITER }),
    })
    .unwrap();
    wait_applied(&host);
    wait_until("horloge relevée", || host.present_tdb_s().0 > present);
    assert_eq!(
        host.view_diagnostics().unreadable_publications,
        before,
        "vue publiée avant que l'horloge puisse la lire"
    );
    // En marche, `SubmitNow` à l'instant du monde.
    host.send(HostCommand::Pause(false)).unwrap();
    std::thread::sleep(Duration::from_millis(100));
    host.notices();
    let before = host.view_diagnostics().unreadable_publications;
    host.send(HostCommand::SubmitNow {
        kind: kind("remove-body"),
        payload: json!({ "object": 1 }),
    })
    .unwrap();
    wait_applied(&host);
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(
        host.view_diagnostics().unreadable_publications,
        before,
        "SubmitNow : vue publiée avant que l'horloge puisse la lire"
    );
    host.stop().unwrap();
}

/// Date présentée gagnée par seconde réelle sur `seconds`.
fn presented_rate(host: &HostHandle, seconds: f64) -> f64 {
    let (from, begun) = (host.present_tdb_s().0, Instant::now());
    std::thread::sleep(Duration::from_secs_f64(seconds));
    (host.present_tdb_s().0 - from) / begun.elapsed().as_secs_f64()
}

#[test]
fn the_real_waits_keep_a_speed_the_computation_holds() {
    let host = start();
    for warp in [30.0 * DAY_S, JULIAN_YEAR_S] {
        host.send(HostCommand::SetWarp(warp)).unwrap();
        std::thread::sleep(Duration::from_millis(800));
        let rate = presented_rate(&host, 2.0);
        let actual = host.clock().actual_warp_s_per_s();
        println!(
            "HOST_PACE demande_j_s={:.1} tenu={:.3} affichee/presentee={:.3}",
            warp / DAY_S,
            rate / warp,
            actual / rate
        );
        assert!(rate >= 0.97 * warp, "{}", rate / warp);
        assert!((actual / rate - 1.0).abs() <= 0.05, "{}", actual / rate);
    }
    // Vitesse hors d'atteinte : affichée telle qu'elle est tenue.
    host.send(HostCommand::SetWarp(WARP_MAX_S_PER_S)).unwrap();
    std::thread::sleep(Duration::from_millis(800));
    let rate = presented_rate(&host, 1.5);
    let actual = host.clock().actual_warp_s_per_s();
    println!(
        "HOST_PACE max tenu_an_s={:.2} affichee/presentee={:.3}",
        rate / JULIAN_YEAR_S,
        actual / rate
    );
    assert!(actual < WARP_MAX_S_PER_S && actual > 0.0);
    assert!((actual / rate - 1.0).abs() <= 0.10, "{}", actual / rate);
    host.stop().unwrap();
}
