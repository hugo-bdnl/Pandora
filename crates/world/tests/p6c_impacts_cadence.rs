//! Lot P6c2, tests d11, d12 et d13 du plan : événement saisi à l'époque exacte d'un impact passé, journal importé avec un
//! événement de simulation, déterminisme (fils, cadence).

mod p6c_common;

use p6c_common::*;
use pandora_events::{EventKey, EventLog, EventOrigin};
use pandora_model::Unit;
use pandora_sim::constants::DAY_S;
use pandora_world::{EventStatus, World, WorldError};
use serde_json::json;

fn meteor_world(threads: usize) -> World {
    let mut objs = solar_scene();
    let strike = moon_strike(
        &objs,
        100,
        &[("mass", 5.0e8, Unit::Kg), ("radius", 50.0, Unit::M)],
        0.0,
    );
    objs.push(strike);
    world_of(objs, threads)
}

fn earth_radius(r: f64) -> serde_json::Value {
    json!({ "object": EARTH, "properties": [{ "key": "radius", "value_si": r, "unit": "M" }] })
}

#[test]
fn d11_a_user_event_at_the_exact_epoch_of_a_past_impact_applies_before_it() {
    let mut direct = meteor_world(1);
    direct.advance_to(DAY_S).unwrap();
    let t_c = simulation_events(&direct)[0].epoch_tdb_s;
    let mut w = meteor_world(1);
    w.advance_to(DAY_S).unwrap();
    let e = w
        .submit(kind("modify-body"), t_c, earth_radius(6.0e6))
        .unwrap();
    assert_eq!(w.event_status(e), Some(EventStatus::Applied));
    let impacts = simulation_events(&w);
    assert_eq!(impacts.len(), 1, "un seul impact, redétecté");
    assert_eq!(impacts[0].epoch_tdb_s.to_bits(), t_c.to_bits());
    let user = EventKey::from(w.event_log().get(e).unwrap());
    assert!(user < EventKey::from(&impacts[0]), "l'utilisateur d'abord");
    assert_eq!(w.event_status(impacts[0].id), Some(EventStatus::Applied));
    // Même résultat que l'événement saisi avant l'avance.
    let mut before = meteor_world(1);
    before
        .submit(kind("modify-body"), t_c, earth_radius(6.0e6))
        .unwrap();
    before.advance_to(DAY_S).unwrap();
    assert_eq!(w.state_hash(), before.state_hash());
}

#[test]
fn d12_an_imported_journal_with_a_simulation_event_is_refused() {
    let mut w = meteor_world(1);
    w.advance_to(DAY_S).unwrap();
    let impact = simulation_events(&w)[0].clone();
    assert_eq!(impact.origin, EventOrigin::Simulation);
    let log = EventLog::empty().with(impact.clone()).unwrap();
    let err = meteor_world(1).with_event_log(log).err();
    assert!(
        matches!(err, Some(WorldError::SimulationEventImported(id)) if id == impact.id),
        "{err:?}"
    );
}

#[test]
fn d13_threads_and_cadence_change_neither_the_hash_nor_the_journal() {
    let run = |threads: usize, slice_s: f64| {
        let mut w = meteor_world(threads);
        let end = 365.0 * DAY_S;
        while w.time_tdb_s() < end {
            w.advance_to(end.min(w.time_tdb_s() + slice_s)).unwrap();
        }
        (
            simulation_events(&w)
                .iter()
                .map(signature)
                .collect::<Vec<_>>(),
            w.state_hash(),
        )
    };
    let base = run(1, 365.0 * DAY_S);
    assert_eq!(base.0.len(), 1);
    for threads in [1, 2, 3, 6] {
        for slice_s in [DAY_S, 365.0 * DAY_S] {
            assert_eq!(
                run(threads, slice_s),
                base,
                "{threads} fils, tranche {slice_s} s"
            );
        }
    }
    println!(
        "d13 : 8 configurations (1/2/3/6 fils x 1 j / 1 an) : même hachage et même journal sur 1 an"
    );
}
