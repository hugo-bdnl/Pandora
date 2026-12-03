//! Lot 1f d'E1.2, deuxième passe : corrections de la revue de l'astrophysicien sur la forme aplatie des planètes (EF-04 (4),
//! D104, lunes-et-aplatissement.md § 10).
//!
//! | Test | Contrôle |
//! |---|---|
//! | `an_edited_radius_scales_the_ellipsoid` | M1 : rayon de Saturne x2, météore au repos à 1,5 R : contact immédiat, calcul court |
//! | `the_shape_survives_the_removal_of_the_last_moon` | M2 : Titan retirée, météore sur l'axe polaire : même impact qu'avec Titan |

mod e12_1d_common;

use std::time::Instant;

use e12_1d_common::{T0_TDB_S, product_world, real};
use pandora_events::{EventKind, EventOrigin};
use pandora_model::ObjectId;
use pandora_sim::constants::DAY_S;
use pandora_world::solar_systems::systems_context;
use pandora_world::{EventStatus, World};
use serde_json::{Value, json};

const OBJECT_PLACEHOLDER: u64 = 1 << 32;
const SATURN: ObjectId = ObjectId(7);
const TITAN: ObjectId = ObjectId(18);
/// Rayon moyen de Saturne des données, m (`pck00011`).
const SATURN_MEAN_RADIUS_M: f64 = 58_232.0e3;

fn t(days: f64) -> f64 {
    T0_TDB_S + days * DAY_S
}

fn saturn_pole(t_tdb_s: f64) -> [f64; 3] {
    let (_, ds) = real();
    let context = systems_context(&ds).expect("contexte").expect("systèmes");
    let def = context
        .defs
        .iter()
        .find(|d| d.planet == SATURN)
        .expect("système de Saturne");
    def.pole.direction_at(t_tdb_s)
}

fn submit(world: &mut World, kind: &str, t_s: f64, payload: Value) -> pandora_model::EventId {
    world
        .submit(EventKind(kind.to_owned()), t_s, payload)
        .expect("événement")
}

/// Météore de 10 m au repos par rapport à Saturne, à `position_m` (ICRF relatif).
fn rest_meteor(position_m: [f64; 3]) -> Value {
    json!({
        "object": OBJECT_PLACEHOLDER, "kind": "meteor", "name": "Météore", "region": 0,
        "mass_kg": 1.0e6, "radius_m": 10.0,
        "trajectory": { "frame": "relative", "reference": SATURN.0, "state": {
            "position_m": position_m, "velocity_m_per_s": [0.0, 0.0, 0.0] } },
    })
}

/// Instant du premier impact sur Saturne, s'il y en a un.
fn first_impact_on_saturn(world: &World) -> Option<f64> {
    world
        .event_log()
        .iter()
        .find(|e| {
            e.origin == EventOrigin::Simulation
                && e.kind.0 == "impact"
                && e.payload["target"] == json!(SATURN.0)
        })
        .map(|e| e.epoch_tdb_s)
}

fn scale(v: [f64; 3], k: f64) -> [f64; 3] {
    v.map(|c| c * k)
}

#[test]
fn an_edited_radius_scales_the_ellipsoid() {
    let (t_modify, t_e) = (t(2.0), t(5.0));
    let mut world = product_world(true, false, 1);
    submit(
        &mut world,
        "modify-body",
        t_modify,
        json!({ "object": SATURN.0, "properties": [
            { "key": "radius", "value_si": 2.0 * SATURN_MEAN_RADIUS_M, "unit": "M" }] }),
    );
    // À 1,5 R des données : dans le rayon doublé, donc en contact dès la création.
    let position = scale([1.0, 0.0, 0.0], 1.5 * SATURN_MEAN_RADIUS_M);
    submit(&mut world, "spawn-body", t_e, rest_meteor(position));
    let started = Instant::now();
    world.advance_to(t(6.0)).expect("avance");
    let elapsed = started.elapsed().as_secs_f64();
    let impact = first_impact_on_saturn(&world).expect("un impact");
    println!(
        "M1 : impact à t_e + {} s, calcul {elapsed:.1} s",
        impact - t_e
    );
    assert!(impact - t_e < 1.0, "contact immédiat : {} s", impact - t_e);
    assert!(elapsed < 60.0, "calcul : {elapsed} s");
}

/// Impact d'un météore au repos à 56 000 km de Saturne sur l'axe polaire (entre `c` et `R_moyen`), créé à `t(5)` ; `remove_titan`
/// retire d'abord Titan (dissolution `last-moon-removed`). Rend `t_impact - t_e`.
fn polar_fall(remove_titan: bool) -> f64 {
    let t_e = t(5.0);
    let mut world = product_world(true, false, 1);
    if remove_titan {
        submit(
            &mut world,
            "remove-body",
            t(2.0),
            json!({ "object": TITAN.0 }),
        );
    }
    let position = scale(saturn_pole(t_e), 56_000.0e3);
    let spawn = submit(&mut world, "spawn-body", t_e, rest_meteor(position));
    world.advance_to(t(6.0)).expect("avance");
    assert_eq!(world.event_status(spawn), Some(EventStatus::Applied));
    first_impact_on_saturn(&world).expect("un impact") - t_e
}

#[test]
fn the_shape_survives_the_removal_of_the_last_moon() {
    let with_titan = polar_fall(false);
    let without_titan = polar_fall(true);
    println!("M2 : avec Titan {with_titan} s, sans Titan {without_titan} s");
    assert!(
        with_titan > 100.0,
        "chute sur l'ellipsoïde : {with_titan} s"
    );
    assert!(
        (with_titan - without_titan).abs() < 5.0,
        "avec {with_titan} s, sans {without_titan} s"
    );
}
