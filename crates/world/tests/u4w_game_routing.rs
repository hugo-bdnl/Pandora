//! Lot U4w (A-38) : `SaveGame` et `LoadGame` existent et sont routés, mais l'hôte les refuse tant que U4j n'est pas
//! livré.
//!
//! | Test | Critère du plan |
//! |---|---|
//! | `save_and_load_game_are_routed_and_refused_until_u4j` | w1 : `Rejected` avec la clé `world-command-unavailable` ; état intact |
//!
//! La clé est enregistrée (`keys::ALL`, textes FR / EN) par `pandora-i18n/tests/u4w_save_keys.rs` ; le test
//! `ef33_every_key_produced_by_world_and_app_is_registered` la trouve dans les sources de `world`.

mod p8b_common;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use p8b_common::*;
use pandora_world::host::{HostCommand, HostHandle, HostNotice, ScenarioConfig, spawn};

const TIMEOUT: Duration = Duration::from_secs(300);
const UNAVAILABLE: &str = "world-command-unavailable";

fn start() -> HostHandle {
    let env = Env::load();
    let world = env.world(2);
    let host = spawn(world, env.root, Arc::new(env.ds)).expect("hôte");
    host.set_scenario_config(ScenarioConfig::default());
    host.send(HostCommand::Pause(true)).unwrap();
    settle(&host);
    host
}

/// Attend que l'horloge soit en pause et que le monde ait cessé d'avancer (les ordres sont asynchrones).
fn settle(host: &HostHandle) {
    let begun = Instant::now();
    let mut last = f64::NAN;
    loop {
        assert!(begun.elapsed() < TIMEOUT, "l'hôte ne se stabilise pas");
        std::thread::sleep(Duration::from_millis(30));
        let time = host.time_tdb_s();
        if host.clock().is_paused() && time == last {
            return;
        }
        last = time;
    }
}

fn next_rejection(host: &HostHandle) -> (String, Vec<(String, String)>) {
    let begun = Instant::now();
    loop {
        assert!(begun.elapsed() < TIMEOUT, "aucune notice");
        if let Some(n) = host.notices().into_iter().next() {
            match n {
                HostNotice::Rejected { key, args } => return (key.0.to_string(), args),
                other => panic!("notice inattendue : {other:?}"),
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn save_and_load_game_are_routed_and_refused_until_u4j() {
    let host = start();
    let (hash, time, present) = (host.state_hash(), host.time_tdb_s(), host.present_tdb_s());
    let events = host.event_log().len();
    let path = PathBuf::from("never-written.pandora-save");
    let commands = [
        HostCommand::SaveGame {
            path: path.clone(),
            view: None,
        },
        HostCommand::LoadGame(path.clone()),
    ];
    for command in commands {
        host.send(command).unwrap();
        let (key, args) = next_rejection(&host);
        assert_eq!(key, UNAVAILABLE);
        assert!(args.is_empty(), "{args:?}");
    }
    assert!(host.notices().is_empty(), "une seule notice par ordre");
    assert_eq!(host.state_hash(), hash);
    assert_eq!(host.time_tdb_s(), time);
    assert_eq!(host.present_tdb_s(), present);
    assert_eq!(host.event_log().len(), events);
    assert!(!path.exists(), "aucun fichier écrit");
    host.stop().unwrap();
}
