//! Revue P6c2, point 6 : en région analytique, le GM d'un objet de rôle masse-test n'entre jamais dans une trajectoire
//! (ADR-0022 point 1 : il ne sert qu'aux contacts). `modify-body` couple `mass` et `gm` d'une masse-test (A5) : changer
//! la masse d'une masse-test ne change ni son orbite ni celle des autres.
//!
//! | Test | Preuve |
//! |---|---|
//! | `a_test_mass_mass_change_leaves_every_analytic_orbit_bit_identical` | `modify-body mass` : états égaux bit à bit à ceux du monde témoin sans l'événement |
//! | `a_spawned_test_mass_orbit_does_not_depend_on_its_mass` | `spawn-body` de masses 5e8 et 5e9 kg : mêmes états bit à bit |

mod p6c_common;

use std::sync::Arc;

use p6c_common::*;
use pandora_model::galactic::solar_system_origin;
use pandora_model::{Fidelity, ObjectId, ObjectStore, Region, RegionId, Unit};
use pandora_sim::constants::{AU_M, DAY_S, GM_SUN_M3_PER_S2};
use pandora_world::world::{RegionSlot, WorldConfig};
use pandora_world::{AnalyticRegion, World};
use serde_json::json;

fn analytic_world() -> World {
    let mut objs = solar_scene();
    let sun = objs[0].1;
    let orbit = circular(&sun, GM_SUN_M3_PER_S2, 2.0 * AU_M, 1.0);
    objs.push((
        object(
            100,
            "test_mass",
            None,
            &[("mass", 1.0e3, Unit::Kg), ("radius", 5.0, Unit::M)],
        ),
        orbit,
    ));
    let cats = categories();
    let store = objs.iter().fold(ObjectStore::empty(), |st, (o, _)| {
        st.with_object(o.clone(), &cats).expect("objet")
    });
    let gm = objs
        .iter()
        .map(|(o, _)| {
            if o.category.0 == "test_mass" {
                0.0
            } else {
                quantity_of_object(o, "gm")
            }
        })
        .collect();
    let states = objs.iter().map(|(_, s)| *s).collect();
    let slot = RegionSlot {
        region: Region {
            id: RegionId(0),
            name: "region-0".to_owned(),
            origin: solar_system_origin(),
            fidelity: Fidelity::Analytic,
            primary: Some(ObjectId(0)),
        },
        propagator: Box::new(AnalyticRegion::with_masses(0.0, 0, gm, states).expect("analytique")),
        locals: objs.iter().map(|(o, _)| o.id).collect(),
    };
    World::from_parts(
        cats,
        store,
        vec![slot],
        0.0,
        WorldConfig {
            snapshot_policy: pandora_world::snapshots::SnapshotPolicy::default(),
            threads: 1,
        },
    )
    .expect("monde analytique")
    .with_registries(Arc::new(pandora_content::builtin().expect("registres")))
}

fn quantity_of_object(o: &pandora_model::Object, key: &str) -> f64 {
    o.properties
        .get(&pandora_model::PropertyKey::new(key))
        .map_or(0.0, |q| q.value_si)
}

fn bits(w: &World, id: u64) -> Vec<u64> {
    let s = w
        .local_state_of(ObjectId(id), w.time_tdb_s())
        .expect("état");
    s.position_m
        .iter()
        .chain(&s.velocity_m_per_s)
        .map(|x| x.to_bits())
        .collect()
}

#[test]
fn a_test_mass_mass_change_leaves_every_analytic_orbit_bit_identical() {
    // Deux mondes avec un `modify-body mass` au même instant (la région est ré-ancrée dans les deux), masses différentes.
    let run = |mass_kg: f64| {
        let mut w = analytic_world();
        let e = w
            .submit(
                kind("modify-body"),
                1000.0,
                json!({ "object": 100, "properties": [{ "key": "mass", "value_si": mass_kg, "unit": "Kg" }] }),
            )
            .unwrap();
        w.advance_to(100.0 * DAY_S).unwrap();
        assert_eq!(w.event_status(e), Some(pandora_world::EventStatus::Applied));
        let gm = quantity_of(&w, 100, "gm").expect("gm couplé stocké");
        assert!(gm > 0.0);
        ([0, 1, 2, 100].map(|id| bits(&w, id)), gm)
    };
    let (small, gm_small) = run(1.0e9);
    let (large, gm_large) = run(1.0e24);
    assert_ne!(gm_small, gm_large);
    assert_eq!(small, large, "orbites indépendantes du GM de la masse-test");
}

#[test]
fn a_spawned_test_mass_orbit_does_not_depend_on_its_mass() {
    let run = |mass_kg: f64| {
        let mut w = analytic_world();
        let sun = w.local_state_of(ObjectId(0), 0.0).unwrap();
        let orbit = circular(&sun, GM_SUN_M3_PER_S2, 3.0 * AU_M, 2.0);
        let payload = json!({
            "object": 1u64 << 32, "kind": "meteor", "name": "Meteor", "region": 0,
            "mass_kg": mass_kg, "radius_m": 10.0,
            "trajectory": { "frame": "barycentric",
                "state": { "position_m": orbit.position_m, "velocity_m_per_s": orbit.velocity_m_per_s } },
        });
        w.submit(kind("spawn-body"), 1000.0, payload).unwrap();
        w.advance_to(100.0 * DAY_S).unwrap();
        (bits(&w, 1 << 32), bits(&w, 100))
    };
    assert_eq!(run(5.0e8), run(5.0e9));
}
