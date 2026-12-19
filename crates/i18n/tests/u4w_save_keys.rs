//! Lot U4w, test w2 : les clés de la partie instantanée (A-38, A-40, A-41) sont enregistrées et ont leurs textes FR et EN.

use pandora_i18n::{Arg, Catalog, Lang, keys};

/// `(clé, arguments)` : chaque clé d'A-40 et d'A-41, plus la réponse de l'hôte avant U4j (A-38).
const SAVE_KEYS: &[(&str, &[&str])] = &[
    ("save-io", &["detail"]),
    ("save-too-large", &["max_bytes"]),
    ("save-signature", &[]),
    ("save-version-unsupported", &["version", "current"]),
    ("save-state-obsolete", &["version"]),
    ("save-pre-moons", &["version"]),
    ("save-pre-barycentre-gm", &[]),
    ("save-syntax", &["detail"]),
    ("save-invalid", &["detail"]),
    ("save-section", &["what"]),
    ("world-save-mismatch", &["what"]),
    ("world-save-provenance", &["object"]),
    ("world-save-simulation-event", &["event"]),
    ("world-save-halted", &[]),
    ("world-event-historical", &["event"]),
    ("world-command-unavailable", &[]),
];

#[test]
fn every_save_key_has_fr_and_en_texts() {
    for lang in [Lang::En, Lang::Fr] {
        let catalog = Catalog::new(lang).expect("catalogue");
        for (key, args) in SAVE_KEYS {
            assert!(keys::ALL.contains(key), "{key} absent de keys::ALL");
            for name in *args {
                let typed = [(*name, Arg::Str("VALEUR"))];
                let text = catalog.tr(key, &typed);
                assert!(
                    !text.is_empty() && !text.contains('⟦'),
                    "{lang:?} {key}: {text}"
                );
                // `detail` s'affiche sur une ligne à part (A-36) : le texte ne l'embarque pas.
                let embedded = text.contains("VALEUR");
                assert_eq!(
                    embedded,
                    *name != "detail",
                    "{lang:?} {key} ({name}): {text}"
                );
            }
            let text = catalog.tr(key, &[]);
            assert!(
                !text.is_empty() && !text.contains('⟦'),
                "{lang:?} {key}: {text}"
            );
        }
    }
}

#[test]
fn the_save_container_keys_are_the_save_family() {
    let family: Vec<&str> = keys::save::ALL.to_vec();
    let expected: Vec<&str> = SAVE_KEYS
        .iter()
        .map(|(k, _)| *k)
        .filter(|k| k.starts_with("save-"))
        .collect();
    assert_eq!(family, expected);
}
