//! CA-222 (lot A6 d'E2.2a ; ADR-0033, vérification 10) : revenu au départ d'une avance longue, le temps relancé à vitesse
//! normale repart de ce départ et ne refait pas l'avance. Le reste du critère est dans `e22_long_advance`.

mod p8b_common;

use std::sync::Arc;
use std::time::{Duration, Instant};

use p8b_common::*;
use pandora_data::load;
use pandora_sim::constants::{DAY_S, JULIAN_YEAR_S};
use pandora_world::LONG_ADVANCE_KIND;
use pandora_world::host::{HostCommand, ScenarioConfig, spawn};

const TIMEOUT: Duration = Duration::from_secs(600);

fn until(what: &str, mut done: impl FnMut() -> bool) {
    let begun = Instant::now();
    while !done() {
        assert!(begun.elapsed() < TIMEOUT, "attente : {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn ca222_time_restarted_after_the_return_does_not_redo_the_advance() {
    let env = Env::load();
    let world = env.world(4);
    let data = Arc::new(load(&env.root).expect("données"));
    let host = spawn(world, env.root.clone(), data).expect("hôte");
    host.set_scenario_config(ScenarioConfig {
        build_id: "test-build".to_owned(),
        ..ScenarioConfig::default()
    });
    host.send(HostCommand::Pause(true)).unwrap();
    until("pause", || host.clock().is_paused());
    let start = host.present_tdb_s().0;
    let target = start + 101.0 * JULIAN_YEAR_S;
    host.send(HostCommand::AdvanceTo {
        t_tdb_s: target,
        follow_moons: false,
    })
    .unwrap();
    until("arrivée", || {
        host.present_tdb_s().0 == target && host.advance_status().is_none()
    });
    host.send(HostCommand::Rewind(start)).unwrap();
    until("retour", || {
        host.present_tdb_s().0 == start && host.event_log().is_empty()
    });

    host.send(HostCommand::SetWarp(DAY_S)).unwrap();
    host.send(HostCommand::Pause(false)).unwrap();
    until("le temps repart", || host.present_tdb_s().0 > start + DAY_S);
    let now = host.present_tdb_s().0;
    println!(
        "CA-222 : relancé à 1 j/s, {:.2} j après le départ",
        (now - start) / DAY_S
    );
    assert!(now - start < 100.0 * DAY_S, "{}", now - start);
    assert!(
        host.event_log()
            .iter()
            .all(|e| e.kind.0 != LONG_ADVANCE_KIND)
    );
}
