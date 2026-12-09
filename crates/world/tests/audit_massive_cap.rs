//! Audit 2026-12-08 (1), revue M1 et m1 : plafond de corps massifs d'une région à sous-systèmes.
//!
//! L'état IAS15 porte un barycentre par sous-système vivant en plus des corps massifs, et une dissolution y ajoute les
//! membres. Le plafond `MAX_MASSIVE_BODIES` compte donc `Local::Massive` et `Local::Member` (pire cas après dissolution) ;
//! une partie au plafond s'écrit et se recharge, et un ajout refusé ne coûte aucun snapshot.
//!
//! | Test | Critère |
//! |---|---|
//! | `the_cap_counts_the_members_of_the_live_subsystems` | région à cinq sous-systèmes : le majorant compte membres et corps massifs ; un ajout qui dépasse le plafond ainsi compté est refusé par le plafond (pas par P-B) |
//! | `a_state_beyond_the_cap_is_not_writable` | 512 corps : écrivable ; 513 : refus à l'écriture (défense en profondeur) |
//! | `a_world_at_the_cap_saves_and_reloads_and_refusals_take_no_snapshot` | monde d'un bloc au plafond : ajouts ignorés au-delà, aller-retour sauvegarde-chargement au même hachage D7, un refus ne prend aucun snapshot |
//! | `a_world_with_subsystems_at_its_effective_cap_saves_and_reloads` | monde à sous-systèmes : la règle P-B (64 corps) borne avant 512 ; aller-retour au même hachage D7 |

mod e12_1d_common;
mod p6c_region_common;
mod support;

use std::sync::Arc;

use e12_1d_common::region::{concrete_region, product_region_build};
use e12_1d_common::{T0_TDB_S, hash_hex, product_world, real};
use p6c_region_common::{MassiveEdit, RegionPropagator};
use pandora_events::EventKind;
use pandora_model::galactic::solar_system_origin;
use pandora_scenario::Settings;
use pandora_sim::codec::MAX_MASSIVE_BODIES;
use pandora_sim::{BodyState, Integrator};
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::{EventStatus, GameMeta, SolarBuild, World, WorldConfig};
use serde_json::json;

/// Au-delà du plafond : l'excédent de `spawn-body` est ignoré.
const SPAWNS: usize = MAX_MASSIVE_BODIES + 20;

fn game_meta() -> GameMeta {
    GameMeta {
        app_version: "0.0.0-test".to_owned(),
        build_id: "test-build".to_owned(),
        settings: Settings {
            solar_1pn: true,
            warp_s_per_s: 1.0,
            paused: true,
        },
        view: None,
    }
}

fn reload(world: &World) -> World {
    let (root, ds) = real();
    let build = SolarBuild {
        root: &root,
        ds: &ds,
        test_masses: None,
        origin: solar_system_origin(),
        cfg: WorldConfig {
            snapshot_policy: SnapshotPolicy::default(),
            threads: 1,
        },
    };
    let file = world.to_game(&game_meta()).expect("partie enregistrable");
    let registries = Arc::new(pandora_content::builtin().expect("registres livrés"));
    let keys: Vec<&str> = world
        .event_statuses()
        .values()
        .filter_map(|s| match s {
            EventStatus::Skipped(r) => Some(r.key),
            _ => None,
        })
        .collect();
    World::from_game(registries, &build, &file, &keys)
        .expect("chargement")
        .0
}

/// `k`-ième corps massif ajouté : petite masse, loin de tout, à une seconde de son prédécesseur.
fn spawn(world: &mut World, k: usize) -> pandora_model::EventId {
    let at = T0_TDB_S + 10.0 + k as f64;
    let payload = json!({
        "object": (1_u64 << 32) + k as u64, "kind": "planet", "name": format!("Corps {k}"), "region": 0,
        "mass_kg": 1.0e10, "radius_m": 1.0,
        "trajectory": { "frame": "relative", "reference": 0, "state": {
            "position_m": [1.0e13 + 1.0e11 * k as f64, 1.0e12, 0.0], "velocity_m_per_s": [0.0, 10.0, 0.0] } },
    });
    world
        .submit(EventKind("spawn-body".to_owned()), at, payload)
        .expect("saisie")
}

fn applied_count(world: &World, ids: &[pandora_model::EventId]) -> usize {
    ids.iter()
        .filter(|id| world.event_status(**id) == Some(EventStatus::Applied))
        .count()
}

