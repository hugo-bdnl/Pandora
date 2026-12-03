//! Lot 1f d'E1.2, passe 5, M2 : l'édition d'un membre réexamine les masses-tests face à ce membre (R-2 b) et ne touche pas aux
//! entrées des membres non édités.
//!
//! | Test | Contrôle |
//! |---|---|
//! | `a_gm_edit_of_io_turns_a_nearby_test_mass_into_a_roche_entry` | masse-test à 1,4 `a_fluide` d'Io ; EF-16 : GM d'Io x 8 (`a_fluide` x 2) : un avertissement `(Io, masse-test)` à `t_e` |
//! | `an_edit_of_io_keeps_the_entry_of_europa_created_at_the_same_instant` | EF-16 sur Europe puis sur Io à `t_e` : l'entrée `(Europe, masse-test)` de `t_e` reste |
//! | `member_edit_entries_are_deterministic_and_replay` | 1, 2 et 6 fils, retours avant, à et après `t_e`, annulation de l'édition |

mod e12_1d_common;

use e12_1d_common::{T0_TDB_S, product_world};
use pandora_events::{EventKind, EventOrigin};
use pandora_model::{EventId, ObjectId, PropertyKey};
use pandora_sim::constants::{DAY_S, GRAVITATIONAL_CONSTANT_M3_PER_KG_S2};
use pandora_sim::tidal::fluid_roche_limit_m;
use pandora_world::World;
use serde_json::json;

const METEOR: ObjectId = ObjectId(pandora_data::FIRST_RUNTIME_OBJECT_ID);
const METEOR_MASS_KG: f64 = 1.0e6;
const METEOR_RADIUS_M: f64 = 10.0;
/// Distance de départ de la masse-test, en `a_fluide` d'avant l'édition.
const START_IN_ROCHE_UNITS: f64 = 1.4;
/// Facteur de GM de l'édition : `a_fluide` est multipliée par `GM_FACTOR^(1/3)` = 2.
const GM_FACTOR: f64 = 8.0;
/// `GM_FACTOR^(1/3)`.
const GM_FACTOR_CBRT: f64 = 2.0;

fn t(days: f64) -> f64 {
    T0_TDB_S + days * DAY_S
}

fn id_of(world: &World, name: &str) -> ObjectId {
    world
        .objects()
        .iter()
        .find(|o| o.name == name)
        .unwrap_or_else(|| panic!("corps {name}"))
        .id
}

fn quantity(world: &World, id: ObjectId, key: &str) -> f64 {
    world.objects().get(id).expect("objet").properties[&PropertyKey::new(key)].value_si
}

fn norm(a: [f64; 3]) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

