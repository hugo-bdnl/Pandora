//! Lot P8b0 : le monde garde les empreintes SHA-256 des fichiers de données qu'il a lus (`World::data_digests`),
//! éphémérides de la dérivation des masses-tests comprises (plan-p8.md § P8b0 ; ADR-0019, ADR-0014 point 3).
//! Données réelles : 14 corps massifs et l'ÉCHANTILLON de 18 masses-tests.
//!
//! | Test | Critère |
//! |---|---|
//! | `the_world_keeps_the_digests_of_every_file_it_read` | g1 : sources, corps, éphémérides, index, `.bin`, éphémérides des départs ; chemins uniques ; SHA-256 recalculé |
//! | `derivation_ephemerides_of_another_year_are_listed` | g2 : un groupe part de l'année précédente (E5) : son fichier d'éphémérides est listé |
//! | `jump_renews_the_digests` | g3 : après `jump_to`, la liste est celle d'une construction directe à la nouvelle date |
//! | `from_parts_world_has_no_digest` | g4 : monde assemblé par `from_parts` : liste vide |
//!
//! g5 (non-régression) : `p4b_testmass_world` (empreintes de production étendues à celles de la dérivation),
//! `p4b_product_path_golden` et le test CA-23 restent inchangés.

mod support;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use pandora_data::testmasses::{TestMassIndex, TestMassSet, load_index_of, load_year, start_epoch};
use pandora_data::{DataRoot, DataSet, calendar, initial_conditions, load, locate_root};
use pandora_model::galactic::solar_system_origin;
use pandora_model::{FileDigest, ObjectId, ObjectStore, Region, RegionId, StateVector};
use pandora_world::SolarBuild;
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::world::{RegionSlot, World, WorldConfig};
use sha2::{Digest, Sha256};

fn real() -> (DataRoot, DataSet) {
    let dir: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = locate_root(Some(&dir), Path::new(".")).expect("racine des données");
    let ds = load(&root).expect("chargement");
    (root, ds)
}

fn sample(root: &DataRoot, ds: &DataSet) -> Arc<TestMassIndex> {
    let index =
        load_index_of(root, &ds.sources, TestMassSet::Sample).expect("index de l'échantillon");
    Arc::new(index)
}

fn config() -> WorldConfig {
    WorldConfig {
        snapshot_policy: SnapshotPolicy::default(),
        threads: 2,
    }
}

fn built(root: &DataRoot, ds: &DataSet, index: &Arc<TestMassIndex>, t0: f64) -> World {
    let build = SolarBuild {
        root,
        ds,
        test_masses: Some(Arc::clone(index)),
        origin: solar_system_origin(),
        cfg: config(),
    };
    World::new_solar_with_categories(support::product_registry(), &build, t0, &mut |_| {})
        .expect("monde de production")
}

/// g2 : T0 = 2026-01-01 00:00 TDB, nœud de la grille. Lue par `start_epoch` (sonde du 2026-11-13), la dérivation de
/// l'échantillon y forme deux groupes : les astéroïdes et une comète partent du 2026-07-02 (année 2026, fichier
/// d'éphémérides de T0), mais les deux comètes 1048588 et 1048589 partent de la fenêtre du 2025-12-25 (T0 − 7 j) :
/// `ephemeris/2025.json` n'est lu que par cette dérivation (E5).
fn t0_with_a_group_starting_in_the_previous_year() -> f64 {
    calendar::jan_1_tdb_s(2026)
}

fn sha256_of(root: &DataRoot, path: &str) -> [u8; 32] {
    let bytes = std::fs::read(root.dir().join(path)).expect("fichier de données");
    Sha256::digest(&bytes).into()
}

fn paths(digests: &[FileDigest]) -> Vec<&str> {
    digests.iter().map(|d| d.path.as_str()).collect()
}

/// Années des fichiers d'éphémérides lus par la dérivation, recalculées ici sans le constructeur : un tronçon par
/// groupe d'époque de départ E, dont le massif part du nœud min(E, ancre) (D60 : pas de recalage).
fn derivation_years(
    root: &DataRoot,
    ds: &DataSet,
    index: &TestMassIndex,
    t0: f64,
) -> BTreeSet<i32> {
    let anchor = initial_conditions(root, ds, t0).unwrap().grid_epoch_tdb_s;
    let year = load_year(root, calendar::year_of_tdb_s(t0), index).unwrap();
    index
        .entries
        .iter()
        .map(|e| {
            start_epoch(e, &year.objects[&e.id], anchor)
                .unwrap()
                .epoch
                .t_tdb_s
        })
        .filter(|&epoch| epoch != anchor)
        .map(|epoch| calendar::year_of_tdb_s(epoch.min(anchor)))
        .collect()
}

