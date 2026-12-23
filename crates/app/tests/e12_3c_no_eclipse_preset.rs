//! Lot 3c d'E1.2, CA-126 (EF-04b (7)) : aucune vue, aucun préréglage ni raccourci d'éclipse dans l'interface ni dans les
//! catalogues. Contrôle automatique : aucun texte de l'interface (clés et textes FR et EN), aucun préréglage de tir, aucun
//! scénario livré et aucun code de l'interface (`crates/ui/src`, hors commentaires) ne parle d'éclipse ; l'éclipse reste un
//! phénomène que l'utilisateur provoque lui-même par la physique.

mod support;

use std::path::Path;

use pandora_i18n::{Catalog, Lang};
use support::Fixture;

/// Vrai si `text` contient « éclipse » (toutes graphies, casse et accents ignorés), jamais « écliptique ».
fn mentions_eclipse(text: &str) -> bool {
    let folded: String = text
        .to_lowercase()
        .chars()
        .map(|c| if c == 'é' || c == 'è' { 'e' } else { c })
        .collect();
    folded.contains("eclips")
}

/// Fichiers `.rs` de `dir` (récursif), sans les lignes de commentaire.
fn code_lines(dir: &Path, out: &mut Vec<(String, String)>) {
    for entry in std::fs::read_dir(dir).expect("dossier") {
        let path = entry.expect("entrée").path();
        if path.is_dir() {
            code_lines(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            let source = std::fs::read_to_string(&path).expect("source");
            for line in source.lines().filter(|l| !l.trim_start().starts_with("//")) {
                out.push((path.display().to_string(), line.to_owned()));
            }
        }
    }
}

#[test]
fn the_detector_sees_an_eclipse_and_ignores_the_ecliptic() {
    for text in ["Eclipse", "éclipse totale", "ECLIPSES", "Vue d'éclipse"] {
        assert!(mentions_eclipse(text), "{text}");
    }
    for text in [
        "Ecliptic north",
        "écliptique",
        "Lune",
        "ui-view-camera-free",
    ] {
        assert!(!mentions_eclipse(text), "{text}");
    }
}

#[test]
fn ca126_no_eclipse_view_preset_or_shortcut_in_the_interface_or_the_catalogs() {
    // 1. Clés et textes des deux langues.
    for lang in [Lang::En, Lang::Fr] {
        let catalog = Catalog::new(lang).expect("catalogue");
        for key in pandora_i18n::keys::ALL {
            assert!(!mentions_eclipse(key), "clé « {key} »");
            // Seule exception : TX-11 de la spec 005, qui dit ce que la simulation ne calcule PAS (deux étoiles).
            if *key == "ui-creator-tx11" {
                continue;
            }
            let text = catalog.tr(key, &[]);
            assert!(!mentions_eclipse(&text), "{lang:?} {key} : {text}");
        }
    }
    // 2. Préréglages de tir et limites tirés des données, comme l'application les remplit.
    let fx = Fixture::load();
    let cache = fx.events_cache();
    assert!(!mentions_eclipse(&format!("{:?}", cache.presets)));
    assert!(!mentions_eclipse(&format!("{:?}", cache.limits)));
    // 3. Scénarios livrés (noms et contenu) et code de l'interface (hors commentaires).
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for entry in std::fs::read_dir(root.join("data").join("scenarios")).expect("scénarios") {
        let path = entry.expect("entrée").path();
        assert!(!mentions_eclipse(&path.display().to_string()), "{path:?}");
        let content = std::fs::read_to_string(&path).expect("scénario");
        assert!(!mentions_eclipse(&content), "{path:?}");
    }
    let mut lines = Vec::new();
    code_lines(&root.join("crates").join("ui").join("src"), &mut lines);
    code_lines(&root.join("crates").join("i18n").join("src"), &mut lines);
    assert!(lines.len() > 1_000, "le scan couvre le code de l'interface");
    for (file, line) in lines {
        assert!(!mentions_eclipse(&line), "{file} : {line}");
    }
}
