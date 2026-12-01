//! Lot 1d d'E1.2, EF-24 : contacts des masses-tests avec les MEMBRES d'un système (règle P-B, ADR-0029).
//!
//! | Test | Preuve |
//! |---|---|
//! | `a_test_mass_on_a_collision_course_with_io_hits_io_not_jupiter` | masse-test lancée sur Io depuis 5000 km, vitesse relative 5 km/s : l'impact est sur Io, pas sur Jupiter, vers t_e + 1000 s |
//!
//! La visée automatique (`frame: aimed`) d'une cible qui est un membre ne relève pas du lot 1d : sa résolution arrière ne
//! voit pas encore les membres (suivi pour les lots 1e et 1f). Le tir est donc donné par ses états, lus sur Io à `t_e`.

mod p5a_common;
mod p6d_common;

use p5a_common::{Fixture, t0};
use p6d_common::*;
use pandora_sim::constants::DAY_S;
use serde_json::json;

const CLOSING_M_PER_S: f64 = 5.0e3;
const START_DISTANCE_M: f64 = 5.0e6;
const IO_RADIUS_M: f64 = 1.8215e6;

#[test]
fn a_test_mass_on_a_collision_course_with_io_hits_io_not_jupiter() {
    let fx = Fixture::load();
    let t_e = t0() + 40.0 * DAY_S;
    let mut probe = world(&fx, 1);
    let io = id_of(&probe, "Io");
    let jupiter = id_of(&probe, "Jupiter");
    probe.advance_to(t_e).expect("avance");
    let io_state = probe.local_state_of(io, t_e).expect("état d'Io");
    let jupiter_state = probe.local_state_of(jupiter, t_e).expect("état de Jupiter");
    // La masse-test arrive du côté opposé à Jupiter, vers Io.
    let radial: [f64; 3] =
        std::array::from_fn(|c| io_state.position_m[c] - jupiter_state.position_m[c]);
    let norm = radial.iter().fold(0.0, |a, v| a + v * v).sqrt();
    let u: [f64; 3] = radial.map(|v| v / norm);
    let position: [f64; 3] =
        std::array::from_fn(|c| io_state.position_m[c] + START_DISTANCE_M * u[c]);
    let velocity: [f64; 3] =
        std::array::from_fn(|c| io_state.velocity_m_per_s[c] - CLOSING_M_PER_S * u[c]);
    let payload = json!({
        "object": pandora_data::FIRST_RUNTIME_OBJECT_ID, "kind": "meteor", "name": "Tir", "region": 0,
        "mass_kg": 1.0e6, "radius_m": 10.0,
        "trajectory": { "frame": "barycentric", "state": { "position_m": position, "velocity_m_per_s": velocity } },
    });
    let mut w = world(&fx, 2);
    let spawn = w
        .submit(
            pandora_events::EventKind("spawn-body".to_owned()),
            t_e,
            payload,
        )
        .expect("saisie");
    advance(&mut w, t_e + 3000.0, None);
    assert!(matches!(
        w.event_status(spawn),
        Some(pandora_world::EventStatus::Applied)
    ));
    let found = impacts(&w);
    let first = found.first().expect("un impact");
    assert_eq!(
        first.payload["target"].as_u64(),
        Some(io.0),
        "impact sur Io"
    );
    assert_ne!(first.payload["target"].as_u64(), Some(jupiter.0));
    let dt = first.epoch_tdb_s - t_e;
    let expected = (START_DISTANCE_M - IO_RADIUS_M) / CLOSING_M_PER_S;
    println!("impact sur Io à t_e + {dt:.1} s (attendu {expected:.1} s)");
    assert!(
        (dt - expected).abs() < 30.0,
        "dt = {dt} s, attendu {expected} s"
    );
}
