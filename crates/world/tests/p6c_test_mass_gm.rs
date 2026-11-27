//! Revue P6c1 (M3) et lot P6c2 : une masse-test de GM > 0 (météore de `spawn-body`, masse de la saisie) est admise par la
//! région N-corps ; son GM ne sert qu'aux contacts (ADR-0022 point 1).
//!
//! | Test | Preuve |
//! |---|---|
//! | `a_test_mass_with_a_gm_is_accepted_and_changes_no_other_bit` | `fake-add` avec `gm` : appliqué, états de tous les autres corps égaux bit à bit à ceux du monde sans l'ajout |
//! | `a_spawned_meteor_with_a_gm_strikes_the_moon_and_merges` | `spawn-body` (masse connue) puis impact sur la Lune, fusion appliquée |

mod p5a_common;
mod p6c_common;
mod support;

use p5a_common::{Fixture, default_policy, kind, new_world, state_bits, state_json, t, tm_ids};
use pandora_events::EventOrigin;
use pandora_model::ObjectId;
use pandora_sim::constants::{DAY_S, GRAVITATIONAL_CONSTANT_M3_PER_KG_S2 as G};
use pandora_world::EventStatus;
use serde_json::json;

#[test]
fn a_test_mass_with_a_gm_is_accepted_and_changes_no_other_bit() {
    let fx = Fixture::load();
    let mut plain = new_world(&fx, 2, default_policy());
    let mut with_gm = new_world(&fx, 2, default_policy());
    let ids = tm_ids(&plain);
    let e = with_gm
        .submit(
            kind("fake-add"),
            t(10.0),
            json!({ "state": state_json(0.0), "gm": 1.0e10 }),
        )
        .unwrap();
    plain.advance_to(t(40.0)).unwrap();
    with_gm.advance_to(t(40.0)).unwrap();
    assert_eq!(with_gm.event_status(e), Some(EventStatus::Applied));
    with_gm.check_field_consistency().unwrap();
    let added: Vec<_> = tm_ids(&with_gm)
        .into_iter()
        .filter(|id| !ids.contains(id))
        .collect();
    assert_eq!(added.len(), 1, "une masse-test ajoutée");
    let gm = with_gm.objects().get(added[0]).unwrap().properties
        [&pandora_model::PropertyKey::new("gm")]
        .value_si;
    assert_eq!(gm, 1.0e10);
    // Tous les autres corps (14 massifs, 18 masses-tests) : mêmes bits.
    let mut compared = 0;
    for o in plain.objects().iter() {
        assert_eq!(
            state_bits(&plain, o.id),
            state_bits(&with_gm, o.id),
            "{:?}",
            o.id
        );
        compared += 1;
    }
    println!("GM de masse-test : {compared} corps identiques bit à bit à t+40 j");
    assert_eq!(compared, p5a_common::MASSIVE_BODIES + 18);
}

#[test]
fn a_spawned_meteor_with_a_gm_strikes_the_moon_and_merges() {
    use p6c_common::*;
    let objs = solar_scene();
    let moon = state_in(&objs, MOON);
    let start = add(moon.position_m, [0.0, 0.0, STRIKE_DISTANCE_M]);
    let velocity = sub(moon.velocity_m_per_s, [0.0, 0.0, STRIKE_SPEED_M_PER_S]);
    let mut w = world_of(objs, 1);
    let payload = json!({
        "object": 1u64 << 32, "kind": "meteor", "name": "Meteor", "region": 0,
        "mass_kg": 5.0e8, "radius_m": 50.0,
        "trajectory": { "frame": "barycentric",
            "state": { "position_m": start, "velocity_m_per_s": velocity } },
    });
    let spawn = w.submit(kind("spawn-body"), 0.0, payload).unwrap();
    let report = w.advance_to(DAY_S).unwrap();
    assert_eq!(w.event_status(spawn), Some(EventStatus::Applied));
    let impacts = simulation_events(&w);
    assert_eq!(impacts.len(), 1, "{impacts:?}");
    assert_eq!(impacts[0].origin, EventOrigin::Simulation);
    assert_eq!(report.contacts, vec![impacts[0].id]);
    assert_eq!(
        (
            impacts[0].payload["target"].as_u64(),
            impacts[0].payload["projectile"].as_u64()
        ),
        (Some(MOON), Some(1 << 32))
    );
    assert_eq!(
        quantity_of(&w, MOON, "gm"),
        Some(GM_MOON + G * 5.0e8),
        "fusion : μ = somme (masse connue du météore)"
    );
    assert!(
        w.objects().get(ObjectId(1 << 32)).is_none(),
        "météore absorbé"
    );
    w.check_field_consistency().unwrap();
    println!(
        "spawn-body puis impact à t_c = {:.3} s",
        impacts[0].epoch_tdb_s
    );
}