#[test]
fn the_cap_counts_the_members_of_the_live_subsystems() {
    let mut region = concrete_region(&product_region_build());
    let bound = region.massive_body_bound();
    let state = region.massive().state().bodies.len();
    // 26 objets massifs : l'état porte un barycentre par système vivant (5) à la place de leurs membres.
    assert_eq!(bound, 26, "membres et corps massifs");
    assert!(state < bound, "l'état courant compte moins que le pire cas");
    let body = BodyState {
        position_m: [1.0e13, 0.0, 0.0],
        velocity_m_per_s: [0.0, 10.0, 0.0],
        gm_m3_per_s2: 1.0e10,
        radius_m: 1.0,
    };
    let adds = |n: usize| vec![MassiveEdit::Add { body }; n];
    let t = region.time_tdb_s();
    let err = region
        .apply_massive(t, &adds(MAX_MASSIVE_BODIES - bound + 1))
        .expect_err("un corps de trop");
    let text = format!("{err:?}");
    assert!(
        text.contains(&format!("au plus {MAX_MASSIVE_BODIES}")) && !text.contains("P-B"),
        "refus par le plafond : {text}"
    );
}

#[test]
fn a_state_beyond_the_cap_is_not_writable() {
    use p6c_region_common::{body, scene};
    let writable = |n: usize| {
        let mut sc = scene([0.0; 3], false);
        for k in sc.bodies.len()..n {
            let mut b = sc.earth;
            b.position_m[1] += 1.0e9 * k as f64;
            sc.bodies.push(body(
                k as u64,
                pandora_model::DynamicsRole::Massive,
                b,
                1.0e10,
                1.0,
            ));
        }
        let region = p6c_region_common::region(&sc.build(), 1);
        region.snapshot().check_writable()
    };
    writable(MAX_MASSIVE_BODIES).expect("au plafond");
    let err = writable(MAX_MASSIVE_BODIES + 1).expect_err("un corps de trop");
    assert!(format!("{err:?}").contains("au plus"), "{err:?}");
}

fn advance_past_spawns(world: &mut World) {
    world
        .advance_to(T0_TDB_S + 10.0 + SPAWNS as f64 + 10.0)
        .expect("avance");
}

#[test]
fn a_world_at_the_cap_saves_and_reloads_and_refusals_take_no_snapshot() {
    let mut world = product_world(false, false, 1);
    let ids: Vec<_> = (0..SPAWNS).map(|k| spawn(&mut world, k)).collect();
    advance_past_spawns(&mut world);
    let applied = applied_count(&world, &ids);
    println!("plafond : {applied} ajouts appliqués sur {SPAWNS}");
    assert!(applied > 0 && applied < SPAWNS, "{applied} ajouts");
    let first_skipped = ids
        .iter()
        .position(|id| matches!(world.event_status(*id), Some(EventStatus::Skipped(_))))
        .expect("un ajout refusé");
    assert_eq!(
        first_skipped, applied,
        "les refus viennent après le plafond"
    );
    let loaded = reload(&world);
    assert_eq!(hash_hex(&loaded), hash_hex(&world), "même hachage D7");
    // Un refus ne prend aucun snapshot : mêmes snapshots que le monde qui n'a reçu que les ajouts acceptés.
    let mut reference = product_world(false, false, 1);
    for k in 0..first_skipped {
        spawn(&mut reference, k);
    }
    advance_past_spawns(&mut reference);
    // Dix places « événement » : un refus qui prendrait un snapshot évincerait ceux des derniers ajouts acceptés (états de 477 à 486
    // corps), et les octets retenus changeraient.
    let (a, b) = (world.snapshot_stats(), reference.snapshot_stats());
    println!("snapshots : {a:?} contre {b:?}");
    assert_eq!(
        (a.count_by_class, a.bytes),
        (b.count_by_class, b.bytes),
        "un refus ne prend pas de snapshot"
    );
}

#[test]
fn a_world_with_subsystems_at_its_effective_cap_saves_and_reloads() {
    let mut world = product_world(true, false, 1);
    assert_eq!(world.live_subsystems(pandora_model::RegionId(0)), Some(5));
    let ids: Vec<_> = (0..SPAWNS).map(|k| spawn(&mut world, k)).collect();
    advance_past_spawns(&mut world);
    let applied = applied_count(&world, &ids);
    println!("sous-systèmes, plafond effectif : {applied} ajouts sur {SPAWNS}");
    assert!(applied > 0 && applied < SPAWNS, "{applied} ajouts");
    let loaded = reload(&world);
    assert_eq!(hash_hex(&loaded), hash_hex(&world), "même hachage D7");
}
