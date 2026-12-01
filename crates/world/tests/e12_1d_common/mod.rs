//! Outils communs des tests du lot 1d d'E1.2 (sous-systèmes dans `world::region`, ADR-0029).
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use pandora_data::testmasses::{TestMassSet, load_index_of};
use pandora_data::{DataRoot, DataSet, load, locate_root};
use pandora_model::ObjectId;
use pandora_model::galactic::solar_system_origin;
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::{SolarBuild, World, WorldConfig};

pub mod region;
pub mod shifted;

/// Empreinte D7 du monde, en hexadécimal.
pub fn hash_hex(world: &World) -> String {
    world
        .state_hash()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Identifiants du monde du produit : Soleil 0, Jupiter 6, Io 14 (premier membre ajouté au lot 1a), voir `data/bodies/`.
pub const SUN: ObjectId = ObjectId(0);
pub const JUPITER: ObjectId = ObjectId(6);
pub const IO: ObjectId = ObjectId(14);

/// 2026-01-01 00:00 TDB environ (comme `d93_publish_state`).
pub const T0_TDB_S: f64 = 820_497_600.0;

pub fn real() -> (DataRoot, DataSet) {
    let dir: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = locate_root(Some(&dir), Path::new(".")).expect("racine des données");
    let ds = load(&root).expect("chargement");
    (root, ds)
}

/// Monde du produit à 26 corps : `systems` vrai, sous-systèmes (chemin du lot 1d) ; faux, un seul bloc (référence). Avec
/// `test_masses`, le jeu COMPLET de 10 000 masses-tests (jamais de repli sur l'échantillon).
pub fn product_world(systems: bool, test_masses: bool, threads: usize) -> World {
    let (root, ds) = real();
    let index =
        test_masses.then(|| {
            Arc::new(load_index_of(&root, &ds.sources, TestMassSet::Full).expect(
                "jeu complet data/testmasses/full/ requis : jamais de repli sur l'échantillon",
            ))
        });
    let build = SolarBuild {
        root: &root,
        ds: &ds,
        test_masses: index,
        origin: solar_system_origin(),
        cfg: WorldConfig {
            snapshot_policy: SnapshotPolicy::default(),
            threads,
        },
    };
    let registries = Arc::new(pandora_content::builtin().expect("registres livrés"));
    if systems {
        World::new_solar(registries, &build, T0_TDB_S, &mut |_| {}).expect("monde")
    } else {
        World::new_solar_single_block(registries, &build, T0_TDB_S, &mut |_| {}).expect("monde")
    }
}

/// Position `[x, y, z]` en m d'un objet à `t`.
pub fn position(world: &World, id: ObjectId, t_tdb_s: f64) -> [f64; 3] {
    world.local_state_of(id, t_tdb_s).expect("état").position_m
}

pub fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3)
        .map(|c| (a[c] - b[c]) * (a[c] - b[c]))
        .sum::<f64>()
        .sqrt()
}