#[test]
fn the_world_keeps_the_digests_of_every_file_it_read() {
    let (root, ds) = real();
    let index = sample(&root, &ds);
    let t0 = t0_with_a_group_starting_in_the_previous_year();
    let world = built(&root, &ds, &index, t0);
    let digests = world.data_digests();

    let unique: BTreeSet<&str> = paths(digests).into_iter().collect();
    assert_eq!(unique.len(), digests.len(), "chemins uniques : {digests:?}");

    let year = calendar::year_of_tdb_s(t0);
    let mut expected: BTreeSet<String> = [
        "data/sources.json".to_owned(),
        "data/bodies/bodies.json".to_owned(),
        // E1.2 (lot 1a) : le fichier des sous-systèmes et l'année de ses états relatifs.
        "data/bodies/subsystems.json".to_owned(),
        format!("data/ephemeris/{year}.json"),
        format!("data/ephemeris-subsystems/{year}.json"),
        "data/testmasses/index.json".to_owned(),
        format!("data/testmasses/{year}.bin"),
    ]
    .into();
    for y in derivation_years(&root, &ds, &index, t0) {
        expected.insert(format!("data/ephemeris/{y}.json"));
        expected.insert(format!("data/ephemeris-subsystems/{y}.json"));
    }
    let got: BTreeSet<String> = digests.iter().map(|d| d.path.clone()).collect();
    assert_eq!(got, expected);
    for d in digests {
        assert_eq!(d.sha256, sha256_of(&root, &d.path), "{}", d.path);
    }
}

#[test]
fn derivation_ephemerides_of_another_year_are_listed() {
    let (root, ds) = real();
    let index = sample(&root, &ds);
    let t0 = t0_with_a_group_starting_in_the_previous_year();
    let year = calendar::year_of_tdb_s(t0);
    assert!(
        derivation_years(&root, &ds, &index, t0).contains(&(year - 1)),
        "précondition : un groupe part de l'année précédente"
    );
    let world = built(&root, &ds, &index, t0);
    let previous = format!("data/ephemeris/{}.json", year - 1);
    let listed = world
        .data_digests()
        .iter()
        .find(|d| d.path == previous)
        .unwrap_or_else(|| panic!("{previous} absent de {:?}", paths(world.data_digests())));
    assert_eq!(listed.sha256, sha256_of(&root, &previous));
}

#[test]
fn jump_renews_the_digests() {
    let (root, ds) = real();
    let index = sample(&root, &ds);
    let mid_2030 = calendar::jan_1_tdb_s(2030) + 73.5 * 86_400.0;
    let target = t0_with_a_group_starting_in_the_previous_year();
    let mut world = built(&root, &ds, &index, mid_2030);
    let before = world.data_digests().to_vec();
    assert!(!paths(&before).contains(&"data/ephemeris/2025.json"));
    world.jump_to(&root, &ds, target).expect("saut");
    let direct = built(&root, &ds, &index, target);
    assert_eq!(world.data_digests(), direct.data_digests());
    assert_ne!(world.data_digests(), before.as_slice());
    assert!(paths(world.data_digests()).contains(&"data/ephemeris/2025.json"));
}

#[test]
fn from_parts_world_has_no_digest() {
    let reg = support::registry();
    let t0 = 0.0;
    let store = ObjectStore::empty()
        .with_object(support::object(1, "planet", "a", 0, 1.0e14, 1.0), &reg)
        .unwrap();
    let state = StateVector {
        position_m: [1.0e9, 0.0, 0.0],
        velocity_m_per_s: [0.0, 10.0, 0.0],
    };
    let slot = RegionSlot {
        region: Region {
            id: RegionId(0),
            name: "drift".to_owned(),
            origin: solar_system_origin(),
            fidelity: pandora_model::Fidelity::NBody,
            primary: None,
        },
        propagator: Box::new(support::DriftNBody::new(t0, vec![state])),
        locals: vec![ObjectId(1)],
    };
    let world = World::from_parts(reg, store, vec![slot], t0, config()).expect("monde");
    assert!(world.data_digests().is_empty());
}
