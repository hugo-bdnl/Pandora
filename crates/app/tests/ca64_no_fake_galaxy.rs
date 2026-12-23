//! CA-64 (lot R3e) : aucun objet généré ni galaxie factice dans le produit. Le monde de production et les sources de
//! rendu et d'application sont examinés ; la capture 6 (10^5 au) en est la preuve visuelle, validée par l'owner.

mod support;

use std::path::{Path, PathBuf};

use pandora_model::Provenance;
use support::Fixture;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn is_generated(p: &Provenance) -> bool {
    match p {
        Provenance::Generated { .. } => true,
        Provenance::Modified { rule, .. } => rule.as_deref().is_some_and(is_generated),
        _ => false,
    }
}

#[test]
fn ca64_product_world_has_no_generated_object() {
    let fixture = Fixture::load();
    // Monde du produit : 14 corps et l'échantillon de masses-tests (`ProductSource::new`).
    let world = fixture.world(true);
    let mut seen = 0usize;
    for object in world.objects().iter() {
        seen += 1;
        assert!(
            !is_generated(&object.provenance),
            "{} : provenance générée",
            object.name
        );
        assert!(
            !is_generated(&object.state_provenance),
            "{} : état généré",
            object.name
        );
        assert_ne!(object.category.0, "procgen", "{} : catégorie", object.name);
        assert!(
            !object.category.0.to_lowercase().contains("galax"),
            "{} : catégorie galaxie",
            object.name
        );
        for (key, quantity) in &object.properties {
            assert!(
                !is_generated(&quantity.provenance),
                "{} : propriété {key:?} générée",
                object.name
            );
        }
    }
    assert!(seen >= 14, "monde incomplet : {seen} objets");
}

/// Exceptions nommées (fichier, fragment de ligne) : un commentaire d'historique et le test qui interdit la passe
/// `galaxy`. Aucune n'est un identifiant de code qui dessine quoi que ce soit.
const HISTORY_EXCEPTIONS: &[(&str, &str)] = &[
    ("frame_graph.rs", "la galaxie factice du prototype est"),
    ("frame_graph.rs", "fn no_galaxy_slot"),
    ("frame_graph.rs", "PASS_NAMES.contains(&\"galaxy\")"),
    // EF-54 : surfaces générées des planètes créées, pas des galaxies.
    ("surfaces.rs", "use pandora_procgen::surface as generator;"),
];

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{} : {e}", dir.display())) {
        let path = entry.expect("entrée").path();
        if path.is_dir() {
            collect(&path, out);
        } else if path
            .extension()
            .is_some_and(|e| e == "rs" || e == "wgsl" || e == "toml")
        {
            out.push(path);
        }
    }
}

fn is_exception(file: &Path, line: &str) -> bool {
    let name = file.file_name().and_then(|n| n.to_str()).unwrap_or("");
    HISTORY_EXCEPTIONS
        .iter()
        .any(|(f, fragment)| *f == name && line.contains(fragment))
}

#[test]
fn ca64_no_procgen_or_galaxy_in_render_and_app_sources() {
    let root = repo_root();
    let mut files = Vec::new();
    for dir in [
        "crates/render/src",
        "crates/render/shaders",
        "crates/app/src",
    ] {
        collect(&root.join(dir), &mut files);
    }
    assert!(files.len() > 30, "sources introuvables : {}", files.len());
    let mut hits = Vec::new();
    let mut used_exceptions = 0;
    for file in &files {
        let text = std::fs::read_to_string(file).expect("lecture");
        for (n, line) in text.lines().enumerate() {
            let lower = line.to_lowercase();
            if !(lower.contains("procgen") || lower.contains("galax")) {
                continue;
            }
            if is_exception(file, line) {
                used_exceptions += 1;
            } else {
                hits.push(format!("{}:{} : {}", file.display(), n + 1, line.trim()));
            }
        }
    }
    assert!(
        hits.is_empty(),
        "procgen ou galaxie dans le rendu ou l'application :\n{}",
        hits.join("\n")
    );
    assert!(
        used_exceptions == HISTORY_EXCEPTIONS.len(),
        "{used_exceptions} exceptions utilisées sur {} déclarées (liste périmée)",
        HISTORY_EXCEPTIONS.len()
    );
}
