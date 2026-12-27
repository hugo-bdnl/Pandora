//! Lot A1.3 d'E2.2a : avance jusqu'à une date (ADR-0033 § 3 et § 5).
//!
//! | Test | CA |
//! |---|---|
//! | `ca217_two_years_by_advance_have_the_bits_of_normal_speed` | 217 |
//! | `ca217_a_hundred_years_by_advance_have_the_bits_of_normal_speed` (lent) | 217 |
//! | `ca218_progress_refusals_stop_and_close` | 218 |
//! | `ca218_an_advance_refuses_the_present_and_the_far_future` | 218 |
//! | `the_estimate_is_within_a_factor_of_two` (seul) | ADR-0033 § 3 |
//! | `stop_advance_interrupts_an_import` | ADR-0033 § 5 |
//! | `an_advance_keeps_a_bounded_history` | ADR-0015 ; durée : `PANDORA_ADVANCE_YEARS` (5 par défaut) |

mod p8b_common;

use std::sync::Arc;
use std::time::{Duration, Instant};

use p8b_common::*;
use pandora_data::load;
use pandora_sim::constants::{DAY_S, JULIAN_YEAR_S};
use pandora_world::host::{
    HostCommand, HostHandle, HostNotice, NOTICE_ADVANCE_STOPPED, ScenarioConfig, spawn,
};
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::time::SIM_MAX_TDB_S;
use pandora_world::{World, WorldError};

const TIMEOUT: Duration = Duration::from_secs(600);
const BLOCK_S: f64 = 32.0 * DAY_S;

fn host_on(world: World, env: &Env) -> HostHandle {
    let host = spawn(
        world,
        env.root.clone(),
        Arc::new(load(&env.root).expect("données")),
    )
    .expect("hôte");
    host.set_scenario_config(ScenarioConfig {
        build_id: "test-build".to_owned(),
        ..ScenarioConfig::default()
    });
    host.send(HostCommand::Pause(true)).unwrap();
    // Les commandes sont asynchrones : attendre la pause et un monde qui ne bouge plus.
    let mut last = f64::NAN;
    loop {
        std::thread::sleep(Duration::from_millis(30));
        let time = host.time_tdb_s();
        if host.clock().is_paused() && time == last {
            return host;
        }
        last = time;
    }
}

fn advance(t_tdb_s: f64) -> HostCommand {
    HostCommand::AdvanceTo {
        t_tdb_s,
        follow_moons: false,
    }
}

