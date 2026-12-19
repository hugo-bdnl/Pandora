//! Lot 1f d'E1.2, EF-20 : retrait d'un membre de sous-système, chemin définitif (ADR-0029 § 4 et Amendement 5,
//! lunes-et-aplatissement.md § 6 et § 6.1).
//!
//! Une lune retirée d'un système qui en garde une autre : le système RESTE vivant, reconstruit sans elle, sans repli ni
//! dissolution. La planète retirée, ou la dernière lune retirée : le système est replié à `t_e` et la dissolution est
//! journalisée à `t_e` (`dissolve-subsystem`, motif `planet-removed` ou `last-moon-removed`, source d'EF-45).
//!
//! | Test | Contrôle |
//! |---|---|
//! | `removing_a_moon_keeps_the_system_alive_without_a_dissolution` | Io retirée : 5 systèmes vivants, aucune dissolution, les autres membres gardent leurs états, champ cohérent |
//! | `removing_the_last_moon_dissolves_and_journals_it_at_the_event_instant` | Charon retirée : dissolution `last-moon-removed` datée de `t_e`, la lune nommée, Pluton continue |
//! | `removing_a_planet_dissolves_and_journals_it_at_the_event_instant` | Jupiter retirée : dissolution `planet-removed` datée de `t_e`, les lunes continuent |
//! | `a_removal_replays_bit_identically_after_a_rewind_a_reload_and_a_cancel` | CA-106 : retour, rejeu, rechargement, annulation |
//! | `a_removal_that_dissolves_a_system_replays_bit_identically` | Charon (`last-moon-removed`) et Jupiter (`planet-removed`, `member` nul) : retour avant, à et après `t_e`, rechargement, annulation ; une seule dissolution après chaque rejeu |
//! | `a_removal_has_the_same_hash_at_one_and_at_several_threads` | D4 : 1, 2 et 6 fils |
//! | `a_system_without_one_moon_survives_a_save_and_keeps_stepping` | rangs d'origine écrits et relus |

mod e12_1d_common;

use std::sync::Arc;

use e12_1d_common::{JUPITER, T0_TDB_S, hash_hex, product_world, real};
use pandora_events::{EventKind, EventOrigin};
use pandora_model::galactic::solar_system_origin;
use pandora_model::{ObjectId, RegionId, StateVector};
use pandora_scenario::Settings;
use pandora_sim::constants::DAY_S;
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::{EventStatus, GameMeta, SolarBuild, World, WorldConfig};
use serde_json::{Value, json};

const IO: ObjectId = ObjectId(14);
const EUROPA: ObjectId = ObjectId(15);
const GANYMEDE: ObjectId = ObjectId(16);
const PLUTO: ObjectId = ObjectId(10);
const CHARON: ObjectId = ObjectId(25);

fn t(days: f64) -> f64 {
    T0_TDB_S + days * DAY_S
}

fn dissolutions(world: &World) -> Vec<(f64, Value)> {
    world
        .event_log()
        .iter()
        .filter(|e| e.kind.0 == "dissolve-subsystem" && e.origin == EventOrigin::Simulation)
        .map(|e| (e.epoch_tdb_s, e.payload.clone()))
        .collect()
}

fn remove(world: &mut World, id: ObjectId, days: f64) -> pandora_model::EventId {
    world
        .submit(
            EventKind("remove-body".to_owned()),
            t(days),
            json!({ "object": id.0 }),
        )
        .expect("événement")
}

/// Marge de test sur la position (m) entre la lecture dense d'avant l'événement et l'état exact de la coupe (troncature de la sortie
/// dense d'IAS15) : 10 fois la valeur mesurée la plus forte (1,56e-3 m), très en dessous d'un vrai défaut (2e4 m).
const DENSE_POSITION_MARGIN_M: f64 = 1.0e-2;
/// Idem sur la vitesse (m/s) : 3e-7 contre 3,3e-8 mesuré au pire.
const DENSE_VELOCITY_MARGIN_M_PER_S: f64 = 3.0e-7;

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

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3)
        .map(|c| (a[c] - b[c]) * (a[c] - b[c]))
        .sum::<f64>()
        .sqrt()
}

