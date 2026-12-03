//! Lot 1f d'E1.2, deuxième passe, m2 : la confirmation des recouvrements au départ (`confirm_start_overlaps`) utilise le contact sur
//! l'ellipsoïde de la planète aplatie, pas la sphère de rayon moyen (lunes-et-aplatissement.md § 10).
//!
//! | Test | Contrôle |
//! |---|---|
//! | `a_test_mass_between_c_and_the_mean_radius_is_no_false_start_overlap` | météore entre `c` et `R_moyen` au-dessus du pôle de Saturne dissoute, un autre contact au même instant : pas de faux contact |

mod e12_1d_common;

use e12_1d_common::{T0_TDB_S, product_world, real};
use pandora_events::{EventKind, EventOrigin};
use pandora_model::ObjectId;
use pandora_sim::constants::DAY_S;
use pandora_world::World;
use pandora_world::solar_systems::systems_context;
use serde_json::{Value, json};

const OBJECT_PLACEHOLDER: u64 = 1 << 32;
const SATURN: ObjectId = ObjectId(7);
const CERES: ObjectId = ObjectId(11);
const TITAN: ObjectId = ObjectId(18);
const SATURN_MEAN_RADIUS_M: f64 = 58_232.0e3;
const SATURN_POLAR_M: f64 = 54_364.0e3;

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

fn rest_meteor(reference: ObjectId, position_m: [f64; 3]) -> Value {
    json!({
        "object": OBJECT_PLACEHOLDER, "kind": "meteor", "name": "Météore", "region": 0,
        "mass_kg": 1.0e6, "radius_m": 10.0,
        "trajectory": { "frame": "relative", "reference": reference.0, "state": {
            "position_m": position_m, "velocity_m_per_s": [0.0, 0.0, 0.0] } },
    })
}

fn first_impact_on(world: &World, target: ObjectId) -> Option<f64> {
    world
        .event_log()
        .iter()
        .find(|e| {
            e.origin == EventOrigin::Simulation
                && e.kind.0 == "impact"
                && e.payload["target"] == json!(target.0)
        })
        .map(|e| e.epoch_tdb_s)
}

#[test]
fn a_test_mass_between_c_and_the_mean_radius_is_no_false_start_overlap() {
    const { assert!(SATURN_POLAR_M < 56_000.0e3 && 56_000.0e3 < SATURN_MEAN_RADIUS_M) };
    let t_e = t(5.0);
    let mut world = product_world(true, false, 1);
    submit(
        &mut world,
        "remove-body",
        t(2.0),
        json!({ "object": TITAN.0 }),
    );
    let position = saturn_pole(t_e).map(|c| c * 56_000.0e3);
    submit(&mut world, "spawn-body", t_e, rest_meteor(SATURN, position));
    // Même instant : un second météore au repos à 1,5 R de Ceres, puis le rayon de Ceres doublé l'engloutit (recouvrement au
    // départ). La confirmation de ce contact passe en revue TOUTES les paires au départ, dont le météore polaire de Saturne.
    let ceres_radius_m = 469_700.0;
    submit(
        &mut world,
        "spawn-body",
        t_e,
        rest_meteor(CERES, [1.5 * ceres_radius_m, 0.0, 0.0]),
    );
    submit(
        &mut world,
        "modify-body",
        t_e,
        json!({ "object": CERES.0, "properties": [
            { "key": "radius", "value_si": 2.0 * ceres_radius_m, "unit": "M" }] }),
    );
    world.advance_to(t(6.0)).expect("avance");
    let impact = first_impact_on(&world, SATURN).expect("un impact");
    let ceres = first_impact_on(&world, CERES).map(|t_c| t_c - t_e);
    println!(
        "m2 : Saturne à t_e + {} s, Ceres à t_e + {ceres:?} s",
        impact - t_e
    );
    assert!(
        ceres.is_some_and(|d| d < 1.0),
        "le recouvrement de Ceres est un contact au départ"
    );
    assert!(
        impact - t_e > 100.0,
        "faux contact au départ : {} s",
        impact - t_e
    );
}
