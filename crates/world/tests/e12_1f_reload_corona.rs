//! Lot 1f d'E1.2, passe 4 : rechargement d'une partie qui porte une masse-test dans la couronne d'un système.
//!
//! Défaut préexistant (déjà à `437981a`) : `restore` -> `replay_pending` -> `add_internal` -> `catch_up` -> `fill_node` lisait
//! l'anneau annexe du sous-système au-delà de sa fin (« t_rel suit la fin de l'anneau »). Après la restauration, la région sans
//! masse-test dans l'état commun (la masse-test est un événement à rejouer) ne produisait les sous-systèmes que jusqu'à la cible,
//! alors que le rejeu propage la masse-test jusqu'à la fin du bloc.
//!
//! | Test | Contrôle |
//! |---|---|
//! | `a_game_saved_with_a_test_mass_in_the_corona_of_jupiter_reloads_to_the_same_hash` | sauvegarde à plusieurs instants, rechargement, suite : même hachage que le monde non rechargé |

mod e12_1d_common;

use e12_1d_common::{IO, JUPITER, T0_TDB_S, hash_hex, product_world, real};
use pandora_events::EventKind;
use pandora_model::ObjectId;
use pandora_model::galactic::solar_system_origin;
use pandora_scenario::Settings;
use pandora_sim::constants::DAY_S;
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::{GameMeta, SolarBuild, World, WorldConfig};
use serde_json::json;
use std::sync::Arc;

const METEOR: ObjectId = ObjectId(pandora_data::FIRST_RUNTIME_OBJECT_ID);
/// Distance du météore à Io (dans la couronne de Jupiter : règle P-B), m.
const DISTANCE_FROM_IO_M: f64 = 2.0e7;

fn t(days: f64) -> f64 {
    T0_TDB_S + days * DAY_S
}

fn norm(a: [f64; 3]) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

/// Monde à `threads` fils avec, à `t(5)`, un météore (masse-test) à `DISTANCE_FROM_IO_M` d'Io vers l'extérieur de Jupiter, à la
/// vitesse d'Io.
fn world_with_meteor(threads: usize) -> World {
    let t_e = t(5.0);
    let mut world = product_world(true, false, threads);
    world.advance_to(t_e).expect("avance");
    let (io, jupiter) = (
        world.local_state_of(IO, t_e).expect("Io"),
        world.local_state_of(JUPITER, t_e).expect("Jupiter"),
    );
    let radial: [f64; 3] = std::array::from_fn(|k| io.position_m[k] - jupiter.position_m[k]);
    let r = norm(radial);
    let position: Vec<f64> = (0..3)
        .map(|k| io.position_m[k] + DISTANCE_FROM_IO_M * radial[k] / r)
        .collect();
    world
        .submit(
            EventKind("spawn-body".to_owned()),
            t_e,
            json!({
                "object": METEOR.0, "kind": "meteor", "name": "Météore", "region": 0,
                "mass_kg": 1.0e6, "radius_m": 10.0,
                "trajectory": { "frame": "barycentric", "state": {
                    "position_m": position, "velocity_m_per_s": io.velocity_m_per_s } },
            }),
        )
        .expect("saisie");
    world
}

/// Sauvegarde puis rechargement (comme `e12_1f_remove.rs`).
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
    let meta = GameMeta {
        app_version: "0.0.0-test".to_owned(),
        build_id: "test-build".to_owned(),
        settings: Settings {
            solar_1pn: true,
            warp_s_per_s: 86_400.0,
            paused: true,
        },
        view: None,
    };
    let file = world.to_game(&meta).expect("partie");
    let registries = Arc::new(pandora_content::builtin().expect("registres livrés"));
    World::from_game(registries, &build, &file, &[])
        .expect("rechargement")
        .0
}

#[test]
fn a_game_saved_with_a_test_mass_in_the_corona_of_jupiter_reloads_to_the_same_hash() {
    let end_s = t(5.0) + 2.0 * DAY_S;
    let mut reference = world_with_meteor(2);
    reference.advance_to(end_s).expect("avance");
    let expected = hash_hex(&reference);
    let state = reference
        .local_state_of(METEOR, end_s)
        .expect("météore de référence");
    // Instants de sauvegarde : dans le bloc de la création, un bloc plus tard, et deux jours après.
    for save_s in [t(5.0) + 5.0e3, t(5.0) + 0.5 * DAY_S, t(5.0) + 1.5 * DAY_S] {
        for threads in [1, 6] {
            let mut world = world_with_meteor(2);
            world
                .advance_to(save_s)
                .expect("avance jusqu'à la sauvegarde");
            let mut loaded = reload(&world, threads);
            loaded.advance_to(end_s).expect("suite du monde rechargé");
            assert_eq!(
                hash_hex(&loaded),
                expected,
                "sauvegarde à t_e + {} s, rechargé à {threads} fils",
                save_s - t(5.0)
            );
            let again = loaded.local_state_of(METEOR, end_s).expect("météore");
            assert_eq!(
                (again.position_m, again.velocity_m_per_s),
                (state.position_m, state.velocity_m_per_s),
                "état du météore"
            );
        }
    }
}