#[test]
fn removing_a_moon_keeps_the_system_alive_without_a_dissolution() {
    let mut world = product_world(true, false, 1);
    world.advance_to(t(5.0)).expect("avance");
    let planet_before = world.local_state_of(JUPITER, t(5.0)).expect("Jupiter");
    let europa_before = world.local_state_of(EUROPA, t(5.0)).expect("Europe");
    let id = remove(&mut world, IO, 5.0);
    world.advance_to(t(12.0)).expect("avance après le retrait");
    assert_eq!(world.event_status(id), Some(EventStatus::Applied));
    assert!(
        world.objects().get(IO).is_none(),
        "Io n'est plus au magasin"
    );
    assert_eq!(
        world.live_subsystems(RegionId(0)),
        Some(5),
        "le système de Jupiter reste vivant sans Io"
    );
    assert!(
        dissolutions(&world).is_empty(),
        "aucune dissolution : {:?}",
        dissolutions(&world)
    );
    // Les membres gardent leurs états absolus à `t_e`. La lecture d'avant est celle de la sortie dense, celle d'après l'état exact de
    // la coupe : l'écart est la troncature de la sortie dense d'IAS15, marge de test (`DENSE_POSITION_MARGIN_M`,
    // `DENSE_VELOCITY_MARGIN_M_PER_S`), pas TOL-69 (qui borne l'addition `r_B + rho` du repli). Mesuré : 1,56e-3 m et 3,3e-8 m/s au
    // pire ; un vrai défaut (état perdu, membre déplacé) donnerait de l'ordre de 2e4 m.
    let planet = world.local_state_of(JUPITER, t(5.0)).expect("Jupiter");
    let europa = world.local_state_of(EUROPA, t(5.0)).expect("Europe");
    for c in 0..3 {
        let dp = |a: &StateVector, b: &StateVector| (a.position_m[c] - b.position_m[c]).abs();
        let dv = |a: &StateVector, b: &StateVector| {
            (a.velocity_m_per_s[c] - b.velocity_m_per_s[c]).abs()
        };
        assert!(dp(&planet, &planet_before) <= DENSE_POSITION_MARGIN_M);
        assert!(dp(&europa, &europa_before) <= DENSE_POSITION_MARGIN_M);
        assert!(dv(&planet, &planet_before) <= DENSE_VELOCITY_MARGIN_M_PER_S);
        assert!(dv(&europa, &europa_before) <= DENSE_VELOCITY_MARGIN_M_PER_S);
    }
    // Europe reste une lune de Jupiter douze jours plus tard (rayon d'orbite ~ 6,7e8 m).
    let e = world.local_state_of(EUROPA, t(12.0)).expect("Europe");
    let j = world.local_state_of(JUPITER, t(12.0)).expect("Jupiter");
    let d = distance(e.position_m, j.position_m);
    assert!((6.0e8..7.5e8).contains(&d), "distance Europe-Jupiter {d} m");
    world
        .check_field_consistency()
        .expect("champ massif cohérent (état, table, gabarit, magasin)");
}

#[test]
fn removing_the_last_moon_dissolves_and_journals_it_at_the_event_instant() {
    let mut world = product_world(true, false, 1);
    world.advance_to(t(5.0)).expect("avance");
    let id = remove(&mut world, CHARON, 5.0);
    world.advance_to(t(9.0)).expect("avance après le retrait");
    assert_eq!(world.event_status(id), Some(EventStatus::Applied));
    assert_eq!(
        world.live_subsystems(RegionId(0)),
        Some(4),
        "le système de Pluton n'est plus un système"
    );
    let found = dissolutions(&world);
    assert_eq!(found.len(), 1, "une dissolution au journal : {found:?}");
    assert_eq!(found[0].0.to_bits(), t(5.0).to_bits(), "datée de t_e");
    assert_eq!(found[0].1["system"], json!(PLUTO.0));
    assert_eq!(found[0].1["motif"], json!("last-moon-removed"));
    assert_eq!(
        found[0].1["member"],
        json!(CHARON.0),
        "la lune retirée est nommée"
    );
    // L'événement de simulation est appliqué (jamais ignoré), Pluton se lit toujours.
    let dissolve = world
        .event_log()
        .iter()
        .find(|e| e.kind.0 == "dissolve-subsystem")
        .map(|e| e.id)
        .expect("événement de dissolution");
    assert_eq!(world.event_status(dissolve), Some(EventStatus::Applied));
    assert!(world.objects().get(CHARON).is_none());
    assert!(
        world
            .local_state_of(PLUTO, t(9.0))
            .expect("Pluton")
            .position_m
            .iter()
            .all(|c| c.is_finite())
    );
    world.check_field_consistency().expect("champ cohérent");
}

