//! Lot 1d d'E1.2, correctif B1 : un contact massif pendant que les cinq sous-systèmes sont vivants ne doit pas faire dépendre
//! l'état des lunes de la cadence des `advance_to` ni de la présence de masses-tests (ENF-08, EF-03, D7).
//!
//! Un corps massif créé près de la Terre la percute. Le même monde est mené à la cible en un seul `advance_to` et par pas de
//! 0,1 j : même hachage exigé, avec et sans masses-tests, et avec un événement d'utilisateur entre la coupe de couverture et
//! l'instant du contact.
//!
//! | Test | Contrôle |
//! |---|---|
//! | `a_massive_contact_gives_the_same_hash_for_any_cadence_without_test_masses` | un pas contre 0,1 j, sans masse-test |
//! | `a_massive_contact_gives_the_same_hash_for_any_cadence_with_test_masses` | idem avec les 10 000 masses-tests |
//! | `the_moons_at_the_contact_do_not_depend_on_the_test_masses` | l'état des lunes de Jupiter à la cible est le même avec et sans masses-tests |
//! | `a_user_event_between_the_coverage_cut_and_the_contact_keeps_the_cadence_independence` | événement entre la coupe et le contact |
//! | `a_target_just_after_the_contact_gives_the_same_hash_as_the_reference` | cible à `t_c + δ` (`need > t_c`) puis cible finale : même hachage, avec et sans masses-tests |

mod e12_1d_common;

use e12_1d_common::{IO, T0_TDB_S, hash_hex, product_world};
use pandora_events::{EventKind, EventOrigin};
use pandora_model::{ObjectId, PropertyKey};
use pandora_sim::constants::DAY_S;
use pandora_world::World;
use serde_json::json;

const EARTH: ObjectId = ObjectId(3);
/// Création du corps massif, jours après `T0_TDB_S`.
const SPAWN_DAYS: f64 = 1.0;
/// Cible commune des mondes, jours après `T0_TDB_S`.
const TARGET_DAYS: f64 = 3.0;

fn t(days: f64) -> f64 {
    T0_TDB_S + days * DAY_S
}

/// Un corps massif de 1e22 kg créé à 2e8 m de la Terre, lancé vers elle à 5 km/s.
fn spawn_on_earth(world: &mut World) {
    let t_e = t(SPAWN_DAYS);
    world.advance_to(t_e).expect("avance");
    let earth = world.local_state_of(EARTH, t_e).expect("Terre");
    let position = [
        earth.position_m[0] + 2.0e8,
        earth.position_m[1],
        earth.position_m[2],
    ];
    let velocity = [
        earth.velocity_m_per_s[0] - 5.0e3,
        earth.velocity_m_per_s[1],
        earth.velocity_m_per_s[2],
    ];
    world
        .submit(
            EventKind("spawn-body".to_owned()),
            t_e,
            json!({
                "object": 1_u64 << 32, "kind": "planet", "name": "Impacteur", "region": 0,
                "mass_kg": 1.0e22, "radius_m": 1.0e6,
                "trajectory": { "frame": "barycentric", "state": { "position_m": position, "velocity_m_per_s": velocity } },
            }),
        )
        .expect("saisie");
}

/// Mène le monde à la cible : `step_days` nul, un seul `advance_to` ; sinon par pas de `step_days`.
fn run(
    test_masses: bool,
    step_days: f64,
    extra: Option<(EventKind, f64, serde_json::Value)>,
) -> World {
    let mut world = product_world(true, test_masses, 2);
    spawn_on_earth(&mut world);
    if let Some((kind, at, payload)) = extra {
        world.submit(kind, at, payload).expect("événement");
    }
    if step_days == 0.0 {
        world.advance_to(t(TARGET_DAYS)).expect("avance");
    } else {
        let mut day = SPAWN_DAYS;
        while day < TARGET_DAYS {
            day = (day + step_days).min(TARGET_DAYS);
            world.advance_to(t(day)).expect("avance par pas");
        }
    }
    world
}

/// L'instant du contact massif au journal (premier événement de simulation après la création).
fn contact_time(world: &World) -> f64 {
    let found: Vec<_> = world
        .event_log()
        .iter()
        .filter(|e| e.origin == EventOrigin::Simulation && e.epoch_tdb_s > t(SPAWN_DAYS))
        .map(|e| (e.kind.0.clone(), e.epoch_tdb_s))
        .collect();
    println!("événements de simulation : {found:?}");
    found
        .iter()
        .find(|(kind, _)| kind != "dissolve-subsystem")
        .map(|(_, epoch)| *epoch)
        .expect("un contact massif doit avoir eu lieu")
}