fn hash_hex(world: &World) -> String {
    world
        .state_hash()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Avertissements `(instant, primaire, secondaire)` du journal, dans l'ordre du journal.
fn warnings(world: &World) -> Vec<(f64, u64, u64)> {
    world
        .event_log()
        .iter()
        .filter(|e| e.origin == EventOrigin::Simulation && e.kind.0 == "tidal-warning")
        .map(|e| {
            (
                e.epoch_tdb_s,
                e.payload["primary"].as_u64().expect("primaire"),
                e.payload["secondary"].as_u64().expect("secondaire"),
            )
        })
        .collect()
}

/// `a_fluide` de la masse-test autour de `moon`, avec le GM de `moon` multiplié par `factor`.
fn a_fluid_m(world: &World, moon: ObjectId, factor: f64) -> f64 {
    fluid_roche_limit_m(
        METEOR_RADIUS_M,
        factor * quantity(world, moon, "gm"),
        GRAVITATIONAL_CONSTANT_M3_PER_KG_S2 * METEOR_MASS_KG,
    )
}

/// Monde à `threads` fils, avec une masse-test posée à `t(5)` sur la vitesse de `moon`, à `START_IN_ROCHE_UNITS` `a_fluide` de
/// lui (côté extérieur à sa planète, `outward` : direction du x barycentrique). Avance jusqu'à `t_edit` et rend le monde.
fn world_with_test_mass(threads: usize, moon: &str, t_edit_s: f64) -> World {
    let t_s = t(5.0);
    let mut world = product_world(true, false, threads);
    world.advance_to(t_s).expect("avance");
    let id = id_of(&world, moon);
    let state = world.local_state_of(id, t_s).expect("lune");
    let d = START_IN_ROCHE_UNITS * a_fluid_m(&world, id, 1.0);
    let position: Vec<f64> = vec![
        state.position_m[0] + d,
        state.position_m[1],
        state.position_m[2],
    ];
    // Vitesse circulaire autour de la lune AVEC le GM édité, tangente (y) : pas de chute radiale, donc pas de contact prévu (R-3) une
    // fois le GM édité ; la masse-test reste à `d` de la lune pendant le court délai avant l'édition.
    let v_circular = (GM_FACTOR * quantity(&world, id, "gm") / d).sqrt();
    let velocity: Vec<f64> = vec![
        state.velocity_m_per_s[0],
        state.velocity_m_per_s[1] + v_circular,
        state.velocity_m_per_s[2],
    ];
    world
        .submit(
            EventKind("spawn-body".to_owned()),
            t_s,
            json!({
                "object": METEOR.0, "kind": "meteor", "name": "Tir", "region": 0,
                "mass_kg": METEOR_MASS_KG, "radius_m": METEOR_RADIUS_M,
                "trajectory": { "frame": "barycentric", "state": {
                    "position_m": position, "velocity_m_per_s": velocity } },
            }),
        )
        .expect("saisie");
    world.advance_to(t_edit_s).expect("avance");
    world
}

fn modify(
    world: &mut World,
    id: ObjectId,
    t_edit_s: f64,
    key: &str,
    value: f64,
    unit: &str,
) -> EventId {
    world
        .submit(
            EventKind("modify-body".to_owned()),
            t_edit_s,
            json!({ "object": id.0, "properties": [
                { "key": key, "value_si": value, "unit": unit } ] }),
        )
        .expect("édition")
}

/// Distance de la masse-test à `moon` à `t_s`.
fn distance_to(world: &World, moon: ObjectId, t_s: f64) -> f64 {
    let a = world
        .local_state_of(METEOR, t_s)
        .expect("masse-test")
        .position_m;
    let b = world.local_state_of(moon, t_s).expect("lune").position_m;
    norm([a[0] - b[0], a[1] - b[1], a[2] - b[2]])
}

/// Scène 1 : GM d'Io x 8 à `t_edit`.
fn io_scene(threads: usize) -> (World, EventId, f64) {
    let t_edit_s = t(5.0) + 300.0;
    let mut world = world_with_test_mass(threads, "Io", t_edit_s);
    let io = id_of(&world, "Io");
    let gm = GM_FACTOR * quantity(&world, io, "gm");
    let event = modify(&mut world, io, t_edit_s, "gm", gm, "M3PerS2");
    (world, event, t_edit_s)
}

/// Scène 2 : GM d'Europe x 8 puis rayon d'Io x 1,2, au même instant.
fn europa_scene(threads: usize) -> (World, EventId, f64) {
    let t_edit_s = t(5.0) + 300.0;
    let mut world = world_with_test_mass(threads, "Europa", t_edit_s);
    let (europa, io) = (id_of(&world, "Europa"), id_of(&world, "Io"));
    let gm = GM_FACTOR * quantity(&world, europa, "gm");
    let event = modify(&mut world, europa, t_edit_s, "gm", gm, "M3PerS2");
    let radius = 1.2 * quantity(&world, io, "radius");
    modify(&mut world, io, t_edit_s, "radius", radius, "M");
    (world, event, t_edit_s)
}

#[test]
fn a_gm_edit_of_io_turns_a_nearby_test_mass_into_a_roche_entry() {
    let (mut world, _, t_edit_s) = io_scene(2);
    let io = id_of(&world, "Io");
    world.advance_to(t_edit_s + 600.0).expect("avance");
    let found = warnings(&world);
    let d = distance_to(&world, io, t_edit_s);
    println!(
        "M2 Io : d = {d:.0} m, a_fluide avant {:.0} m, après {:.0} m ; avertissements {found:?}",
        a_fluid_m(&world, io, 1.0) / GM_FACTOR_CBRT,
        a_fluid_m(&world, io, 1.0),
    );
    // `quantity` lit le GM édité : `a_fluid_m(.., 1.0)` est celui d'après.
    let after = a_fluid_m(&world, io, 1.0);
    let before = after / GM_FACTOR_CBRT;
    assert!(
        d > before && d < after,
        "d = {d}, avant {before}, après {after}"
    );
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!((found[0].1, found[0].2), (io.0, METEOR.0));
    assert!(
        (found[0].0 - t_edit_s).abs() <= 1.0e-3,
        "à l'instant de l'édition : {}",
        found[0].0 - t_edit_s
    );
}

#[test]
fn an_edit_of_io_keeps_the_entry_of_europa_created_at_the_same_instant() {
    let (mut world, _, t_edit_s) = europa_scene(2);
    let europa = id_of(&world, "Europa");
    world.advance_to(t_edit_s + 600.0).expect("avance");
    let found = warnings(&world);
    let d = distance_to(&world, europa, t_edit_s);
    let after = a_fluid_m(&world, europa, 1.0);
    println!("M2 Europe : d = {d:.0} m, a_fluide après {after:.0} m ; avertissements {found:?}");
    assert!(d < after && d > after / GM_FACTOR_CBRT, "d = {d}");
    let of_europa: Vec<_> = found
        .iter()
        .filter(|w| (w.1, w.2) == (europa.0, METEOR.0))
        .collect();
    assert_eq!(of_europa.len(), 1, "{found:?}");
    assert!((of_europa[0].0 - t_edit_s).abs() <= 1.0e-3);
}

#[test]
fn member_edit_entries_are_deterministic_and_replay() {
    for scene in [io_scene as fn(usize) -> (World, EventId, f64), europa_scene] {
        let end_s = |t_edit_s: f64| t_edit_s + 600.0;
        let mut runs = Vec::new();
        for threads in [1, 2, 6] {
            let (mut world, _, t_edit_s) = scene(threads);
            world.advance_to(end_s(t_edit_s)).expect("avance");
            let found = warnings(&world);
            assert_eq!(found.len(), 1, "{threads} fils : {found:?}");
            runs.push((hash_hex(&world), found[0].0.to_bits()));
        }
        assert_eq!(runs[0], runs[1], "1 fil contre 2");
        assert_eq!(runs[0], runs[2], "1 fil contre 6");

        let (mut world, cause, t_edit_s) = scene(2);
        world.advance_to(end_s(t_edit_s)).expect("avance");
        let direct = hash_hex(&world);
        for back in [
            t(4.0),
            t(5.0) + 1.0,
            t_edit_s.next_down(),
            t_edit_s,
            t_edit_s + 60.0,
        ] {
            world.rewind_to(back).expect("retour");
            world.advance_to(end_s(t_edit_s)).expect("rejeu");
            assert_eq!(hash_hex(&world), direct, "retour à {} s", back - T0_TDB_S);
            let again = warnings(&world);
            assert_eq!(again.len(), 1, "retour à {} s", back - T0_TDB_S);
            assert_eq!(again[0].0.to_bits(), runs[0].1);
        }
        world.cancel(cause).expect("annulation");
        world
            .advance_to(end_s(t_edit_s))
            .expect("avance après l'annulation");
        assert!(
            warnings(&world).is_empty(),
            "sans l'édition, aucune entrée : {:?}",
            warnings(&world)
        );
    }
}

/// m-c : l'examen armé par l'édition d'Io vise Io par un indice virtuel (`n + décalage`) ; un corps massif ajouté au même instant
/// décale cet indice. L'entrée doit rester sur Io (pas sur le corps ajouté), et aucune autre n'apparaît.
#[test]
fn an_io_edit_then_a_massive_body_at_the_same_instant_keeps_the_entry_on_io() {
    let t_edit_s = t(5.0) + 300.0;
    let mut world = world_with_test_mass(2, "Io", t_edit_s);
    let io = id_of(&world, "Io");
    let gm = GM_FACTOR * quantity(&world, io, "gm");
    modify(&mut world, io, t_edit_s, "gm", gm, "M3PerS2");
    let sun = world.local_state_of(ObjectId(0), t_edit_s).expect("Soleil");
    let position: Vec<f64> = vec![
        sun.position_m[0],
        sun.position_m[1] + 5.0e11,
        sun.position_m[2],
    ];
    world
        .submit(
            EventKind("spawn-body".to_owned()),
            t_edit_s,
            json!({
                "object": ObjectId(pandora_data::FIRST_RUNTIME_OBJECT_ID + 1).0,
                "kind": "asteroid", "name": "Corps ajouté", "region": 0,
                "mass_kg": 2.0e16, "radius_m": 1.0e4,
                "trajectory": { "frame": "barycentric", "state": {
                    "position_m": position, "velocity_m_per_s": [0.0, 0.0, 0.0] } },
            }),
        )
        .expect("ajout d'un corps massif");
    world.advance_to(t_edit_s + 600.0).expect("avance");
    let found = warnings(&world);
    println!("m-c : avertissements {found:?}");
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!((found[0].1, found[0].2), (io.0, METEOR.0));
}
