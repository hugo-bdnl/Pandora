//! Lot 1d d'E1.2 : niveau `Analytic` d'un membre dans le monde du produit à 26 corps (ADR-0029 § 1, physique § 8).
//!
//! | Test | Contrôle |
//! |---|---|
//! | `the_product_world_goes_analytic_and_comes_back_to_subsystems` | N-corps (5 sous-systèmes) -> analytique -> N-corps : les cinq systèmes sont reformés |
//! | `in_the_analytic_level_a_moon_stays_on_its_planetocentric_conic` | Io reste à sa distance de Jupiter (conique planétocentrique), pas celle d'une orbite héliocentrique |
//! | `a_dissolved_system_goes_analytic_through_its_planet_and_is_not_reformed_with_edited_constants` | système dissous puis analytique : même hiérarchie que s'il était vivant ; retour N-corps : pas de sous-système si les constantes ont changé |
//! | `an_unbound_moon_still_refuses_the_analytic_level` | lune non liée à sa planète : changement de niveau ignoré, monde intact |

mod e12_1d_common;

use e12_1d_common::shifted::world_with_fast_io;
use e12_1d_common::{IO, JUPITER, T0_TDB_S, hash_hex, product_world};
use pandora_events::EventKind;
use pandora_model::{Fidelity, RegionId};
use pandora_sim::constants::DAY_S;
use pandora_world::{EventStatus, World};
use serde_json::json;

fn t(days: f64) -> f64 {
    T0_TDB_S + days * DAY_S
}

fn level(world: &mut World, level: Fidelity, days: f64) -> pandora_model::EventId {
    world
        .submit(
            EventKind("set-fidelity".to_owned()),
            t(days),
            json!({ "region": 0, "level": serde_json::to_value(level).expect("niveau") }),
        )
        .expect("changement de niveau")
}

fn distance(world: &World, a: pandora_model::ObjectId, b: pandora_model::ObjectId, at: f64) -> f64 {
    let (pa, pb) = (
        world.local_state_of(a, at).expect("état").position_m,
        world.local_state_of(b, at).expect("état").position_m,
    );
    (0..3)
        .map(|c| (pa[c] - pb[c]) * (pa[c] - pb[c]))
        .sum::<f64>()
        .sqrt()
}

#[test]
fn the_product_world_goes_analytic_and_comes_back_to_subsystems() {
    let mut world = product_world(true, false, 2);
    let (to_analytic, to_nbody) = (
        level(&mut world, Fidelity::Analytic, 20.0),
        level(&mut world, Fidelity::NBody, 60.0),
    );
    world.advance_to(t(10.0)).expect("avance");
    assert_eq!(world.live_subsystems(RegionId(0)), Some(5));
    world.advance_to(t(30.0)).expect("avance");
    assert_eq!(world.event_status(to_analytic), Some(EventStatus::Applied));
    assert_eq!(world.regions()[0].fidelity, Fidelity::Analytic);
    assert_eq!(world.live_subsystems(RegionId(0)), Some(0));
    world.advance_to(t(90.0)).expect("avance");
    assert_eq!(world.event_status(to_nbody), Some(EventStatus::Applied));
    assert_eq!(world.regions()[0].fidelity, Fidelity::NBody);
    assert_eq!(
        world.live_subsystems(RegionId(0)),
        Some(5),
        "les cinq systèmes sont reformés à la naissance de la région N-corps"
    );
    world.check_field_consistency().expect("champ cohérent");
    // Le retour en arrière puis le rejeu donnent les mêmes bits (ENF-08), niveaux compris.
    let direct = hash_hex(&world);
    world.rewind_to(t(30.0)).expect("retour");
    assert_eq!(world.regions()[0].fidelity, Fidelity::Analytic);
    world.advance_to(t(90.0)).expect("rejeu");
    assert_eq!(hash_hex(&world), direct);
}

#[test]
fn in_the_analytic_level_a_moon_stays_on_its_planetocentric_conic() {
    let mut world = product_world(true, false, 1);
    level(&mut world, Fidelity::Analytic, 5.0);
    world.advance_to(t(5.0)).expect("avance");
    let start = distance(&world, IO, JUPITER, t(5.0));
    let mut worst = 0.0_f64;
    for day in [6.0, 10.0, 40.0, 200.0, 1000.0] {
        let d = distance(&world, IO, JUPITER, t(day));
        worst = worst.max((d - start).abs() / start);
        // Io a e = 0,004 : sa distance à Jupiter reste à 1 % de l'orbite d'avant, jamais à celle d'une conique héliocentrique.
        assert!(
            (d - start).abs() <= 0.02 * start,
            "+{day} j : {d:e} m contre {start:e} m"
        );
    }
    println!("Io, distance à Jupiter en analytique : écart relatif maximal {worst:.2e}");
}

