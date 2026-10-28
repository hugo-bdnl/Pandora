//! Contrôle du jeu complet `data/testmasses/full/` par le chargeur de production (ADR-0019). **Ignoré par défaut** : le
//! jeu complet est généré hors git (≈ 14 h) et absent d'un clone neuf. À lancer après l'extraction, en dernière étape :
//!
//! ```text
//! cargo test -p pandora-data --test testmasses_full --locked -- --ignored
//! ```
//!
//! (ou `python tools/data/cli.py verify --rust`). Le test charge l'index en lisant explicitement `Full` (jamais de repli),
//! les 101 fichiers annuels, et compare l'index et les empreintes au manifeste versionné.

use std::path::Path;

use pandora_data::testmasses::{TestMassSet, load_index_of, load_year};
use pandora_data::{load, locate_root};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
struct Manifest {
    objects: usize,
    years: usize,
    index_sha256: String,
    files: BTreeMap<String, String>,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
#[ignore = "jeu complet généré hors git : lancer avec --ignored après l'extraction"]
fn the_full_set_loads_with_the_production_loader_and_matches_the_manifest() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = locate_root(Some(&dir), Path::new(".")).expect("racine");
    let ds = load(&root).expect("chargement des données");
    let index = load_index_of(&root, &ds.sources, TestMassSet::Full)
        .expect("index du jeu complet (absent ou invalide)");
    assert_eq!(index.set, TestMassSet::Full);
    let manifest: Manifest = serde_json::from_slice(
        &std::fs::read(dir.join("tools/data/manifests/testmasses-full.json")).expect("manifeste"),
    )
    .expect("JSON du manifeste");
    assert_eq!(index.entries.len(), manifest.objects);
    assert_eq!(index.files.len(), manifest.years);
    assert_eq!(hex(&index.digest.sha256), manifest.index_sha256);
    let mut states = 0usize;
    for &year in index.files.keys() {
        let y = load_year(&root, year, &index).unwrap_or_else(|e| panic!("{year} : {e:?}"));
        assert_eq!(y.objects.len(), index.entries.len(), "{year}");
        states += y.objects.values().map(Vec::len).sum::<usize>();
        // l'empreinte lue est celle de `files`, et celle du manifeste versionné
        assert_eq!(y.digest.sha256, index.files[&year], "{year}");
        assert_eq!(
            hex(&y.digest.sha256),
            manifest.files[&year.to_string()],
            "{year}"
        );
    }
    eprintln!(
        "jeu complet : {} objets, {} années, {states} états",
        index.entries.len(),
        index.files.len()
    );
}
