//! Lot 0 d'E2.1 : le réglage des fils du noyau massif ne se perd pas. Les bits ne le montrent pas (résultats identiques à
//! tout nombre de fils) : on lit `World::massive_force_threads` après chaque chemin qui reconstruit ou restaure le
//! propagateur. Scène d'E1.1 (14 corps, sans sous-système) complétée d'astéroïdes pour encadrer le seuil.

mod e12_1d_common;

use std::collections::BTreeMap;
use std::sync::Arc;

use e12_1d_common::real;
use pandora_events::EventKind;
use pandora_model::galactic::solar_system_origin;
use pandora_model::{
    CategoryId, Fidelity, Object, ObjectId, PropertyKey, Provenance, Quantity, StateVector, Unit,
    keys,
};
use pandora_scenario::Settings;
use pandora_sim::constants::{AU_M, DAY_S, GM_SUN_M3_PER_S2};
use pandora_sim::det_math::{cos, sin};
use pandora_sim::forces::{MAX_FORCE_THREADS, PARALLEL_MIN_BODIES};
use pandora_world::world::SOLAR_SYSTEM_REGION;
use pandora_world::{GameMeta, SnapshotPolicy, SolarBuild, World, WorldConfig};
use serde_json::json;

const T0: f64 = 820_497_600.0;
/// Fils du produit sur la machine de référence (`available_parallelism`).
const PRODUCT_THREADS: usize = 12;

fn provenance() -> Provenance {
    Provenance::Generated {
        generator: "e21-force-threads".to_owned(),
        version: 1,
        seed: 0,
    }
}

/// Astéroïde `i` sur une orbite circulaire héliocentrique (le Soleil pris à l'origine : seul l'effectif compte).
fn asteroid(i: usize) -> (Object, StateVector) {
    let quantity = |value_si, unit| Quantity {
        value_si,
        unit,
        provenance: provenance(),
    };
    let mut properties = BTreeMap::new();
    properties.insert(PropertyKey::new(keys::GM), quantity(1.0e8, Unit::M3PerS2));
    properties.insert(PropertyKey::new(keys::RADIUS), quantity(1.0e4, Unit::M));
    let object = Object {
        id: ObjectId(1_000 + i as u64),
        category: CategoryId::new("asteroid"),
        name: format!("Threads {i}"),
        horizons_id: None,
        region: SOLAR_SYSTEM_REGION,
        provenance: provenance(),
        state_provenance: provenance(),
        properties,
    };
    let (r, a) = ((2.2 + 0.015 * i as f64) * AU_M, 0.7 * i as f64);
    let v = (GM_SUN_M3_PER_S2 / r).sqrt();
    let state = StateVector {
        position_m: [r * cos(a), r * sin(a), 0.0],
        velocity_m_per_s: [-v * sin(a), v * cos(a), 0.0],
    };
    (object, state)
}

fn advance(world: &mut World) {
    let t = world.time_tdb_s() + 5.0 * DAY_S;
    world.advance_to(t).expect("avance");
}

#[test]
fn the_force_thread_setting_survives_spawn_load_rewind_and_fidelity_changes() {
    let (root, _) = real();
    let ds = pandora_data::load_e11_scene(&root).expect("scène d'E1.1");
    let build = SolarBuild {
        root: &root,
        ds: &ds,
        test_masses: None,
        origin: solar_system_origin(),
        cfg: WorldConfig {
            snapshot_policy: SnapshotPolicy::default(),
            threads: PRODUCT_THREADS,
        },
    };
    let registries = || Arc::new(pandora_content::builtin().expect("registres livrés"));
    let extras = (0..PARALLEL_MIN_BODIES - 1 - ds.bodies.len())
        .map(asteroid)
        .collect();
    let mut world =
        World::new_solar_with_extras(registries(), &build, T0, &mut |_| {}, extras).expect("monde");
    advance(&mut world);
    assert_eq!(world.massive_force_threads(), 1, "un corps sous le seuil");

    // Franchissement du seuil en cours de partie.
    world
        .submit(
            EventKind("spawn-body".to_owned()),
            world.time_tdb_s() + DAY_S,
            json!({
                "object": 1_u64 << 32, "kind": "planet", "name": "Seuil", "region": 0,
                "mass_kg": 1.0e22, "radius_m": 1.0e6,
                "trajectory": { "frame": "barycentric", "state": {
                    "position_m": [0.0, 9.0e11, 0.0], "velocity_m_per_s": [-1.2e4, 0.0, 0.0] } },
            }),
        )
        .expect("création");
    advance(&mut world);
    assert_eq!(world.massive_force_threads(), MAX_FORCE_THREADS, "création");
    let after_spawn = world.time_tdb_s();

    // Chargement d'une partie.
    let meta = GameMeta {
        app_version: "0.0.0-test".to_owned(),
        build_id: String::new(),
        settings: Settings {
            solar_1pn: true,
            warp_s_per_s: 86_400.0,
            paused: true,
        },
        view: None,
    };
    let file = world.to_game(&meta).expect("partie");
    let (mut loaded, _) = World::from_game(registries(), &build, &file, &[]).expect("chargement");
    advance(&mut loaded);
    assert_eq!(
        loaded.massive_force_threads(),
        MAX_FORCE_THREADS,
        "chargement"
    );

    // Retour arrière (`restore`).
    advance(&mut world);
    world.rewind_to(after_spawn).expect("retour");
    advance(&mut world);
    assert_eq!(world.massive_force_threads(), MAX_FORCE_THREADS, "restore");

    // Changement de fidélité : la région N-corps est reconstruite au retour.
    for (level, expected) in [
        (Fidelity::Analytic, 1),
        (Fidelity::NBody, MAX_FORCE_THREADS),
    ] {
        world
            .submit(
                EventKind("set-fidelity".to_owned()),
                world.time_tdb_s() + DAY_S,
                json!({ "region": 0, "level": serde_json::to_value(level).expect("niveau") }),
            )
            .expect("fidélité");
        advance(&mut world);
        assert_eq!(world.massive_force_threads(), expected, "{level:?}");
    }
}
