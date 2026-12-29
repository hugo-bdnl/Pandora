//! Une partie relue a le hachage (D7) de la partie en mémoire dès la relecture, y compris quand la grille vient d'être
//! ré-ancrée à l'instant enregistré (événement massif, réveil ou arrêt d'une avance longue, annulation interrompue) : le hachage
//! porte sur l'état à l'instant du monde, pas sur l'avance interne des intégrateurs.

mod p8b_common;

use p8b_common::*;
use pandora_data::FIRST_RUNTIME_OBJECT_ID;
use pandora_model::EventId;
use pandora_scenario::Settings;
use pandora_sim::constants::{DAY_S, JULIAN_YEAR_S};
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::{GameMeta, LONG_ADVANCE_KIND, ReplaySlice, World};
use serde_json::{Value, json};

const EARTH: u64 = 3;

fn reload(env: &Env, w: &World) -> World {
    let meta = GameMeta {
        app_version: "0.0.0-test".to_owned(),
        build_id: "test-build".to_owned(),
        settings: Settings {
            solar_1pn: true,
            warp_s_per_s: 86_400.0,
            paused: true,
        },
        view: None,
    };
    let file = w.to_game(&meta).expect("partie");
    let build = env.build(4, SnapshotPolicy::default());
    World::from_game(registries(), &build, &file, &[])
        .expect("rechargement")
        .0
}

fn submit(w: &mut World, k: &str, payload: Value) -> EventId {
    let id = w.submit(kind(k), w.time_tdb_s(), payload).expect("saisie");
    w.advance_to(w.time_tdb_s()).expect("application");
    id
}

fn earth_gm(value: f64) -> Value {
    json!({ "object": EARTH, "properties": [ { "key": "gm", "value_si": value, "unit": "M3PerS2" } ] })
}

/// Même hachage à la relecture, puis 30 jours après.
fn same_hash_from_the_reload(env: &Env, w: &mut World, label: &str) {
    let mut loaded = reload(env, w);
    assert_eq!(loaded.state_hash(), w.state_hash(), "{label} : relecture");
    let later = w.time_tdb_s() + 30.0 * DAY_S;
    w.advance_to(later).expect("suite");
    loaded.advance_to(later).expect("suite du relu");
    assert_eq!(loaded.state_hash(), w.state_hash(), "{label} : suite");
}

#[test]
fn a_world_never_advanced_reloads_at_the_same_hash() {
    let env = Env::load();
    let mut w = env.world(4);
    same_hash_from_the_reload(&env, &mut w, "monde neuf");
}

#[test]
fn a_game_saved_at_the_instant_of_a_massive_event_reloads_at_the_same_hash() {
    let env = Env::load();
    for (key, value, unit) in [("gm", 8.0e14, "M3PerS2"), ("radius", 7.0e6, "M")] {
        let mut w = env.world(4);
        w.advance_to(t0() + DAY_S).expect("avance");
        submit(
            &mut w,
            "modify-body",
            json!({ "object": EARTH,
                    "properties": [ { "key": key, "value_si": value, "unit": unit } ] }),
        );
        same_hash_from_the_reload(&env, &mut w, key);
    }
}

#[test]
fn a_game_saved_at_the_end_of_a_long_advance_reloads_at_the_same_hash() {
    let env = Env::load();
    let mut w = env.world(4);
    w.advance_to(t0() + DAY_S).expect("avance");
    submit(
        &mut w,
        "spawn-body",
        json!({ "object": FIRST_RUNTIME_OBJECT_ID, "kind": "asteroid", "name": "A", "region": 0,
                "mass_kg": 1.0e9, "radius_m": 100.0,
                "trajectory": { "frame": "barycentric", "state": {
                    "position_m": [4.0e11, 0.0, 0.0], "velocity_m_per_s": [0.0, 1.8e4, 0.0] } } }),
    );
    let until = w.time_tdb_s() + 101.0 * JULIAN_YEAR_S;
    w.submit(
        kind(LONG_ADVANCE_KIND),
        w.time_tdb_s(),
        json!({ "until_tdb_s": until, "follow_moons": false }),
    )
    .expect("saisie");
    w.advance_to(until).expect("avance longue");
    same_hash_from_the_reload(&env, &mut w, "avance longue");
}

