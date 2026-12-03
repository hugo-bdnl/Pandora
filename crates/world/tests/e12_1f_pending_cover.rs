//! Lot 1f d'E1.2, passe 4, m-A : un contact interne d'un système n'est pas manqué quand un autre contact est en attente.
//!
//! Scénario : Titan, lancée vers Saturne à 3 km/s (comme `e12_1f_ca113_members.rs`), touche Saturne à `t_ref` (oracle indépendant
//! `T_REF_MINUS_T_E_S`). Un astéroïde massif visé sur la Terre touche celle-ci `offset` secondes plus tard : le contact massif est
//! en attente quand la production du global s'arrête, avec le sous-système de Saturne en retard d'un pas sur lui. Sans la
//! couverture par pas naturels, la coupe `step_to` du sous-système traverse Saturne sans balayage : le contact de Titan n'est vu
//! qu'après la coupe, daté à l'instant du contact massif (jusqu'à `offset` secondes trop tard, et un limiteur de rencontre qui
//! traverse la planète par pas d'une milliseconde).
//!
//! | Test | Contrôle |
//! |---|---|
//! | `the_moon_contact_is_dated_at_its_own_instant_before_a_pending_massive_contact` | `TOL-24` contre l'oracle, ordre des deux impacts |
//! | `the_two_contacts_are_deterministic_and_replay` | 1, 2 et 6 fils, retours avant, à et après les contacts, annulation de l'événement de Titan |

mod e12_1d_common;

use e12_1d_common::{T0_TDB_S, product_world};
use pandora_events::{EventKind, EventOrigin};
use pandora_model::{EventId, ObjectId};
use pandora_sim::constants::DAY_S;
use pandora_world::World;
use serde_json::json;

const SATURN: ObjectId = ObjectId(7);
const TITAN: ObjectId = ObjectId(18);
const EARTH: ObjectId = ObjectId(3);
/// `TOL-24`, s.
const TOL_24_S: f64 = 10.0;
/// Oracle indépendant de `t_c - t_e` de la chute de Titan, s (`e12_1f_ca113_members.rs`).
const T_REF_MINUS_T_E_S: f64 = 162_963.168_230_19;
/// Retards de l'impact de l'astéroïde sur celui de Titan, s : dans le dernier pas du sous-système de Saturne (20 s et 50 s datent
/// le contact de Titan de l'instant du contact massif avant le correctif ; 100 s et 500 s non : le pas du sous-système finit avant).
const OFFSETS_S: [f64; 2] = [20.0, 50.0];

