//! Lot P6c2, journal : retrait des impacts au retour arrière, cause annulée (D54), passé modifié, déterminisme, avance
//! en plusieurs morceaux (plan-p6.md § P6c2, tests d7, d9 à d12, d15).

mod p6c_common;

use p6c_common::*;
use pandora_model::{ObjectId, Unit};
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

/// Monde avancé à un jour, instant de l'impact, signature des événements de simulation, empreinte.
type Signature = (u64, String, String, u32);

fn reference() -> (f64, Vec<Signature>, [u8; 32]) {
    let mut w = meteor_world(1);
    w.advance_to(DAY_S).unwrap();
    let sims = simulation_events(&w);
    assert_eq!(sims.len(), 1);
    (
        sims[0].epoch_tdb_s,
        sims.iter().map(signature).collect(),
        w.state_hash(),
    )
}

#[test]
fn d7_a_rewind_before_the_contact_removes_the_impact_and_the_replay_restores_it() {
    let (t_c, sig, hash) = reference();
    let mut w = meteor_world(1);
    w.advance_to(DAY_S).unwrap();
    for back in [0.0, 0.5 * t_c, t_c - 100.0, 1.0] {
        w.rewind_to(back).unwrap();
        assert!(
            simulation_events(&w).is_empty(),
            "retour à {back} : plus d'impact"
        );
        assert!(
            w.objects().get(ObjectId(100)).is_some(),
            "la masse-test est de retour"
        );
        w.check_field_consistency().unwrap();
        w.advance_to(DAY_S).unwrap();
        let again: Vec<_> = simulation_events(&w).iter().map(signature).collect();
        assert_eq!(
            again, sig,
            "retour à {back} : même impact (époque en bits, charge)"
        );
        assert_eq!(w.state_hash(), hash, "retour à {back} : mêmes bits");
    }
    println!(
        "d7 : t_c = {t_c:.3} s, 3 retours arrière : impact retiré puis redétecté à l'identique"
    );
}

#[test]
fn d9_an_impact_cannot_be_cancelled() {
    let mut w = meteor_world(1);
    w.advance_to(DAY_S).unwrap();
    let id = simulation_events(&w)[0].id;
    assert!(matches!(w.cancel(id), Err(WorldError::EventNotCancellable(e)) if e == id));
    assert_eq!(w.event_status(id), Some(EventStatus::Applied));
}

#[test]
fn d10_cancelling_the_cause_removes_the_impact_and_cancelling_the_removal_restores_it() {
    let (t_c, sig, hash) = reference();
    let mut w = meteor_world(1);
    w.advance_to(DAY_S).unwrap();
    // Cause : la masse-test est retirée avant le contact.
    let removal = w
        .submit(kind("remove-body"), 0.5 * t_c, json!({ "object": 100 }))
        .unwrap();
    assert!(
        simulation_events(&w).is_empty(),
        "plus de contact sans la masse-test"
    );
    assert_eq!(w.event_status(removal), Some(EventStatus::Applied));
    w.cancel(removal).unwrap();
    w.advance_to(DAY_S).unwrap();
    let again: Vec<_> = simulation_events(&w).iter().map(signature).collect();
    assert_eq!(
        again, sig,
        "D54 : la cause annulée, l'impact revient identique"
    );
    assert_eq!(w.state_hash(), hash);
}

#[test]
fn d11_the_impact_is_identical_for_one_and_four_threads() {
    let run = |threads| {
        let mut w = meteor_world(threads);
        w.advance_to(DAY_S).unwrap();
        (
            simulation_events(&w)
                .iter()
                .map(signature)
                .collect::<Vec<_>>(),
            w.state_hash(),
        )
    };
    assert_eq!(run(1), run(4));
}

#[test]
fn d12_a_user_event_in_the_past_keeps_the_impact_and_matches_the_direct_run() {
    let (t_c, ..) = reference();
    let payload = json!({ "object": EARTH, "properties": [{ "key": "radius", "value_si": 6.0e6, "unit": "M" }] });
    // Direct : l'événement est saisi avant l'avance. Rejeu : saisi après l'impact (passé du monde).
    let mut direct = meteor_world(1);
    direct
        .submit(kind("modify-body"), t_c + 3600.0, payload.clone())
        .unwrap();
    direct.advance_to(DAY_S).unwrap();
    let mut replay = meteor_world(1);
    replay.advance_to(DAY_S).unwrap();
    replay
        .submit(kind("modify-body"), t_c + 3600.0, payload)
        .unwrap();
    let sigs = |w: &World| {
        simulation_events(w)
            .iter()
            .map(signature)
            .collect::<Vec<_>>()
    };
    assert_eq!(sigs(&direct).len(), 1);
    assert_eq!(sigs(&direct), sigs(&replay));
    assert_eq!(direct.state_hash(), replay.state_hash());
}

#[test]
fn d15_advancing_in_pieces_gives_the_same_bits_as_advancing_at_once() {
    let (t_c, sig, hash) = reference();
    for cuts in [
        vec![t_c - 1.0, DAY_S],
        vec![t_c, DAY_S],
        vec![t_c.next_up(), DAY_S],
        vec![0.25 * t_c, 0.5 * t_c, t_c + 10.0, DAY_S],
    ] {
        let mut w = meteor_world(1);
        for t in &cuts {
            w.advance_to(*t).unwrap();
        }
        let again: Vec<_> = simulation_events(&w).iter().map(signature).collect();
        assert_eq!(again, sig, "coupes {cuts:?}");
        assert_eq!(w.state_hash(), hash, "coupes {cuts:?}");
    }
}

#[test]
fn d18_advancing_to_the_current_instant_of_a_fresh_world_is_a_no_op() {
    let mut w = meteor_world(1);
    let before = w.state_hash();
    w.advance_to(0.0).unwrap();
    assert_eq!(w.state_hash(), before);
    assert!(simulation_events(&w).is_empty());
}
