//! Lot 1d d'E1.2, CA-106 : ENF-08 à travers la bascule, `Cancel` et `Rewind` avant la bascule (EF-08).
//!
//! La comparaison des trajectoires à `TOL-68` contre un bloc démarré du même état est dans `e12_1d_tol68.rs`.
//!
//! | Test | Contrôle |
//! |---|---|
//! | `the_hash_through_the_switch_is_identical_for_1_2_3_and_6_threads` | (a) lune non liée, 10 000 masses-tests, 20 jours à travers la dissolution : même hachage pour 1, 2, 3, 6 fils |
//! | `two_runs_through_the_switch_give_the_same_bits` | deux exécutions, même binaire : même hachage et même journal |
//! | `a_massive_body_created_inside_a_system_dissolves_it_through_the_event_path` | (b) corps massif créé à 0,2 au de Jupiter : `Intrusion`, dissolution au journal, 1/2/3/6 fils, retour et rejeu |
//! | `rewind_and_cancel_before_the_switch_restore_the_subsystem_bit_for_bit` | `Rewind` avant la bascule : sous-système vivant, état bit-identique à un monde neuf ; `Cancel` d'un événement antérieur : même état qu'un monde sans lui |

mod e12_1d_common;

use e12_1d_common::shifted::{world_with_fast_io, world_with_fast_io_and_masses};
use e12_1d_common::{JUPITER, T0_TDB_S, hash_hex, product_world};
use pandora_events::{EventKind, EventOrigin};
use pandora_model::{PropertyKey, RegionId};
use pandora_sim::constants::{AU_M, DAY_S};
use pandora_world::{EventStatus, World};
use serde_json::json;

fn t(days: f64) -> f64 {
    T0_TDB_S + days * DAY_S
}

fn dissolutions(world: &World) -> Vec<f64> {
    world
        .event_log()
        .iter()
        .filter(|e| e.kind.0 == "dissolve-subsystem" && e.origin == EventOrigin::Simulation)
        .map(|e| e.epoch_tdb_s)
        .collect()
}

#[test]
fn the_hash_through_the_switch_is_identical_for_1_2_3_and_6_threads() {
    let mut hashes = Vec::new();
    for threads in [1, 2, 3, 6] {
        let mut world = world_with_fast_io_and_masses(2.0, threads);
        world.advance_to(t(20.0)).expect("avance");
        assert_eq!(
            dissolutions(&world).len(),
            1,
            "{threads} fils : une bascule"
        );
        assert_eq!(world.live_subsystems(RegionId(0)), Some(4));
        hashes.push((threads, hash_hex(&world), dissolutions(&world)));
    }
    for (threads, hash, switch) in &hashes {
        println!("fils {threads} : {hash} (bascule à {switch:?})");
        assert_eq!(hash, &hashes[0].1, "{threads} fils");
        assert_eq!(
            switch, &hashes[0].2,
            "{threads} fils : instant de la bascule"
        );
    }
}

#[test]
fn two_runs_through_the_switch_give_the_same_bits() {
    let run = || {
        let mut world = world_with_fast_io_and_masses(2.0, 2);
        world.advance_to(t(30.0)).expect("avance");
        (hash_hex(&world), world.event_log().clone())
    };
    let (first, second) = (run(), run());
    assert_eq!(first.0, second.0, "même hachage");
    assert_eq!(first.1, second.1, "même journal");
}

fn mars_gm_event(world: &World, days: f64) -> (EventKind, f64, serde_json::Value) {
    let mars = world
        .objects()
        .iter()
        .find(|o| o.name == "Mars")
        .expect("Mars");
    let gm = mars.properties[&PropertyKey::new("gm")].value_si;
    (
        EventKind("modify-body".to_owned()),
        t(days),
        json!({ "object": mars.id.0, "properties": [{ "key": "gm", "value_si": 1.01 * gm, "unit": "M3PerS2" }] }),
    )
}

