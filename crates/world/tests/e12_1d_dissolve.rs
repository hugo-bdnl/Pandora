//! Lot 1d d'E1.2 : hiérarchie et dissolution d'un sous-système (ADR-0029 § 4, lunes-et-aplatissement.md § 6 et § 7).
//!
//! | Test | Contrôle |
//! |---|---|
//! | `an_unbound_moon_dissolves_its_system_once` | rupture `Unbound` : un événement de simulation `dissolve-subsystem`, le monde continue |
//! | `rewind_before_the_dissolution_then_replay_is_bit_identical` | retour avant la bascule puis rejeu : mêmes bits, même journal (CA-106) |
//! | `a_gm_edit_on_a_member_keeps_the_system_and_replays_bit_identically` | événement sur un membre : le système est conservé (lot 1e, `e12_1e_member_events.rs`), retours et rejeux bit-identiques |
//! | `a_snapshot_taken_after_the_switch_is_restored_bit_identically` | TOL-68 : retour après la bascule, bit-identique |

mod e12_1d_common;

use e12_1d_common::shifted::world_with_fast_io;
use e12_1d_common::{IO, JUPITER, T0_TDB_S, hash_hex, position, product_world};
use pandora_events::{EventKind, EventOrigin};
use pandora_model::PropertyKey;
use pandora_sim::constants::DAY_S;
use pandora_world::{EventStatus, World};
use serde_json::{Value, json};

fn t(days: f64) -> f64 {
    T0_TDB_S + days * DAY_S
}

fn dissolutions(world: &World) -> Vec<(f64, Value)> {
    world
        .event_log()
        .iter()
        .filter(|e| e.kind.0 == "dissolve-subsystem" && e.origin == EventOrigin::Simulation)
        .map(|e| (e.epoch_tdb_s, e.payload.clone()))
        .collect()
}

#[test]
fn an_unbound_moon_dissolves_its_system_once() {
    let mut world = world_with_fast_io(2.0, 1);
    world.advance_to(t(20.0)).expect("avance");
    let found = dissolutions(&world);
    assert_eq!(found.len(), 1, "une seule dissolution : {found:?}");
    assert_eq!(found[0].1["system"], json!(JUPITER.0));
    assert_eq!(found[0].1["motif"], json!("unbound"));
    assert!(
        found[0].0 > T0_TDB_S && found[0].0 < t(1.0),
        "t = {}",
        found[0].0
    );
    // Planète et lunes se lisent comme des corps du global après la bascule.
    let jupiter = position(&world, JUPITER, t(20.0));
    assert!(jupiter.iter().all(|c| c.is_finite()));
    assert!(position(&world, IO, t(20.0)).iter().all(|c| c.is_finite()));
}

#[test]
fn rewind_before_the_dissolution_then_replay_is_bit_identical() {
    let mut world = world_with_fast_io(2.0, 1);
    world.advance_to(t(20.0)).expect("avance");
    let direct = hash_hex(&world);
    let journal = dissolutions(&world);
    world.rewind_to(t(0.0)).expect("retour à l'ancre");
    assert!(
        dissolutions(&world).is_empty(),
        "le retour retire la conséquence"
    );
    world.advance_to(t(20.0)).expect("rejeu");
    assert_eq!(
        hash_hex(&world),
        direct,
        "rejeu après retour avant la bascule"
    );
    assert_eq!(dissolutions(&world), journal);
}

#[test]
fn a_gm_edit_on_a_member_keeps_the_system_and_replays_bit_identically() {
    let mut world = product_world(true, false, 1);
    let gm = world.objects().get(IO).expect("Io").properties[&PropertyKey::new("gm")].value_si;
    let payload = json!({ "object": IO.0, "properties": [{ "key": "gm", "value_si": 2.0 * gm, "unit": "M3PerS2" }] });
    let id = world
        .submit(EventKind("modify-body".to_owned()), t(5.0), payload)
        .expect("événement");
    world.advance_to(t(20.0)).expect("avance");
    assert_eq!(world.event_status(id), Some(EventStatus::Applied));
    // Lot 1e : le système est conservé (coupe dure, barycentre recalculé, ADR-0029 § 4) ; aucune dissolution au journal.
    assert!(dissolutions(&world).is_empty());
    assert_eq!(world.live_subsystems(pandora_model::RegionId(0)), Some(5));
    let direct = hash_hex(&world);
    for back in [1.0, 5.0] {
        world.rewind_to(t(back)).expect("retour");
        world.advance_to(t(20.0)).expect("rejeu");
        assert_eq!(hash_hex(&world), direct, "retour à +{back} j puis rejeu");
    }
}

#[test]
fn a_snapshot_taken_after_the_switch_is_restored_bit_identically() {
    // TOL-68 (même algorithme, même état, même loi de force : bit-identique) : retour à des instants APRÈS la bascule.
    let mut world = world_with_fast_io(2.0, 1);
    world.advance_to(t(20.0)).expect("avance");
    let direct = hash_hex(&world);
    for back in [3.0, 10.0, 19.0] {
        world.rewind_to(t(back)).expect("retour après la bascule");
        world.advance_to(t(20.0)).expect("rejeu");
        assert_eq!(hash_hex(&world), direct, "retour à +{back} j puis rejeu");
    }
    assert_eq!(
        dissolutions(&world).len(),
        1,
        "la bascule n'est pas rejouée deux fois"
    );
}
