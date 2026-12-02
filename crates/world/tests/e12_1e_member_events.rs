//! Lot 1e d'E1.2 : chemin définitif d'un événement utilisateur sur un membre de sous-système (ADR-0029 § 4, « Événement
//! utilisateur sur un membre » ; lunes-et-aplatissement.md § 6) et CA-134, volet monde.
//!
//! Chemin : coupe dure du global et du système à `t_e` ; les membres gardent leurs états absolus (sauf celui qu'on édite) ;
//! le barycentre et son GM sont recalculés ; le système est conservé tant qu'il reste lié ; sinon la rupture est une survenue
//! `HierarchyBreak` (contrôle à `t_e`), puis l'événement de simulation `dissolve-subsystem`, qui est la source de la notification
//! EF-45 (3b).
//!
//! | Test | Contrôle |
//! |---|---|
//! | `ca134_a_europa_above_the_escape_speed_is_reported_at_the_event` | CA-134 (a) : Europe à 1,01 `v_esc`, rupture `unbound` au journal à `t_e` |
//! | `ca134_b_charon_below_the_escape_speed_keeps_its_system_for_ten_years` | CA-134 (b) : Charon à 0,99 `v_esc`, aucune rupture ni dissolution sur 10 ans |
//! | `a_bound_state_edit_keeps_the_system_and_the_given_state` | système conservé, état saisi exact (EF-22), planète continue, barycentre recalculé |
//! | `a_gm_edit_on_a_member_keeps_the_system` | EF-16 (masse) sur une lune : système conservé, GM du global = somme |
//! | `a_gm_edit_on_a_planet_member_keeps_the_system` | GM de la planète d'un système (valeur du script CA-23) : système conservé |
//! | `a_radius_edit_on_a_member_is_kept_by_the_system_and_by_the_game_file` | EF-16 (rayon) : rayon du membre conservé, rechargement identique |
//! | `a_break_at_the_event_instant_survives_a_stop_and_a_reload_at_that_instant` | avance arrêtée à `t_e`, partie rechargée : même rupture, mêmes bits |
//! | `rewind_then_replay_after_a_member_event_is_bit_identical` | CA-106 : retour avant et après l'événement, mêmes bits |
//! | `a_game_saved_after_a_member_event_reloads_to_the_same_hash` | ADR-0027 : partie sauvegardée après l'événement, même hachage |
//! | `a_member_event_has_the_same_hash_at_one_and_at_several_threads` | m3 : Europe à 1,01 `v_esc` et `SetGm` d'Io, même hachage à 1, 2, 3 et 6 fils |
//! | `cancelling_a_member_event_returns_bit_for_bit_to_the_state_without_it` | m3 : `World::cancel` d'un événement sur un membre : état d'un monde qui ne l'a jamais eu |
//! | `a_planet_gm_edit_survives_a_rewind_and_a_reload_with_the_same_hash` | A2 : le modèle du système suit le GM de la planète au retour en arrière et au rechargement |

mod e12_1d_common;

use std::sync::Arc;

use e12_1d_common::{JUPITER, T0_TDB_S, hash_hex, product_world, real};
use pandora_events::{EventKind, EventOrigin};
use pandora_model::galactic::solar_system_origin;
use pandora_model::{ObjectId, PropertyKey, RegionId};
use pandora_scenario::Settings;
use pandora_sim::constants::{DAY_S, JULIAN_YEAR_S};
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::{EventStatus, GameMeta, SolarBuild, World, WorldConfig};
use serde_json::{Value, json};

const IO: ObjectId = ObjectId(14);
const EUROPA: ObjectId = ObjectId(15);
const PLUTO: ObjectId = ObjectId(10);
const CHARON: ObjectId = ObjectId(25);

fn t(days: f64) -> f64 {
    T0_TDB_S + days * DAY_S
}

fn gm_of(world: &World, id: ObjectId) -> f64 {
    world.objects().get(id).expect("objet").properties[&PropertyKey::new("gm")].value_si
}

/// Événements de simulation `dissolve-subsystem` du journal : `(instant, charge)`.
fn dissolutions(world: &World) -> Vec<(f64, Value)> {
    world
        .event_log()
        .iter()
        .filter(|e| e.kind.0 == "dissolve-subsystem" && e.origin == EventOrigin::Simulation)
        .map(|e| (e.epoch_tdb_s, e.payload.clone()))
        .collect()
}