#[test]
fn removing_a_planet_dissolves_and_journals_it_at_the_event_instant() {
    let mut world = product_world(true, false, 1);
    world.advance_to(t(5.0)).expect("avance");
    let io_before = world.local_state_of(IO, t(5.0)).expect("Io");
    let id = remove(&mut world, JUPITER, 5.0);
    world.advance_to(t(9.0)).expect("avance après le retrait");
    assert_eq!(world.event_status(id), Some(EventStatus::Applied));
    assert!(world.objects().get(JUPITER).is_none());
    assert_eq!(world.live_subsystems(RegionId(0)), Some(4));
    let found = dissolutions(&world);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0.to_bits(), t(5.0).to_bits());
    assert_eq!(found[0].1["system"], json!(JUPITER.0));
    assert_eq!(found[0].1["motif"], json!("planet-removed"));
    assert_eq!(found[0].1["member"], Value::Null);
    // Les lunes ne sont pas retirées : elles gardent leur état à `t_e` et deviennent des corps libres du global.
    let io = world.local_state_of(IO, t(5.0)).expect("Io");
    for c in 0..3 {
        // Même marge de test (troncature de la sortie dense d'IAS15, pas TOL-69) : la lecture d'avant est la sortie dense, celle d'après
        // l'état exact de la coupe. Mesuré : 1,56e-3 m et 7,1e-10 m/s (2,1e-9 m/s avec la règle d'avant le lot 4b).
        assert!((io.position_m[c] - io_before.position_m[c]).abs() <= DENSE_POSITION_MARGIN_M);
        assert!(
            (io.velocity_m_per_s[c] - io_before.velocity_m_per_s[c]).abs()
                <= DENSE_VELOCITY_MARGIN_M_PER_S
        );
    }
    world.check_field_consistency().expect("champ cohérent");
}

#[test]
fn a_removal_replays_bit_identically_after_a_rewind_a_reload_and_a_cancel() {
    let mut world = product_world(true, false, 2);
    world.advance_to(t(3.0)).expect("avance");
    let reference = hash_hex(&world);
    let id = remove(&mut world, IO, 5.0);
    world.advance_to(t(9.0)).expect("avance");
    let direct = hash_hex(&world);
    assert_ne!(direct, reference);
    // Rechargement de la partie.
    let loaded = reload(&world, 2);
    assert_eq!(hash_hex(&loaded), direct, "rechargement");
    // Retours puis rejeu.
    for back in [1.0, 4.0] {
        world.rewind_to(t(back)).expect("retour");
        world.advance_to(t(9.0)).expect("rejeu");
        assert_eq!(hash_hex(&world), direct, "retour à +{back} j puis rejeu");
    }
    // Suite identique au monde rechargé.
    let mut loaded = loaded;
    loaded.advance_to(t(11.0)).expect("avance du rechargé");
    world.advance_to(t(11.0)).expect("avance");
    assert_eq!(hash_hex(&loaded), hash_hex(&world));
    // Annulation : un monde qui n'a jamais eu l'événement.
    world.cancel(id).expect("annulation");
    let mut fresh = product_world(true, false, 2);
    fresh.advance_to(t(11.0)).expect("avance");
    world
        .advance_to(t(11.0))
        .expect("avance après l'annulation");
    assert_eq!(hash_hex(&world), hash_hex(&fresh), "annulation");
    assert!(world.objects().get(IO).is_some());
}

