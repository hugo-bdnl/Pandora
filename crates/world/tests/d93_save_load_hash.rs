//! Reprise D7 par l'hôte quand le monde est en avance sur l'horloge (régression Q3 n° 2, j12).

mod p8b_common;

use std::sync::Arc;
use std::time::{Duration, Instant};

use p8b_common::*;
use pandora_world::host::{HostCommand, HostHandle, HostNotice, ScenarioConfig, spawn};

fn wait_notice(host: &HostHandle, done: fn(&HostNotice) -> bool) {
    let begun = Instant::now();
    loop {
        assert!(begun.elapsed() < Duration::from_secs(300), "aucune notice");
        for n in host.notices() {
            assert!(
                !matches!(n, HostNotice::Rejected { .. } | HostNotice::Fatal { .. }),
                "{n:?}"
            );
            if done(&n) {
                return;
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn settle(host: &HostHandle) {
    let mut last = f64::NAN;
    loop {
        std::thread::sleep(Duration::from_millis(30));
        let time = host.time_tdb_s();
        if host.clock().is_paused() && time == last {
            return;
        }
        last = time;
    }
}

fn round_trip(host: &HostHandle, path: &std::path::Path) {
    host.send(HostCommand::SaveGame {
        path: path.to_path_buf(),
        view: None,
    })
    .unwrap();
    wait_notice(host, |n| matches!(n, HostNotice::GameSaved(_)));
    host.send(HostCommand::LoadGame(path.to_path_buf()))
        .unwrap();
    wait_notice(host, |n| matches!(n, HostNotice::GameLoaded(_)));
    settle(host);
}

/// Q3 n° 2 : j12 comparait l'empreinte du monde vivant à celle du monde rechargé. Or l'hôte démarre en marche et le monde
/// prend `LEAD_S` d'avance sur l'horloge avant la pause ; la partie reprend à la date PRÉSENTÉE (ADR-0027), pas à celle du
/// monde. Le test fixe le comportement : monde en avance, l'empreinte vive diffère de la reprise (normal), la reprise est
/// à la date présentée, et tout aller-retour suivant restitue l'empreinte bit à bit (D7).
#[test]
fn host_save_load_is_bit_identical_once_the_world_is_at_the_presented_date() {
    let env = Env::load();
    let world = env.world(2);
    let host = spawn(world, env.root, Arc::new(env.ds)).expect("hôte");
    host.set_scenario_config(ScenarioConfig {
        app_version: "0.0.0-test".to_owned(),
        build_id: "test-build".to_owned(),
        ..ScenarioConfig::default()
    });
    // L'hôte tourne (facteur minimal) : le monde prend de l'avance sur l'horloge avant la pause.
    std::thread::sleep(Duration::from_millis(300));
    host.send(HostCommand::Pause(true)).unwrap();
    settle(&host);
    let ahead_hash = host.state_hash();
    assert!(
        host.time_tdb_s() > host.present_tdb_s().0,
        "monde en avance sur l'horloge"
    );
    let path = std::env::temp_dir().join(format!(
        "pandora-d93-hash-{}.pandora-save",
        std::process::id()
    ));
    round_trip(&host, &path);
    assert_eq!(
        host.time_tdb_s(),
        host.present_tdb_s().0,
        "reprise à la date présentée"
    );
    let resumed_hash = host.state_hash();
    assert_ne!(
        resumed_hash, ahead_hash,
        "le monde vivant en avance n'est pas la partie"
    );
    round_trip(&host, &path);
    assert_eq!(
        host.state_hash(),
        resumed_hash,
        "D7 identique après chargement"
    );
    let _ = std::fs::remove_file(&path);
    host.stop().unwrap();
}
