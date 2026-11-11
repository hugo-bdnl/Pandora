//! Revue P6c2, point 7 : limites déclarées de `set_particle_props_at` vues du monde.
//!
//! (a) Événement daté avant l'instant du monde (rejeu depuis un snapshot) : rayon réduit qui supprime un contact déjà
//!     frozen dans le bloc validé en avance.
//! (b) Événement daté à l'instant du monde, alors que la région a déjà validé et gelé le contact d'après lui.
//! Dans les deux cas : ni panique ni état partiel ; le résultat égale celui d'un monde où l'événement était au journal
//! dès le départ.

mod p6c_common;

use p6c_common::*;
use pandora_model::Unit;
use pandora_sim::constants::DAY_S;
use pandora_world::{EventStatus, World};
use serde_json::json;

const HIT_RADIUS_M: f64 = 50.0;
const MISS_RADIUS_M: f64 = 1.0;

fn world_with_offset(b_m: f64) -> World {
    let mut objs = solar_scene();
    let strike = moon_strike(
        &objs,
        100,
        &[("mass", 5.0e8, Unit::Kg), ("radius", HIT_RADIUS_M, Unit::M)],
        b_m,
    );
    objs.push(strike);
    world_of(objs, 1)
}

fn impacts(b_m: f64, radius_m: f64) -> usize {
    let mut w = world_with_offset(b_m);
    w.submit(kind("modify-body"), 0.0, radius_event(radius_m))
        .unwrap();
    w.advance_to(DAY_S).unwrap();
    simulation_events(&w).len()
}

fn radius_event(r: f64) -> serde_json::Value {
    json!({ "object": 100, "properties": [{ "key": "radius", "value_si": r, "unit": "M" }] })
}

/// Décalage d'impact tel que le contact existe avec `HIT_RADIUS_M` et pas avec `MISS_RADIUS_M` (bissection).
fn grazing_offset_m() -> f64 {
    let edge = |radius_m: f64| {
        let (mut hit, mut miss) = (0.0, 4.0e6);
        for _ in 0..40 {
            let mid = 0.5 * (hit + miss);
            if impacts(mid, radius_m) > 0 {
                hit = mid
            } else {
                miss = mid
            }
        }
        hit
    };
    let (e_hit, e_miss) = (edge(HIT_RADIUS_M), edge(MISS_RADIUS_M));
    assert!(e_hit > e_miss, "{e_hit} > {e_miss}");
    println!(
        "bords : rayon {HIT_RADIUS_M} m -> b = {e_hit:.4} m ; rayon {MISS_RADIUS_M} m -> b = {e_miss:.4} m"
    );
    0.5 * (e_hit + e_miss)
}

fn t_contact(b_m: f64) -> f64 {
    let mut w = world_with_offset(b_m);
    w.advance_to(DAY_S).unwrap();
    simulation_events(&w)[0].epoch_tdb_s
}

fn witness(b_m: f64, t_e: f64) -> World {
    let w = witness_inner(b_m, t_e);
    println!("statuts du témoin : {:?}", w.event_statuses());
    w
}

fn witness_inner(b_m: f64, t_e: f64) -> World {
    let mut w = world_with_offset(b_m);
    w.submit(kind("modify-body"), t_e, radius_event(MISS_RADIUS_M))
        .unwrap();
    w.advance_to(DAY_S).unwrap();
    w
}

#[test]
fn a_radius_reduction_that_removes_a_frozen_contact_is_clean_in_both_limit_cases() {
    let b = grazing_offset_m();
    let t_c = t_contact(b);
    assert_eq!(
        impacts(b, MISS_RADIUS_M),
        0,
        "la masse-test de rayon réduit rate la Lune"
    );
    for (name, advance_to, t_e) in [
        ("(a) événement daté avant le monde", DAY_S, 0.5 * t_c),
        (
            "(b) événement à l'instant du monde, contact déjà gelé",
            t_c - 1000.0,
            t_c - 1000.0,
        ),
    ] {
        let reference = witness(b, t_e);
        println!(
            "{name} : témoin {:?} t_c={t_c} t_e={t_e}",
            simulation_events(&reference)
                .iter()
                .map(|e| e.epoch_tdb_s)
                .collect::<Vec<_>>()
        );
        assert!(simulation_events(&reference).is_empty());
        let mut w = world_with_offset(b);
        w.advance_to(advance_to).unwrap();
        let e = w
            .submit(kind("modify-body"), t_e, radius_event(MISS_RADIUS_M))
            .unwrap();
        let status = w.event_status(e);
        let result = w.advance_to(DAY_S);
        println!(
            "{name} : statut {status:?}, avance {:?}, impacts {}",
            result.as_ref().err(),
            simulation_events(&w).len()
        );
        result.unwrap();
        w.check_field_consistency().unwrap();
        assert_eq!(w.event_status(e), Some(EventStatus::Applied), "{name}");
        assert!(simulation_events(&w).is_empty(), "{name} : plus d'impact");
        assert_eq!(
            w.state_hash(),
            reference.state_hash(),
            "{name} : mêmes bits que le témoin"
        );
    }
}