#[test]
fn a_dissolved_system_goes_analytic_through_its_planet_and_is_not_reformed_with_edited_constants() {
    // Un astéroïde massif créé sur une orbite circulaire de 3e9 m autour de Jupiter à +0,5 j : intrusion dans le système (EF-21,
    // ADR-0029 § 4), Jupiter est replié en un bloc à `t_e` (lot 1f : un retrait de lune ne replie plus le système, ce test
    // s'appuyait sur lui), ses lunes sont des corps du global ; GM d'Io doublé à +1 j (le GM d'un membre d'un système VIVANT garde le système, lot 1e :
    // `e12_1e_member_events.rs`). Analytique à +5 j : la hiérarchie est celle des données (Io autour de Jupiter), pas celle d'un Soleil primaire.
    // N-corps à +9 j : les constantes d'Io du magasin ne sont plus celles du jeu de données, Jupiter reste UN BLOC.
    let mut world = product_world(true, false, 1);
    let gm = world.objects().get(IO).expect("Io").properties
        [&pandora_model::PropertyKey::new("gm")]
        .value_si;
    let asteroid = json!({
        "object": 1_u64 << 32, "kind": "asteroid", "name": "Astéroïde", "region": 0,
        "mass_kg": 2.0e16, "radius_m": 1.0e4,
        "trajectory": { "frame": "relative", "reference": JUPITER.0, "state": {
            "position_m": [3.0e9, 0.0, 0.0], "velocity_m_per_s": [0.0, 6.5e3, 0.0] } },
    });
    world
        .submit(EventKind("spawn-body".to_owned()), t(0.5), asteroid)
        .expect("création de l'astéroïde");
    world
        .submit(
            EventKind("modify-body".to_owned()),
            t(1.0),
            json!({ "object": IO.0, "properties": [{ "key": "gm", "value_si": 2.0 * gm, "unit": "M3PerS2" }] }),
        )
        .expect("événement");
    let (to_analytic, to_nbody) = (
        level(&mut world, Fidelity::Analytic, 5.0),
        level(&mut world, Fidelity::NBody, 9.0),
    );
    world.advance_to(t(2.0)).expect("avance");
    assert_eq!(
        world.live_subsystems(RegionId(0)),
        Some(4),
        "Jupiter dissous"
    );
    world.advance_to(t(6.0)).expect("avance");
    assert_eq!(world.event_status(to_analytic), Some(EventStatus::Applied));
    let start = distance(&world, IO, JUPITER, t(6.0));
    for day in [7.0, 8.0] {
        let d = distance(&world, IO, JUPITER, t(day));
        assert!(
            (d - start).abs() <= 0.02 * start,
            "+{day} j : {d:e} contre {start:e}"
        );
    }
    world.advance_to(t(10.0)).expect("avance");
    assert_eq!(world.event_status(to_nbody), Some(EventStatus::Applied));
    assert_eq!(
        world.live_subsystems(RegionId(0)),
        Some(4),
        "quatre systèmes seulement : celui de Jupiter garde un GM d'Io hors du jeu de données"
    );
    world.check_field_consistency().expect("champ cohérent");
}

#[test]
fn an_unbound_moon_still_refuses_the_analytic_level() {
    let mut world = world_with_fast_io(2.0, 1);
    let before_hash;
    {
        world.advance_to(t(1.0)).expect("avance");
        before_hash = hash_hex(&world);
    }
    let e = level(&mut world, Fidelity::Analytic, 2.0);
    world.advance_to(t(2.0)).expect("avance");
    let skipped = world.event_status(e);
    assert!(
        matches!(skipped, Some(EventStatus::Skipped(ref r)) if r.key == "world-fidelity-unbound-orbit"),
        "{skipped:?}"
    );
    assert_ne!(hash_hex(&world), before_hash, "le monde a avancé");
    assert_eq!(world.regions()[0].fidelity, Fidelity::NBody);
}
