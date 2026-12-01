//! Lot 1d d'E1.2 : `to_game` puis `from_game` d'un monde à sous-systèmes (ADR-0027, ADR-0029 § 4 « annulation et snapshots »).
//!
//! | Test | Contrôle |
//! |---|---|
//! | `a_game_saved_with_live_subsystems_reloads_to_the_same_hash` | sous-systèmes vivants : hachage D7 identique au rechargement, puis après 10 jours |
//! | `a_game_saved_just_before_a_dissolution_reloads_to_the_same_hash` | juste avant la rupture de hiérarchie : même hachage, la dissolution a lieu au même instant ensuite |
//! | `a_game_saved_after_a_dissolution_reloads_to_the_same_hash` | après la dissolution : même hachage, le système reste dissous |
//! | `a_game_saved_at_the_analytic_level_reloads_to_the_same_hash` | niveau analytique d'un membre : section des systèmes du codec `analytic-region` |

mod e12_1d_common;

use std::sync::Arc;

use e12_1d_common::shifted::world_with_fast_io;
use e12_1d_common::{T0_TDB_S, hash_hex, product_world, real};
use pandora_events::{EventKind, EventOrigin};
use pandora_model::RegionId;
use pandora_model::galactic::solar_system_origin;
use pandora_scenario::Settings;
use pandora_sim::constants::DAY_S;
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::{GameMeta, SolarBuild, World, WorldConfig};
use serde_json::json;

fn t(days: f64) -> f64 {
    T0_TDB_S + days * DAY_S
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

fn dissolutions(world: &World) -> Vec<f64> {
    world
        .event_log()
        .iter()
        .filter(|e| e.kind.0 == "dissolve-subsystem" && e.origin == EventOrigin::Simulation)
        .map(|e| e.epoch_tdb_s)
        .collect()
}

/// Sauvegarde `world` (à son instant), recharge, compare le hachage D7 ; puis avance les deux de `days` et recompare.
fn assert_reload_is_identical(world: &mut World, days: f64, label: &str) -> World {
    let mut loaded = reload(world, 2);
    assert_eq!(
        hash_hex(&loaded),
        hash_hex(world),
        "{label} : hachage au rechargement"
    );
    assert_eq!(
        loaded.live_subsystems(RegionId(0)),
        world.live_subsystems(RegionId(0)),
        "{label} : sous-systèmes vivants"
    );
    let to = world.time_tdb_s() + days * DAY_S;
    world.advance_to(to).expect("avance du monde vivant");
    loaded.advance_to(to).expect("avance du monde rechargé");
    assert_eq!(
        hash_hex(&loaded),
        hash_hex(world),
        "{label} : hachage {days} j après"
    );
    println!("{label} : {} (rechargement et +{days} j)", hash_hex(world));
    loaded
}

#[test]
fn a_game_saved_with_live_subsystems_reloads_to_the_same_hash() {
    let mut world = product_world(true, false, 2);
    world.advance_to(t(3.0)).expect("avance");
    assert_eq!(world.live_subsystems(RegionId(0)), Some(5));
    let loaded = assert_reload_is_identical(&mut world, 10.0, "sous-systèmes vivants");
    assert_eq!(loaded.live_subsystems(RegionId(0)), Some(5));
}

#[test]
fn a_game_saved_just_before_a_dissolution_reloads_to_the_same_hash() {
    // Sonde : l'instant de la rupture de hiérarchie d'Io lancé au double de sa vitesse.
    let mut probe = world_with_fast_io(2.0, 2);
    probe.advance_to(t(1.0)).expect("avance");
    let t_d = *dissolutions(&probe).first().expect("une dissolution");
    let mut world = world_with_fast_io(2.0, 2);
    world.advance_to(t_d - 300.0).expect("avance");
    assert!(dissolutions(&world).is_empty(), "pas encore dissous");
    assert_eq!(world.live_subsystems(RegionId(0)), Some(5));
    let loaded = assert_reload_is_identical(&mut world, 5.0, "juste avant la dissolution");
    assert_eq!(dissolutions(&loaded), dissolutions(&world));
    assert_eq!(dissolutions(&world), vec![t_d], "même instant de bascule");
    assert_eq!(loaded.live_subsystems(RegionId(0)), Some(4));
}

#[test]
fn a_game_saved_after_a_dissolution_reloads_to_the_same_hash() {
    let mut world = world_with_fast_io(2.0, 2);
    world.advance_to(t(5.0)).expect("avance");
    assert_eq!(dissolutions(&world).len(), 1);
    assert_eq!(world.live_subsystems(RegionId(0)), Some(4));
    let loaded = assert_reload_is_identical(&mut world, 10.0, "après la dissolution");
    assert_eq!(
        loaded.live_subsystems(RegionId(0)),
        Some(4),
        "le système dissous ne se reforme pas"
    );
    assert_eq!(dissolutions(&loaded).len(), 1, "une seule dissolution");
}

#[test]
fn a_game_saved_at_the_analytic_level_reloads_to_the_same_hash() {
    let mut world = product_world(true, false, 2);
    world
        .submit(
            EventKind("set-fidelity".to_owned()),
            t(2.0),
            json!({ "region": 0, "level": "Analytic" }),
        )
        .expect("changement de niveau");
    world.advance_to(t(3.0)).expect("avance");
    assert_eq!(world.live_subsystems(RegionId(0)), Some(0));
    let _ = assert_reload_is_identical(&mut world, 10.0, "niveau analytique");
}
