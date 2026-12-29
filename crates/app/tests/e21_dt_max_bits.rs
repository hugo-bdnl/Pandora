//! T19 (c) (evenements-corps-massifs.md § 10.2, D165) : la règle de l'étoile compagne ne change pas un bit des scènes
//! existantes. E1.2 (aucune compagne : chemin de D61), E2.1 référence et serrée (A est une compagne : règle active, mais
//! `F = 1` sur les paires qui comptent et plafond local au-dessus de `dt_max`).
//!
//! Les empreintes `FROZEN` ont été relevées avec le noyau d'AVANT la règle (commit 684b59a) : elles sont le « sans la
//! règle ». Elles ne se régénèrent pas pour faire passer un changement : une différence est un changement de résultat.
//!
//! 2026-12-29 : empreintes relevées de nouveau, la DÉFINITION du hachage ayant changé (`pandora-nbody/4` : l'avance interne des
//! sous-systèmes au-delà de l'instant n'y entre plus). Résultats inchangés : les anciennes valeurs (commit 49d3738) passaient toutes avec le
//! même code et l'ancienne définition.

#![allow(clippy::disallowed_methods)] // hors chemin déterministe (clippy.toml)

mod support;

use std::sync::Arc;

use pandora_app::e21_scene::{self, E21Variant, T0_TDB_S};
use pandora_data::testmasses::{TestMassSet, load_index_of};
use pandora_sim::constants::JULIAN_YEAR_S;
use pandora_sim::to_hex;
use pandora_world::{SnapshotPolicy, SolarBuild, World, WorldConfig};
use support::Fixture;

const THREADS: [usize; 3] = [1, 2, 6];

const FROZEN: [(&str, Option<E21Variant>, &str); 3] = [
    (
        "E1.2",
        None,
        "86ac0ffe996ad79486a5703171df94c1b23fcb806606b159aa795d29c440fe3f",
    ),
    (
        "E2.1 référence",
        Some(E21Variant::Reference),
        "af55b812208375c74d391b8127d29bed6476c7dab5ede8b4e7c04b3dcb214819",
    ),
    (
        "E2.1 serrée",
        Some(E21Variant::Tight),
        "1b1073c9d6eb30f35515b9bd6e7f43cfc6a57de0c338ca2964b68bf9a873284a",
    ),
];

fn hash_after_one_year(fx: &Fixture, variant: Option<E21Variant>, threads: usize) -> String {
    let index = load_index_of(&fx.root, &fx.data.sources, TestMassSet::Full).expect("jeu complet");
    let build = SolarBuild {
        root: &fx.root,
        ds: &fx.data,
        test_masses: Some(Arc::new(index)),
        origin: pandora_model::galactic::solar_system_origin(),
        cfg: WorldConfig {
            snapshot_policy: SnapshotPolicy::default(),
            threads,
        },
    };
    let mut world =
        World::new_solar(Arc::clone(&fx.registries), &build, T0_TDB_S, &mut |_| {}).expect("monde");
    if let Some(v) = variant {
        e21_scene::place(&mut world, v).expect("scène");
    }
    let t0 = world.time_tdb_s();
    world.advance_to(t0 + JULIAN_YEAR_S).expect("avance");
    to_hex(world.state_hash())
}

#[test]
fn t19_c_existing_scenes_keep_their_bits_for_1_2_and_6_threads() {
    let fx = Fixture::load();
    let mut seen = Vec::new();
    for (name, variant, _) in FROZEN {
        for threads in THREADS {
            let hash = hash_after_one_year(&fx, variant, threads);
            println!("T19c {name} fils={threads} {hash}");
            seen.push((name, threads, hash));
        }
    }
    for (name, threads, hash) in seen {
        let frozen = FROZEN.iter().find(|f| f.0 == name).expect("scène").2;
        assert_eq!(hash, frozen, "{name}, {threads} fils");
    }
}