fn io_state(world: &World) -> ([f64; 3], [f64; 3]) {
    let s = world.local_state_of(IO, t(TARGET_DAYS)).expect("Io");
    (s.position_m, s.velocity_m_per_s)
}

#[test]
fn a_massive_contact_gives_the_same_hash_for_any_cadence_without_test_masses() {
    let direct = run(false, 0.0, None);
    contact_time(&direct);
    for step in [0.1, 0.37] {
        assert_eq!(
            hash_hex(&run(false, step, None)),
            hash_hex(&direct),
            "pas de {step} j"
        );
    }
}

#[test]
fn a_massive_contact_gives_the_same_hash_for_any_cadence_with_test_masses() {
    let direct = run(true, 0.0, None);
    contact_time(&direct);
    for step in [0.1, 0.37] {
        assert_eq!(
            hash_hex(&run(true, step, None)),
            hash_hex(&direct),
            "pas de {step} j"
        );
    }
}

#[test]
fn the_moons_at_the_contact_do_not_depend_on_the_test_masses() {
    let without = io_state(&run(false, 0.0, None));
    let with = io_state(&run(true, 0.0, None));
    assert_eq!(without, with, "Io avec et sans masses-tests");
}

#[test]
fn a_user_event_between_the_coverage_cut_and_the_contact_keeps_the_cadence_independence() {
    let reference = run(false, 0.0, None);
    let t_c = contact_time(&reference);
    let earth_gm = {
        let earth = reference
            .objects()
            .iter()
            .find(|o| o.id == EARTH)
            .expect("Terre");
        earth.properties[&PropertyKey::new("gm")].value_si
    };
    for lead_s in [600.0, 3_000.0, 20_000.0] {
        let at = t_c - lead_s;
        assert!(at > t(SPAWN_DAYS), "l'événement suit la création");
        let event = || {
            (
                EventKind("modify-body".to_owned()),
                at,
                json!({ "object": EARTH.0, "properties": [{ "key": "gm", "value_si": 1.001 * earth_gm, "unit": "M3PerS2" }] }),
            )
        };
        let direct = hash_hex(&run(false, 0.0, Some(event())));
        for step in [0.1, 0.37] {
            assert_eq!(
                hash_hex(&run(false, step, Some(event()))),
                direct,
                "événement {lead_s} s avant le contact, pas de {step} j"
            );
        }
        if lead_s == 3_000.0 {
            // Avec les masses-tests, la coupe de couverture dépend aussi de leur bloc : même exigence.
            assert_eq!(
                hash_hex(&run(true, 0.1, Some(event()))),
                hash_hex(&run(true, 0.0, Some(event()))),
                "avec masses-tests, événement {lead_s} s avant le contact"
            );
        }
    }
}

/// Revue de B1 : une cible juste après le contact (`need > t_c`) ne doit pas changer l'histoire des lunes. Le monde avance à
/// `t_c - 1e3 s`, puis à `t_c + δ`, puis à la cible : même hachage que la référence en un seul `advance_to`.
///
/// Le cas qui motive la règle (pas de coupe `[t_s, need]` rejeté, pas intermédiaire qui dépend de `need`) n'est pas forcé : il
/// faudrait piloter l'intégrateur ; ce test couvre la cadence qui y mène.
#[test]
fn a_target_just_after_the_contact_gives_the_same_hash_as_the_reference() {
    for test_masses in [false, true] {
        let reference = run(test_masses, 0.0, None);
        let t_c = contact_time(&reference);
        let expected = hash_hex(&reference);
        for delta_s in [1.0, 60.0, 600.0] {
            let mut world = product_world(true, test_masses, 2);
            spawn_on_earth(&mut world);
            world
                .advance_to(t_c - 1.0e3)
                .expect("avance avant le contact");
            world
                .advance_to(t_c + delta_s)
                .expect("avance après le contact");
            world.advance_to(t(TARGET_DAYS)).expect("avance à la cible");
            assert_eq!(
                hash_hex(&world),
                expected,
                "masses-tests {test_masses}, cible à t_c + {delta_s} s"
            );
        }
    }
}