/// État de `moon` porté à `k` fois la vitesse de libération de sa planète (vitesse planétocentrique, direction de la vitesse
/// courante), lu à `t_e` ; rend la charge utile de `modify-body`.
fn escape_payload(world: &World, planet: ObjectId, moon: ObjectId, t_e: f64, k: f64) -> Value {
    let p = world.local_state_of(planet, t_e).expect("planète");
    let m = world.local_state_of(moon, t_e).expect("lune");
    let r: [f64; 3] = std::array::from_fn(|c| m.position_m[c] - p.position_m[c]);
    let v: [f64; 3] = std::array::from_fn(|c| m.velocity_m_per_s[c] - p.velocity_m_per_s[c]);
    let norm = |a: [f64; 3]| (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
    let mu = gm_of(world, planet) + gm_of(world, moon);
    let v_esc = (2.0 * mu / norm(r)).sqrt();
    let speed = norm(v);
    let velocity: Vec<f64> = (0..3)
        .map(|c| p.velocity_m_per_s[c] + k * v_esc * v[c] / speed)
        .collect();
    json!({
        "object": moon.0,
        "state": { "position_m": m.position_m, "velocity_m_per_s": velocity },
    })
}

/// Rapport `|v_planétocentrique| / v_esc` d'une lune à `t_e` (lu APRÈS l'événement quand il est appliqué à `t_e`).
fn escape_ratio(world: &World, planet: ObjectId, moon: ObjectId, at: f64) -> f64 {
    let p = world.local_state_of(planet, at).expect("planète");
    let m = world.local_state_of(moon, at).expect("lune");
    let norm = |a: [f64; 3]| (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
    let r = norm(std::array::from_fn(|c| m.position_m[c] - p.position_m[c]));
    let v = norm(std::array::from_fn(|c| {
        m.velocity_m_per_s[c] - p.velocity_m_per_s[c]
    }));
    let mu = gm_of(world, planet) + gm_of(world, moon);
    v / (2.0 * mu / r).sqrt()
}

fn submit_modify(world: &mut World, t_e: f64, payload: Value) -> pandora_model::EventId {
    world
        .submit(EventKind("modify-body".to_owned()), t_e, payload)
        .expect("événement")
}

#[test]
fn ca134_a_europa_above_the_escape_speed_is_reported_at_the_event() {
    let mut world = product_world(true, false, 1);
    world.advance_to(t(5.0)).expect("avance");
    let payload = escape_payload(&world, JUPITER, EUROPA, t(5.0), 1.01);
    let id = submit_modify(&mut world, t(5.0), payload);
    world.advance_to(t(8.0)).expect("avance après l'événement");
    assert_eq!(world.event_status(id), Some(EventStatus::Applied));
    let k = escape_ratio(&world, JUPITER, EUROPA, t(5.0));
    assert!((k - 1.01).abs() < 1.0e-4, "Europe à {k} v_esc");
    let found = dissolutions(&world);
    assert_eq!(found.len(), 1, "une rupture au journal : {found:?}");
    assert_eq!(found[0].1["system"], json!(JUPITER.0));
    assert_eq!(found[0].1["motif"], json!("unbound"));
    // Le critère est vrai à `t_e` : la survenue est à `t_e` (ADR-0029 § 4, contrôle des déclencheurs à `t_e`), très en deçà de
    // la seconde réelle à 1 an/s de CA-134 (a) (1 s réelle = 1 an simulé).
    let delay_s = found[0].0 - t(5.0);
    println!(
        "CA134A k={k:.6} v_esc rupture={} à {delay_s} s de l'événement",
        found[0].1
    );
    assert!(
        (0.0..=1.0).contains(&delay_s),
        "rupture à {delay_s} s de l'événement"
    );
    assert!(delay_s < JULIAN_YEAR_S);
    // Le monde continue : le système est replié, Jupiter et Europe se lisent.
    assert_eq!(world.live_subsystems(RegionId(0)), Some(4));
    for id in [JUPITER, EUROPA] {
        assert!(
            world
                .local_state_of(id, t(8.0))
                .expect("état")
                .position_m
                .iter()
                .all(|c| c.is_finite())
        );
    }
}

#[test]
fn ca134_b_charon_below_the_escape_speed_keeps_its_system_for_ten_years() {
    let mut world = product_world(true, false, 1);
    world.advance_to(t(5.0)).expect("avance");
    let payload = escape_payload(&world, PLUTO, CHARON, t(5.0), 0.99);
    let id = submit_modify(&mut world, t(5.0), payload);
    let end = T0_TDB_S + 10.0 * JULIAN_YEAR_S;
    world.advance_to(end).expect("dix ans");
    assert_eq!(world.event_status(id), Some(EventStatus::Applied));
    // Le cas n'est pas vacant : l'événement a bien porté Charon à 0,99 `v_esc` (lu à `t_e`, état d'après l'événement).
    let mut probe = product_world(true, false, 1);
    probe.advance_to(t(5.0)).expect("avance");
    let payload = escape_payload(&probe, PLUTO, CHARON, t(5.0), 0.99);
    submit_modify(&mut probe, t(5.0), payload);
    probe.advance_to(t(5.0) + 60.0).expect("après l'événement");
    let k = escape_ratio(&probe, PLUTO, CHARON, t(5.0) + 60.0);
    println!("CA134B k={k:.6} v_esc à t_e + 60 s, 10 ans sans rupture");
    assert!((0.985..0.995).contains(&k), "Charon à {k} v_esc");
    assert!(
        dissolutions(&world).is_empty(),
        "aucune rupture sur 10 ans : {:?}",
        dissolutions(&world)
    );
    assert_eq!(
        world.live_subsystems(RegionId(0)),
        Some(5),
        "le système de Pluton reste vivant (aucune dissolution à vide)"
    );
}

#[test]
fn a_bound_state_edit_keeps_the_system_and_the_given_state() {
    let mut world = product_world(true, false, 1);
    world.advance_to(t(5.0)).expect("avance");
    let before_planet = world.local_state_of(JUPITER, t(5.0)).expect("Jupiter");
    // Io avec 1 % de vitesse en plus : lié, loin de toute rupture.
    let io = world.local_state_of(IO, t(5.0)).expect("Io");
    let velocity: Vec<f64> = io.velocity_m_per_s.iter().map(|c| c * 1.01).collect();
    let id = submit_modify(
        &mut world,
        t(5.0),
        json!({ "object": IO.0, "state": { "position_m": io.position_m, "velocity_m_per_s": velocity } }),
    );
    world.advance_to(t(6.0)).expect("avance");
    assert_eq!(world.event_status(id), Some(EventStatus::Applied));
    assert!(dissolutions(&world).is_empty(), "aucune rupture");
    assert_eq!(
        world.live_subsystems(RegionId(0)),
        Some(5),
        "système conservé"
    );
    // EF-22 : l'état saisi est celui que l'on lit à `t_e` (au rayon d'arrondi de `r_B + rho`, TOL-69).
    let after = world.local_state_of(IO, t(5.0)).expect("Io");
    for (c, v) in velocity.iter().enumerate() {
        assert!(
            (after.position_m[c] - io.position_m[c]).abs() <= 1.0e-3,
            "position {c}"
        );
        assert!(
            (after.velocity_m_per_s[c] - v).abs() <= 1.0e-9,
            "vitesse {c}"
        );
    }
    // La planète ne change pas d'état à `t_e` : seul son rho (donc le barycentre) bouge.
    let planet = world.local_state_of(JUPITER, t(5.0)).expect("Jupiter");
    for c in 0..3 {
        assert!(
            (planet.position_m[c] - before_planet.position_m[c]).abs() <= 1.0e-3,
            "Jupiter position {c}"
        );
        assert!(
            (planet.velocity_m_per_s[c] - before_planet.velocity_m_per_s[c]).abs() <= 1.0e-9,
            "Jupiter vitesse {c}"
        );
    }
    // Après l'événement, Io reste une lune de Jupiter : à quelques rayons joviens, des millions de kilomètres.
    let later = world.local_state_of(IO, t(6.0)).expect("Io");
    let jupiter = world.local_state_of(JUPITER, t(6.0)).expect("Jupiter");
    let d: f64 = (0..3)
        .map(|c| {
            let d = later.position_m[c] - jupiter.position_m[c];
            d * d
        })
        .sum::<f64>()
        .sqrt();
    assert!((3.0e8..6.0e8).contains(&d), "distance Io-Jupiter {d} m");
}

#[test]
fn a_gm_edit_on_a_member_keeps_the_system() {
    let mut world = product_world(true, false, 1);
    let gm = gm_of(&world, IO);
    let payload = json!({ "object": IO.0, "properties": [{ "key": "gm", "value_si": 2.0 * gm, "unit": "M3PerS2" }] });
    let id = submit_modify(&mut world, t(5.0), payload);
    world.advance_to(t(20.0)).expect("avance");
    assert_eq!(world.event_status(id), Some(EventStatus::Applied));
    assert_eq!(
        world.live_subsystems(RegionId(0)),
        Some(5),
        "le système est conservé"
    );
    assert!(dissolutions(&world).is_empty());
    assert_eq!(gm_of(&world, IO), 2.0 * gm);
    world
        .check_field_consistency()
        .expect("champ massif cohérent (état, table, gabarit, magasin)");
}

#[test]
fn a_radius_edit_on_a_member_is_kept_by_the_system_and_by_the_game_file() {
    let mut world = product_world(true, false, 1);
    let radius =
        world.objects().get(IO).expect("Io").properties[&PropertyKey::new("radius")].value_si;
    let payload = json!({ "object": IO.0, "properties": [{ "key": "radius", "value_si": 3.0 * radius, "unit": "M" }] });
    let id = submit_modify(&mut world, t(5.0), payload);
    world.advance_to(t(8.0)).expect("avance");
    assert_eq!(world.event_status(id), Some(EventStatus::Applied));
    assert_eq!(world.live_subsystems(RegionId(0)), Some(5));
    world
        .check_field_consistency()
        .expect("champ massif cohérent");
    let loaded = reload(&world, 2);
    assert_eq!(hash_hex(&loaded), hash_hex(&world));
    loaded
        .check_field_consistency()
        .expect("champ massif cohérent après rechargement");
}

#[test]
fn rewind_then_replay_after_a_member_event_is_bit_identical() {
    let mut world = product_world(true, false, 1);
    world.advance_to(t(5.0)).expect("avance");
    let payload = escape_payload(&world, JUPITER, EUROPA, t(5.0), 1.01);
    submit_modify(&mut world, t(5.0), payload);
    world.advance_to(t(20.0)).expect("avance");
    let direct = hash_hex(&world);
    let journal = dissolutions(&world);
    assert_eq!(journal.len(), 1);
    for back in [1.0, 5.0, 12.0] {
        world.rewind_to(t(back)).expect("retour");
        world.advance_to(t(20.0)).expect("rejeu");
        assert_eq!(hash_hex(&world), direct, "retour à +{back} j puis rejeu");
        assert_eq!(dissolutions(&world), journal, "journal après +{back} j");
    }
}

fn game_meta() -> GameMeta {
    GameMeta {
        app_version: "0.0.0-test".to_owned(),
        build_id: "test-build".to_owned(),
        settings: Settings {
            solar_1pn: true,
            warp_s_per_s: 86_400.0,
            paused: true,
        },
        view: None,
    }
}

/// Charge la partie de `world` dans un monde neuf construit des mêmes données.
fn reload(world: &World, threads: usize) -> World {
    let (root, ds) = real();
    let build = SolarBuild {
        root: &root,
        ds: &ds,
        test_masses: None,
        origin: solar_system_origin(),
        cfg: WorldConfig {
            snapshot_policy: SnapshotPolicy::default(),
            threads,
        },
    };
    let file = world.to_game(&game_meta()).expect("partie");
    let registries = Arc::new(pandora_content::builtin().expect("registres livrés"));
    World::from_game(registries, &build, &file, &[])
        .expect("chargement")
        .0
}

#[test]
fn a_game_saved_after_a_member_event_reloads_to_the_same_hash() {
    let mut world = product_world(true, false, 2);
    world.advance_to(t(5.0)).expect("avance");
    let io = world.local_state_of(IO, t(5.0)).expect("Io");
    let velocity: Vec<f64> = io.velocity_m_per_s.iter().map(|c| c * 1.01).collect();
    submit_modify(
        &mut world,
        t(5.0),
        json!({ "object": IO.0, "state": { "position_m": io.position_m, "velocity_m_per_s": velocity } }),
    );
    let gm = gm_of(&world, EUROPA);
    submit_modify(
        &mut world,
        t(6.0),
        json!({ "object": EUROPA.0, "properties": [{ "key": "gm", "value_si": 1.5 * gm, "unit": "M3PerS2" }] }),
    );
    world.advance_to(t(8.0)).expect("avance");
    assert_eq!(world.live_subsystems(RegionId(0)), Some(5));
    let mut loaded = reload(&world, 2);
    assert_eq!(
        hash_hex(&loaded),
        hash_hex(&world),
        "hachage au rechargement"
    );
    assert_eq!(loaded.live_subsystems(RegionId(0)), Some(5));
    world.advance_to(t(20.0)).expect("avance du monde vivant");
    loaded
        .advance_to(t(20.0))
        .expect("avance du monde rechargé");
    assert_eq!(hash_hex(&loaded), hash_hex(&world), "hachage 12 j après");
}

#[test]
fn a_break_at_the_event_instant_survives_a_stop_and_a_reload_at_that_instant() {
    // L'avance s'arrête EXACTEMENT à `t_e` : la rupture de l'événement est journalisée à `t_e`, que le monde soit rechargé à cet
    // instant ou non (la rupture est une fonction de l'état à `t_e`, jamais de la cadence des avances, EF-03).
    let mut direct = product_world(true, false, 2);
    direct.advance_to(t(5.0)).expect("avance");
    let payload = escape_payload(&direct, JUPITER, EUROPA, t(5.0), 1.01);
    submit_modify(&mut direct, t(5.0), payload.clone());
    direct.advance_to(t(5.0)).expect("jusqu'à t_e inclus");
    let mut loaded = reload(&direct, 2);
    direct.advance_to(t(9.0)).expect("avance");
    loaded.advance_to(t(9.0)).expect("avance du monde rechargé");
    assert_eq!(dissolutions(&direct).len(), 1);
    assert_eq!(dissolutions(&loaded), dissolutions(&direct));
    assert_eq!(hash_hex(&loaded), hash_hex(&direct));
    // Même histoire qu'une avance d'un seul tenant.
    let mut straight = product_world(true, false, 2);
    straight.advance_to(t(5.0)).expect("avance");
    submit_modify(&mut straight, t(5.0), payload);
    straight.advance_to(t(9.0)).expect("avance");
    assert_eq!(dissolutions(&straight), dissolutions(&direct));
    assert_eq!(hash_hex(&straight), hash_hex(&direct));
}

#[test]
fn a_gm_edit_on_a_planet_member_keeps_the_system() {
    // Jupiter est le membre 0 de son système : son GM est celui de la planète effective. Valeur du script CA-23 (+ 400 j).
    let mut world = product_world(true, false, 1);
    let id = submit_modify(
        &mut world,
        t(400.0),
        json!({ "object": JUPITER.0, "properties": [{ "key": "gm", "value_si": 1.279_798_917_410_000_2e17, "unit": "M3PerS2" }] }),
    );
    world.advance_to(t(420.0)).expect("avance");
    assert_eq!(
        world.event_status(id),
        Some(EventStatus::Applied),
        "{:?}",
        world.event_status(id)
    );
    assert_eq!(world.live_subsystems(RegionId(0)), Some(5));
    assert_eq!(gm_of(&world, JUPITER), 1.279_798_917_410_000_2e17);
    world.check_field_consistency().expect("champ cohérent");
}

#[test]
fn a_gm_edit_on_a_planet_member_after_a_fidelity_round_trip_keeps_the_system() {
    // Script de CA-23 : niveau Figé à +200 j, N-corps à +260 j (les systèmes sont reformés à la naissance de la région), puis le
    // GM de Jupiter à +400 j.
    let mut world = product_world(true, false, 1);
    for (day, level) in [(200.0, "Frozen"), (260.0, "NBody")] {
        world
            .submit(
                EventKind("set-fidelity".to_owned()),
                t(day),
                json!({ "region": 0, "level": level }),
            )
            .expect("niveau");
    }
    let id = submit_modify(
        &mut world,
        t(400.0),
        json!({ "object": JUPITER.0, "properties": [{ "key": "gm", "value_si": 1.279_798_917_410_000_2e17, "unit": "M3PerS2" }] }),
    );
    world.advance_to(t(420.0)).expect("avance");
    assert_eq!(world.live_subsystems(RegionId(0)), Some(5));
    assert_eq!(
        world.event_status(id),
        Some(EventStatus::Applied),
        "{:?}",
        world.event_status(id)
    );
}

/// Monde à `t(5)` avec, selon `which`, l'événement d'Europe à 1,01 `v_esc` (0) ou le `SetGm` d'Io (1), avancé jusqu'à `t(9)`.
fn member_event_world(which: usize, threads: usize) -> World {
    let mut world = product_world(true, false, threads);
    world.advance_to(t(5.0)).expect("avance");
    let payload = if which == 0 {
        escape_payload(&world, JUPITER, EUROPA, t(5.0), 1.01)
    } else {
        let gm = gm_of(&world, IO);
        json!({ "object": IO.0, "properties": [{ "key": "gm", "value_si": 2.0 * gm, "unit": "M3PerS2" }] })
    };
    submit_modify(&mut world, t(5.0), payload);
    world.advance_to(t(9.0)).expect("avance");
    world
}

#[test]
fn a_member_event_has_the_same_hash_at_one_and_at_several_threads() {
    for which in [0, 1] {
        let reference = hash_hex(&member_event_world(which, 1));
        for threads in [2, 3, 6] {
            assert_eq!(
                hash_hex(&member_event_world(which, threads)),
                reference,
                "événement {which} à {threads} fils"
            );
        }
        println!("M3 événement {which} : hachage {reference} à 1, 2, 3 et 6 fils");
    }
}

#[test]
fn cancelling_a_member_event_returns_bit_for_bit_to_the_state_without_it() {
    for which in [0, 1] {
        let mut world = product_world(true, false, 1);
        world.advance_to(t(5.0)).expect("avance");
        let payload = if which == 0 {
            escape_payload(&world, JUPITER, EUROPA, t(5.0), 1.01)
        } else {
            let gm = gm_of(&world, IO);
            json!({ "object": IO.0, "properties": [{ "key": "gm", "value_si": 2.0 * gm, "unit": "M3PerS2" }] })
        };
        let id = submit_modify(&mut world, t(5.0), payload);
        world.advance_to(t(9.0)).expect("avance");
        assert_eq!(world.event_status(id), Some(EventStatus::Applied));
        let with_event = hash_hex(&world);
        world.cancel(id).expect("annulation");
        let mut without = product_world(true, false, 1);
        without.advance_to(t(9.0)).expect("avance");
        assert_ne!(with_event, hash_hex(&without), "l'événement change l'état");
        assert_eq!(
            hash_hex(&world),
            hash_hex(&without),
            "événement {which} annulé = jamais eu lieu"
        );
        assert!(dissolutions(&world).is_empty());
        assert_eq!(world.live_subsystems(RegionId(0)), Some(5));
        world.check_field_consistency().expect("champ cohérent");
    }
}

#[test]
fn a_planet_gm_edit_survives_a_rewind_and_a_reload_with_the_same_hash() {
    // Script de CA-23 sur Jupiter : le GM de la planète change, le modèle du système (mu_P) le suit ; retour avant l'événement,
    // rejeu, et partie rechargée donnent les mêmes bits.
    let mut world = product_world(true, false, 2);
    let id = submit_modify(
        &mut world,
        t(5.0),
        json!({ "object": JUPITER.0, "properties": [{ "key": "gm", "value_si": 1.279_798_917_410_000_2e17, "unit": "M3PerS2" }] }),
    );
    world.advance_to(t(9.0)).expect("avance");
    assert_eq!(world.event_status(id), Some(EventStatus::Applied));
    let direct = hash_hex(&world);
    let loaded = reload(&world, 2);
    assert_eq!(hash_hex(&loaded), direct, "rechargement");
    for back in [1.0, 4.0] {
        world.rewind_to(t(back)).expect("retour");
        world.advance_to(t(9.0)).expect("rejeu");
        assert_eq!(hash_hex(&world), direct, "retour à +{back} j puis rejeu");
    }
    let mut loaded = loaded;
    loaded
        .advance_to(t(12.0))
        .expect("avance du monde rechargé");
    world.advance_to(t(12.0)).expect("avance");
    assert_eq!(
        hash_hex(&loaded),
        hash_hex(&world),
        "3 j après le rechargement"
    );
}