/// Le monde relu a pour ancre l'instant enregistré : un événement saisi à cet instant ne passe pas par le même chemin.
#[test]
fn an_event_entered_right_after_a_reload_keeps_the_hash_through_the_next_one() {
    let env = Env::load();
    let mut first = env.world(4);
    first.advance_to(t0() + DAY_S).expect("avance");
    let mut w = reload(&env, &first);
    submit(
        &mut w,
        "modify-body",
        json!({ "object": EARTH,
                "properties": [ { "key": "gm", "value_si": 8.0e14, "unit": "M3PerS2" } ] }),
    );
    same_hash_from_the_reload(&env, &mut w, "événement après relecture");
}

/// « Arrêter ici » à l'instant même du départ : l'avance quitte le journal.
#[test]
fn a_long_advance_stopped_where_it_starts_keeps_the_hash() {
    let env = Env::load();
    for follow_moons in [true, false] {
        let mut w = env.world(4);
        w.advance_to(t0() + DAY_S).expect("avance");
        submit(&mut w, "modify-body", earth_gm(8.0e14));
        let until = w.time_tdb_s() + 101.0 * JULIAN_YEAR_S;
        let id = submit(
            &mut w,
            LONG_ADVANCE_KIND,
            json!({ "until_tdb_s": until, "follow_moons": follow_moons }),
        );
        w.stop_long_advance(id).expect("arrêt");
        same_hash_from_the_reload(&env, &mut w, "arrêt sur place");
    }
}

/// Bord d'un bloc de 32 j : redemander l'instant présent ne change pas le hachage.
#[test]
fn asking_twice_for_the_same_instant_keeps_the_hash() {
    let env = Env::load();
    let edge = t0() + 32.0 * DAY_S;
    let mut w = env.world(4);
    w.advance_to(edge).expect("avance");
    let once = w.state_hash();
    w.advance_to(edge).expect("même instant");
    assert_eq!(w.state_hash(), once);
    same_hash_from_the_reload(&env, &mut w, "bord de bloc");
}

#[test]
fn an_interrupted_cancel_leaves_the_hash_unchanged() {
    let env = Env::load();
    let mut w = env.world(4);
    w.advance_to(t0() + DAY_S).expect("avance");
    let first = submit(&mut w, "modify-body", earth_gm(8.0e14));
    w.advance_to(t0() + 3.0 * DAY_S).expect("avance");
    submit(&mut w, "modify-body", earth_gm(7.0e14));
    let before = w.state_hash();
    let stop = &mut |_| ReplaySlice {
        compute_s: 0.0,
        stop: true,
    };
    assert!(w.cancel_with_progress(first, stop).is_err());
    assert_eq!(w.state_hash(), before);
    same_hash_from_the_reload(&env, &mut w, "annulation interrompue");
}

/// Astéroïde créé juste après un événement massif, au même instant : la partie doit se rouvrir.
#[test]
fn an_asteroid_created_right_after_a_massive_event_reloads() {
    let env = Env::load();
    let mut w = env.world(4);
    w.advance_to(t0() + DAY_S).expect("avance");
    submit(&mut w, "modify-body", earth_gm(8.0e14));
    submit(
        &mut w,
        "spawn-body",
        json!({ "object": FIRST_RUNTIME_OBJECT_ID, "kind": "asteroid", "name": "A", "region": 0,
                "mass_kg": 1.0e9, "radius_m": 100.0,
                "trajectory": { "frame": "barycentric", "state": {
                    "position_m": [4.0e11, 0.0, 0.0], "velocity_m_per_s": [0.0, 1.8e4, 0.0] } } }),
    );
    same_hash_from_the_reload(&env, &mut w, "création après événement massif");
}