fn wait_for(host: &HostHandle, seen: &mut Vec<HostNotice>, pred: impl Fn(&[HostNotice]) -> bool) {
    let begun = Instant::now();
    loop {
        seen.extend(host.notices());
        if pred(seen) {
            return;
        }
        assert!(begun.elapsed() < TIMEOUT, "attente : {seen:?}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn fraction(n: &HostNotice) -> Option<f64> {
    match n {
        HostNotice::Progress { replay_fraction } => Some(*replay_fraction),
        _ => None,
    }
}

fn done(seen: &[HostNotice]) -> bool {
    seen.iter().any(|n| fraction(n).is_some_and(|f| f >= 1.0))
}

fn rejected(seen: &[HostNotice], key: &str) -> usize {
    seen.iter()
        .filter(|n| matches!(n, HostNotice::Rejected { key: k, .. } if k.0 == key))
        .count()
}

fn advance_in_slices(world: &mut World, target: f64, slice_s: f64) {
    while world.time_tdb_s() < target {
        world
            .advance_to(target.min(world.time_tdb_s() + slice_s))
            .expect("avance");
    }
}

/// Avance par l'hôte : hachage à l'arrivée, après les contrôles d'arrivée (pause à la date, journal intact).
fn hash_by_host(env: &Env, threads: usize, target: f64) -> Hash {
    let host = host_on(env.world(threads), env);
    host.send(advance(target)).unwrap();
    let mut seen = Vec::new();
    wait_for(&host, &mut seen, done);
    assert!(
        seen.iter().all(|n| fraction(n).is_some()),
        "notices inattendues : {seen:?}"
    );
    assert_eq!(host.time_tdb_s(), target);
    assert!(host.clock().is_paused());
    assert_eq!(host.present_tdb_s().0, target);
    assert!(host.advance_status().is_none());
    assert!(host.event_log().is_empty(), "rien au journal");
    host.state_hash()
}

fn same_bits_as_normal_speed(years: f64) {
    let env = Env::load();
    let target = t0() + years * JULIAN_YEAR_S;
    let reference = {
        let mut world = env.world(1);
        advance_in_slices(&mut world, target, BLOCK_S);
        world.state_hash()
    };
    for threads in [1, 6] {
        let mut world = env.world(threads);
        advance_in_slices(&mut world, target, JULIAN_YEAR_S);
        assert_eq!(
            world.state_hash(),
            reference,
            "tranches d'un an, {threads} fils"
        );
        assert_eq!(
            hash_by_host(&env, threads, target),
            reference,
            "hôte, {threads} fils"
        );
    }
}

#[test]
fn ca217_two_years_by_advance_have_the_bits_of_normal_speed() {
    same_bits_as_normal_speed(2.0);
}

#[test]
fn ca217_a_hundred_years_by_advance_have_the_bits_of_normal_speed() {
    same_bits_as_normal_speed(100.0);
}

#[test]
fn ca218_progress_refusals_stop_and_close() {
    let env = Env::load();
    let save = TempFile::new("advance-refused");
    let mut host = host_on(env.world(2), &env);
    let start = host.present_tdb_s().0;
    let target = start + 100.0 * JULIAN_YEAR_S;
    host.send(advance(target)).unwrap();
    let mut seen = Vec::new();
    wait_for(&host, &mut seen, |_| {
        host.advance_status()
            .is_some_and(|s| s.reached_tdb_s > start + JULIAN_YEAR_S)
    });
    let status = host.advance_status().expect("avance en cours");
    assert_eq!((status.start_tdb_s, status.target_tdb_s), (start, target));
    assert!(status.remaining_s.is_some_and(|s| s > 0.0));
    let estimate = host.estimate_advance_s(target, false).recv_timeout(TIMEOUT);
    assert_eq!(estimate, Ok(None), "pas d'estimation pendant une avance");

    // Commandes refusées : horloge, ancre et journal intacts.
    let clock = host.clock();
    let anchor = host.earliest_tdb_s();
    let refused = [
        HostCommand::SetWarp(DAY_S),
        HostCommand::Pause(false),
        HostCommand::Rewind(start),
        HostCommand::Jump(start),
        HostCommand::JumpConfirmed(start),
        HostCommand::SubmitNow {
            kind: kind("set-mass"),
            payload: serde_json::json!({}),
        },
        HostCommand::SaveGame {
            path: save.0.clone(),
            view: None,
        },
        HostCommand::Export(save.0.clone()),
        HostCommand::Import(save.0.clone()),
        HostCommand::LoadGame(save.0.clone()),
        advance(target + JULIAN_YEAR_S),
    ];
    let count = refused.len();
    refused.into_iter().for_each(|c| host.send(c).unwrap());
    wait_for(&host, &mut seen, |s| {
        rejected(s, "world-advance-in-progress") == count
    });
    assert_eq!(host.clock(), clock);
    assert_eq!(host.earliest_tdb_s(), anchor);
    assert!(host.event_log().is_empty());
    assert!(!save.0.exists());
    assert_eq!(host.present_tdb_s().0, start, "horloge figée");

    let asked = Instant::now();
    host.send(HostCommand::StopAdvance).unwrap();
    wait_for(&host, &mut seen, |s| {
        done(s)
            && s.iter().any(
                |n| matches!(n, HostNotice::Notice { key, .. } if key.0 == NOTICE_ADVANCE_STOPPED),
            )
    });
    let latency = asked.elapsed();
    println!("CA-218 : arrêt en {latency:?}");
    assert!(latency <= Duration::from_secs(1), "{latency:?}");

    let fractions: Vec<f64> = seen.iter().filter_map(fraction).collect();
    assert_eq!(fractions.first(), Some(&0.0));
    assert!(fractions.windows(2).all(|w| w[0] <= w[1]), "{fractions:?}");

    let reached = host.time_tdb_s();
    assert!(start < reached && reached < target);
    assert!(host.clock().is_paused());
    assert_eq!(host.present_tdb_s().0, reached);
    assert!(host.advance_status().is_none());
    let mut reference = env.world(1);
    advance_in_slices(&mut reference, reached, BLOCK_S);
    assert_eq!(host.state_hash(), reference.state_hash(), "date atteinte");

    // La partie reste utilisable, puis une fermeture est acceptée pendant une nouvelle avance.
    host.send(advance(reached + 100.0 * JULIAN_YEAR_S)).unwrap();
    wait_for(&host, &mut seen, |_| {
        host.advance_status()
            .is_some_and(|s| s.reached_tdb_s > reached)
    });
    let asked = Instant::now();
    host.shutdown().expect("fermeture");
    let latency = asked.elapsed();
    println!("CA-218 : fermeture en {latency:?}");
    assert!(latency <= Duration::from_secs(1), "{latency:?}");
}

#[test]
fn ca218_an_advance_refuses_the_present_and_the_far_future() {
    let env = Env::load();
    let host = host_on(env.world(1), &env);
    let mut seen = Vec::new();
    let present = host.present_tdb_s().0;
    for t in [present, present - DAY_S, SIM_MAX_TDB_S + DAY_S, f64::NAN] {
        host.send(advance(t)).unwrap();
    }
    wait_for(&host, &mut seen, |s| {
        rejected(s, "world-advance-not-future") == 2
            && rejected(s, WorldError::OutOfRange(0.0).message_key()) == 2
    });
    assert!(seen.iter().all(|n| fraction(n).is_none()));
    assert!(host.advance_status().is_none());
    host.send(HostCommand::StopAdvance).unwrap(); // sans avance : sans effet
    host.send(HostCommand::SetWarp(DAY_S)).unwrap();
    wait_for(&host, &mut seen, |_| host.clock().warp_s_per_s() == DAY_S);
    assert_eq!(seen.len(), 4, "{seen:?}");
}

#[test]
fn the_estimate_is_within_a_factor_of_two() {
    let env = Env::load();
    let host = host_on(env.world(6), &env);
    let target = host.present_tdb_s().0 + 20.0 * JULIAN_YEAR_S;
    let before = host.state_hash();
    let asked = Instant::now();
    let estimate = host
        .estimate_advance_s(target, false)
        .recv_timeout(TIMEOUT)
        .expect("fil d'estimation")
        .expect("estimation");
    let cost = asked.elapsed();
    assert_eq!(host.state_hash(), before, "copie détachée");
    let begun = Instant::now();
    host.send(advance(target)).unwrap();
    wait_for(&host, &mut Vec::new(), done);
    let real = begun.elapsed().as_secs_f64();
    println!("20 ans : estimé {estimate:.1} s, réel {real:.1} s, essai à blanc {cost:?}");
    assert!(cost <= Duration::from_millis(500), "{cost:?}");
    assert!(
        estimate > real / 2.0 && estimate < real * 2.0,
        "estimé {estimate}, réel {real}"
    );
}

#[test]
fn stop_advance_interrupts_an_import() {
    let env = Env::load();
    let file = TempFile::new("advance-import");
    let present = t0() + 200.0 * JULIAN_YEAR_S;
    let scenario = env.world(2).to_scenario(&meta(present)).expect("scénario");
    pandora_scenario::write_file(&file.0, &scenario).expect("écriture");

    let host = host_on(env.world(2), &env);
    let before = (host.state_hash(), host.earliest_tdb_s());
    host.send(HostCommand::Import(file.0.clone())).unwrap();
    let mut seen = Vec::new();
    wait_for(&host, &mut seen, |s| {
        s.iter().any(|n| fraction(n).is_some_and(|f| f > 0.3))
    });
    let asked = Instant::now();
    // Une commande envoyée pendant l'import reste en file, comme avant.
    host.send(HostCommand::SetWarp(DAY_S)).unwrap();
    host.send(HostCommand::StopAdvance).unwrap();
    wait_for(&host, &mut seen, done);
    let latency = asked.elapsed();
    println!("import arrêté en {latency:?}");
    assert!(latency <= Duration::from_secs(1), "{latency:?}");
    assert_eq!(rejected(&seen, "world-replay-stopped"), 1, "{seen:?}");
    wait_for(&host, &mut seen, |_| host.clock().warp_s_per_s() == DAY_S);
    assert_eq!((host.state_hash(), host.earliest_tdb_s()), before);
}

/// La mémoire se mesure de l'extérieur, sur ce test, à plusieurs durées.
#[test]
fn an_advance_keeps_a_bounded_history() {
    let years: f64 = std::env::var("PANDORA_ADVANCE_YEARS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(5.0);
    assert!(years <= 200.0, "au plus 200 ans (mémoire du poste)");
    let env = Env::load();
    let host = host_on(env.world(6), &env);
    let target = host.present_tdb_s().0 + years * JULIAN_YEAR_S;
    let begun = Instant::now();
    host.send(advance(target)).unwrap();
    wait_for(&host, &mut Vec::new(), done);
    let stats = host.snapshot_stats();
    println!(
        "{years} ans : {:.1} s, snapshots {} o, places {:?}",
        begun.elapsed().as_secs_f64(),
        stats.bytes,
        stats.count_by_class
    );
    assert!(stats.bytes <= SnapshotPolicy::default().hard_cap_bytes);
    let [_, _, recent, history] = stats.count_by_class;
    assert!(recent <= 40 && history <= 30, "{stats:?}");
}