fn t(days: f64) -> f64 {
    T0_TDB_S + days * DAY_S
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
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

/// Les impacts du journal : `(instant, cible, projectile)`, dans l'ordre du journal.
fn impacts(world: &World) -> Vec<(f64, u64, u64)> {
    world
        .event_log()
        .iter()
        .filter(|e| e.origin == EventOrigin::Simulation && e.kind.0 == "impact")
        .map(|e| {
            (
                e.epoch_tdb_s,
                e.payload["target"].as_u64().expect("cible"),
                e.payload["projectile"].as_u64().expect("projectile"),
            )
        })
        .collect()
}

/// Monde à `threads` fils : à `t_e = t(5)`, Titan reçoit 3 km/s vers Saturne (si `with_titan`) et un astéroïde de 2e16 kg est visé
/// sur la Terre pour `t_e + T_REF + offset_s`. Rend le monde et l'événement de Titan.
fn setup(threads: usize, offset_s: f64, with_titan: bool) -> (World, Option<EventId>) {
    let t_e = t(5.0);
    let mut world = product_world(true, false, threads);
    world.advance_to(t_e).expect("avance");
    let titan_event = with_titan.then(|| {
        let (saturn, titan) = (
            world.local_state_of(SATURN, t_e).expect("Saturne"),
            world.local_state_of(TITAN, t_e).expect("Titan"),
        );
        let rel = sub(titan.position_m, saturn.position_m);
        let velocity: Vec<f64> = (0..3)
            .map(|k| saturn.velocity_m_per_s[k] - 3.0e3 * rel[k] / norm(rel))
            .collect();
        world
            .submit(
                EventKind("modify-body".to_owned()),
                t_e,
                json!({ "object": TITAN.0, "state": {
                    "position_m": titan.position_m, "velocity_m_per_s": velocity } }),
            )
            .expect("événement de Titan")
    });
    let payload = json!({
        "object": 1_u64 << 32, "kind": "asteroid", "name": "Astéroïde", "region": 0,
        "mass_kg": 2.0e16, "radius_m": 1.0e4,
        "trajectory": { "frame": "aimed", "target": EARTH.0,
            "impact_epoch_tdb_s": t_e + T_REF_MINUS_T_E_S + offset_s,
            "impact_speed_m_per_s": 20_000.0, "arrival_direction": [0.0, 0.0, -1.0],
            "impact_parameter": 0.0, "azimuth_rad": 0.0 },
    });
    world
        .submit(EventKind("spawn-body".to_owned()), t_e, payload)
        .expect("tir de l'astéroïde");
    (world, titan_event)
}

/// Cible commune : six heures après l'impact de Titan.
fn target_s() -> f64 {
    t(5.0) + T_REF_MINUS_T_E_S + 6.0 * 3600.0
}

#[test]
fn the_moon_contact_is_dated_at_its_own_instant_before_a_pending_massive_contact() {
    let t_ref = t(5.0) + T_REF_MINUS_T_E_S;
    for offset_s in OFFSETS_S {
        let (mut world, _) = setup(2, offset_s, true);
        world.advance_to(target_s()).expect("avance");
        let found = impacts(&world);
        assert_eq!(found.len(), 2, "décalage {offset_s} s : {found:?}");
        let (titan_impact, earth_impact) = (found[0], found[1]);
        assert_eq!(
            (titan_impact.1, titan_impact.2),
            (SATURN.0, TITAN.0),
            "Titan percute Saturne en premier"
        );
        assert_eq!(earth_impact.1, EARTH.0, "puis l'astéroïde percute la Terre");
        let (dt_titan, dt_earth) = (titan_impact.0 - t_ref, earth_impact.0 - t_ref);
        println!(
            "m-A, décalage {offset_s} s : t_Titan - t_ref = {dt_titan:e} s, t_Terre - t_ref = {dt_earth:.3} s"
        );
        assert!(
            dt_titan.abs() <= TOL_24_S,
            "TOL-24 : Titan datée {dt_titan} s après l'oracle (contact manqué sur le pas coupé)"
        );
        assert!(
            (dt_earth - offset_s).abs() <= TOL_24_S,
            "TOL-24 : impact de la Terre à {dt_earth} s de l'oracle de Titan, visé à {offset_s} s"
        );
        assert!(titan_impact.0 < earth_impact.0, "ordre des deux impacts");
    }
}

#[test]
fn the_two_contacts_are_deterministic_and_replay() {
    let offset_s = OFFSETS_S[1];
    let mut runs = Vec::new();
    for threads in [1, 2, 6] {
        let (mut world, _) = setup(threads, offset_s, true);
        world.advance_to(target_s()).expect("avance");
        let found = impacts(&world);
        assert_eq!(found.len(), 2, "{threads} fils : {found:?}");
        runs.push((
            hash_hex(&world),
            found.iter().map(|i| i.0.to_bits()).collect::<Vec<_>>(),
        ));
    }
    assert_eq!(runs[0], runs[1], "1 fil contre 2");
    assert_eq!(runs[0], runs[2], "1 fil contre 6");

    let (mut world, titan_event) = setup(2, offset_s, true);
    world.advance_to(target_s()).expect("avance");
    let direct = hash_hex(&world);
    let found = impacts(&world);
    let (t_titan, t_earth) = (found[0].0, found[1].0);
    for back in [
        t(4.0),
        t(5.0) + 1.0,
        t_titan.next_down(),
        t_titan,
        t_earth.next_down(),
        t_earth,
        t_earth + 600.0,
    ] {
        world.rewind_to(back).expect("retour");
        world.advance_to(target_s()).expect("rejeu");
        assert_eq!(hash_hex(&world), direct, "retour à {} s", back - T0_TDB_S);
        let replayed: Vec<u64> = impacts(&world).iter().map(|i| i.0.to_bits()).collect();
        assert_eq!(
            replayed,
            runs[0].1,
            "retour à {} s : instants",
            back - T0_TDB_S
        );
    }
    // Annulation de l'événement de Titan : le monde est celui qui n'a jamais eu la chute.
    world
        .cancel(titan_event.expect("événement"))
        .expect("annulation");
    world
        .advance_to(target_s())
        .expect("avance après l'annulation");
    let (mut fresh, _) = setup(2, offset_s, false);
    fresh.advance_to(target_s()).expect("avance");
    assert_eq!(hash_hex(&world), hash_hex(&fresh), "annulation");
    assert_eq!(impacts(&world).len(), 1, "seul l'impact de la Terre reste");
}