#[test]
fn a_removal_has_the_same_hash_at_one_and_at_several_threads() {
    let mut hashes = Vec::new();
    for threads in [1, 2, 6] {
        let mut world = product_world(true, false, threads);
        world.advance_to(t(5.0)).expect("avance");
        remove(&mut world, EUROPA, 5.0);
        remove(&mut world, CHARON, 6.0);
        world.advance_to(t(9.0)).expect("avance");
        hashes.push(hash_hex(&world));
    }
    assert_eq!(hashes[0], hashes[1], "1 fil contre 2");
    assert_eq!(hashes[0], hashes[2], "1 fil contre 6");
}

#[test]
fn a_system_without_one_moon_survives_a_save_and_keeps_stepping() {
    let mut world = product_world(true, false, 1);
    world.advance_to(t(5.0)).expect("avance");
    remove(&mut world, EUROPA, 5.0);
    world.advance_to(t(7.0)).expect("avance");
    let loaded = reload(&world, 1);
    assert_eq!(hash_hex(&loaded), hash_hex(&world));
    let mut loaded = loaded;
    loaded.advance_to(t(15.0)).expect("avance du rechargé");
    world.advance_to(t(15.0)).expect("avance");
    assert_eq!(hash_hex(&loaded), hash_hex(&world));
    assert_eq!(world.live_subsystems(RegionId(0)), Some(5));
    // Ganymède, de rang d'origine 3, reste sur son orbite autour de Jupiter.
    let g = world.local_state_of(GANYMEDE, t(15.0)).expect("Ganymède");
    let j = world.local_state_of(JUPITER, t(15.0)).expect("Jupiter");
    let d = distance(g.position_m, j.position_m);
    assert!(
        (1.0e9..1.15e9).contains(&d),
        "distance Ganymède-Jupiter {d} m"
    );
}

/// Un retrait qui dissout le système (Charon : `last-moon-removed`, Jupiter : `planet-removed`) se rejoue à l'identique : retour
/// avant, à et après `t_e`, rechargement, annulation. Exactement une dissolution au journal après chaque rejeu (la dissolution
/// est une conséquence du retrait, jamais un événement saisi qui s'ajouterait au rejeu).
#[test]
fn a_removal_that_dissolves_a_system_replays_bit_identically() {
    let cases = [
        (CHARON, PLUTO, "last-moon-removed", json!(CHARON.0)),
        (JUPITER, JUPITER, "planet-removed", Value::Null),
    ];
    for (removed, system, motif, member) in cases {
        let mut world = product_world(true, false, 2);
        world.advance_to(t(3.0)).expect("avance");
        let id = remove(&mut world, removed, 5.0);
        world.advance_to(t(9.0)).expect("avance");
        let direct = hash_hex(&world);
        let check = |world: &World, what: &str| {
            let found = dissolutions(world);
            assert_eq!(found.len(), 1, "{motif}, {what} : {found:?}");
            assert_eq!(found[0].0.to_bits(), t(5.0).to_bits(), "{motif}, {what}");
            assert_eq!(found[0].1["system"], json!(system.0), "{motif}, {what}");
            assert_eq!(found[0].1["motif"], json!(motif), "{motif}, {what}");
            assert_eq!(found[0].1["member"], member, "{motif}, {what} : membre");
        };
        check(&world, "direct");
        let loaded = reload(&world, 2);
        assert_eq!(hash_hex(&loaded), direct, "{motif} : rechargement");
        check(&loaded, "rechargé");
        // Avant, à et après `t_e`.
        for back in [1.0, 5.0, 7.0] {
            world.rewind_to(t(back)).expect("retour");
            world.advance_to(t(9.0)).expect("rejeu");
            assert_eq!(
                hash_hex(&world),
                direct,
                "{motif} : retour à +{back} j puis rejeu"
            );
            check(&world, &format!("rejeu depuis +{back} j"));
        }
        // Annulation : un monde qui n'a jamais eu l'événement, sans dissolution.
        world.cancel(id).expect("annulation");
        world.advance_to(t(9.0)).expect("avance après l'annulation");
        let mut fresh = product_world(true, false, 2);
        fresh.advance_to(t(9.0)).expect("avance");
        assert_eq!(hash_hex(&world), hash_hex(&fresh), "{motif} : annulation");
        assert!(dissolutions(&world).is_empty(), "{motif} : annulation");
    }
}