#[test]
fn rewind_and_cancel_before_the_switch_restore_the_subsystem_bit_for_bit() {
    // Un événement d'utilisateur (Mars, +0,005 j = 432 s) précède la bascule de Jupiter.
    let early = 0.005;
    let mut world = world_with_fast_io(2.0, 2);
    let (kind, at, payload) = mars_gm_event(&world, early);
    let event = world.submit(kind, at, payload).expect("événement");
    world.advance_to(t(5.0)).expect("avance");
    assert_eq!(world.event_status(event), Some(EventStatus::Applied));
    // Le critère (Io non lié) est vrai dès le début : l'événement le constate à `t_e`.
    let switch = *dissolutions(&world).first().expect("une bascule");
    // Contrôle des déclencheurs à `t_e` pour tout événement massif (A1 de la revue du lot 1e, lunes-et-aplatissement.md § 6) : un
    // critère déjà vrai à `t_e` est consigné À `t_e`, plus à la fin du pas suivant.
    assert!(switch >= at, "la bascule ne précède pas l'événement");
    assert_eq!(world.live_subsystems(RegionId(0)), Some(4));
    let direct = hash_hex(&world);

    // Rewind avant la bascule, qui tombe à `t_e` (A1) : juste avant l'événement. Le système est vivant et l'état est celui d'un
    // monde neuf, même journal utilisateur, amené au même instant.
    let before_switch = at - 100.0;
    assert!(before_switch > t(0.0));
    world.rewind_to(before_switch).expect("retour");
    assert_eq!(
        world.live_subsystems(RegionId(0)),
        Some(5),
        "Jupiter est de nouveau un sous-système"
    );
    assert!(
        dissolutions(&world).is_empty(),
        "la conséquence est retirée du journal"
    );
    let mut fresh = world_with_fast_io(2.0, 2);
    let (kind, at, payload) = mars_gm_event(&fresh, early);
    fresh.submit(kind, at, payload).expect("événement");
    fresh.advance_to(before_switch).expect("avance");
    assert_eq!(
        hash_hex(&world),
        hash_hex(&fresh),
        "état au retour = monde neuf à cet instant"
    );
    world.advance_to(t(5.0)).expect("rejeu");
    assert_eq!(hash_hex(&world), direct, "rejeu à travers la bascule");

    // Cancel d'un événement antérieur à la bascule : même état qu'un monde qui ne l'a jamais eu, bascule recalculée.
    world.cancel(event).expect("annulation");
    let mut without = world_with_fast_io(2.0, 2);
    without.advance_to(t(5.0)).expect("avance");
    assert_eq!(
        hash_hex(&world),
        hash_hex(&without),
        "annulé = jamais eu lieu"
    );
    // Sans l'événement, la bascule est celle de la fin du premier pas du système, strictement après l'instant de l'événement.
    assert!(
        dissolutions(&without)[0] > at,
        "sans l'événement : bascule à la fin d'un pas"
    );
    assert_eq!(dissolutions(&world), dissolutions(&without));
    assert_eq!(world.live_subsystems(RegionId(0)), Some(4));
}

#[test]
fn a_massive_body_created_inside_a_system_dissolves_it_through_the_event_path() {
    // (b) par le chemin du produit : un corps massif créé (EF-21) à 0,2 au de Jupiter, dans sa sphère de Hill (0,36 au), est une
    // intrusion. Même hachage pour 1, 2, 3 et 6 fils, dissolution au journal avec son motif, retour et rejeu bit-identiques.
    let run = |threads: usize| {
        let mut world = product_world(true, false, threads);
        let t_e = t(3.0);
        world.advance_to(t_e).expect("avance");
        let jupiter = world.local_state_of(JUPITER, t_e).expect("Jupiter");
        let (d, v) = (0.2 * AU_M, (1.266_865_3e17_f64 / (0.2 * AU_M)).sqrt());
        let position = [
            jupiter.position_m[0] + d,
            jupiter.position_m[1],
            jupiter.position_m[2],
        ];
        let velocity = [
            jupiter.velocity_m_per_s[0],
            jupiter.velocity_m_per_s[1] + v,
            jupiter.velocity_m_per_s[2],
        ];
        world
            .submit(
                EventKind("spawn-body".to_owned()),
                t_e,
                json!({
                    "object": 1_u64 << 32, "kind": "planet", "name": "Intrus", "region": 0,
                    "mass_kg": 1.0e22, "radius_m": 1.0e6,
                    "trajectory": { "frame": "barycentric", "state": { "position_m": position, "velocity_m_per_s": velocity } },
                }),
            )
            .expect("saisie");
        world.advance_to(t(20.0)).expect("avance");
        world
    };
    let mut reference = run(1);
    let found: Vec<_> = reference
        .event_log()
        .iter()
        .filter(|e| e.kind.0 == "dissolve-subsystem")
        .map(|e| (e.epoch_tdb_s, e.payload.clone()))
        .collect();
    assert_eq!(found.len(), 1, "une dissolution : {found:?}");
    assert_eq!(found[0].1["motif"], json!("intrusion"));
    assert_eq!(found[0].1["system"], json!(JUPITER.0));
    // A1 (revue du lot 1e) : l'intrusion est consignée à `t_e` exactement (contrôle à l'instant de l'événement), plus à la fin du
    // premier pas du système.
    assert!(found[0].0 >= t(3.0), "pas avant la création");
    assert!(
        found[0].0 - t(3.0) <= 1.0,
        "à t_e : {} s après",
        found[0].0 - t(3.0)
    );
    assert_eq!(reference.live_subsystems(RegionId(0)), Some(4));
    for threads in [2, 3, 6] {
        assert_eq!(
            hash_hex(&run(threads)),
            hash_hex(&reference),
            "{threads} fils"
        );
    }
    // Retour avant la création, rejeu : mêmes bits ; le système est vivant au retour.
    let direct = hash_hex(&reference);
    reference.rewind_to(t(2.0)).expect("retour");
    assert_eq!(reference.live_subsystems(RegionId(0)), Some(5));
    reference.advance_to(t(20.0)).expect("rejeu");
    assert_eq!(hash_hex(&reference), direct);
}
