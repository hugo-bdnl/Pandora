//! Lot U4b : textes de l'interface de fichier (EF-33, A-36). b1 refus de chargement, b2 phrases sans détail brut,
//! b3 valeurs de `what`, plus les clés `ui-file-*`, `ui-notice-*`, `ui-demo-*` et `ui-event-historical`.

use pandora_i18n::{Arg, Catalog, Lang, keys};

const LANGS: [Lang; 2] = [Lang::En, Lang::Fr];

fn catalog(lang: Lang) -> Catalog {
    Catalog::new(lang).expect("catalogue")
}

fn assert_has_text(catalog: &Catalog, lang: Lang, key: &str) {
    let text = catalog.tr(key, &[]);
    assert!(
        !text.trim().is_empty() && !text.contains('⟦'),
        "{lang:?} {key}: {text:?}"
    );
}

/// Clés de refus d'un chargement (scénario ou partie), de la fiche U4b b1.
fn load_rejection_keys() -> Vec<&'static str> {
    let prefixes = ["scenario-", "save-", "world-scenario-", "world-save-"];
    let mut found: Vec<&'static str> = keys::ALL
        .iter()
        .copied()
        .filter(|k| prefixes.iter().any(|p| k.starts_with(p)))
        .collect();
    found.extend([
        keys::world::EVENT_HISTORICAL,
        keys::world::REPLAY_STOPPED,
        keys::data::TESTMASSES_SAMPLE_FALLBACK,
        keys::data::ROOT_NOT_FOUND,
        keys::data::MISSING_SOURCE,
        keys::time::INVALID_WARP,
    ]);
    found
}

#[test]
fn every_load_rejection_key_has_fr_and_en_texts() {
    let rejections = load_rejection_keys();
    assert!(
        rejections.len() > 30,
        "famille trouvée : {}",
        rejections.len()
    );
    for lang in LANGS {
        let c = catalog(lang);
        for key in &rejections {
            assert!(keys::ALL.contains(key), "{key} absent de keys::ALL");
            assert_has_text(&c, lang, key);
        }
    }
}

#[test]
fn scenario_sentences_no_longer_embed_the_detail() {
    for lang in LANGS {
        let c = catalog(lang);
        for key in [
            keys::scenario::IO,
            keys::scenario::SYNTAX,
            keys::scenario::INVALID,
        ] {
            let text = c.tr(key, &[("detail", Arg::Str("VALEUR-BRUTE"))]);
            assert!(!text.contains("VALEUR-BRUTE"), "{lang:?} {key}: {text}");
            assert!(!text.contains('⟦') && !text.trim().is_empty());
        }
    }
    for file in [
        include_str!("../locales/fr/errors-scenario.ftl"),
        include_str!("../locales/en/errors-scenario.ftl"),
    ] {
        for line in file.lines() {
            let embeds = line.contains("$detail");
            let exported_or_io = line.starts_with("scenario-export-io");
            // Seul le message d'écriture garde son détail : il n'est pas dans la famille de lecture d'A-36.
            assert!(!embeds || exported_or_io, "{line}");
        }
    }
}

#[test]
fn every_what_value_has_a_text() {
    assert_eq!(keys::ui::WHAT_VALUES.len(), 15);
    for lang in LANGS {
        let c = catalog(lang);
        for value in keys::ui::WHAT_VALUES {
            let key = format!("ui-what-{value}");
            assert!(keys::ALL.contains(&key.as_str()), "{key} absent");
            assert_has_text(&c, lang, &key);
        }
    }
}

/// `(clé, arguments)` : clés de l'interface de fichier, de la démo et du badge.
const UI_KEYS: &[(&str, &[&str])] = &[
    ("ui-file-menu", &[]),
    ("ui-file-save-game", &[]),
    ("ui-file-load-game", &[]),
    ("ui-file-export-scenario", &[]),
    ("ui-file-import-scenario", &[]),
    ("ui-file-demo", &[]),
    ("ui-file-save-game-title", &[]),
    ("ui-file-load-game-title", &[]),
    ("ui-file-export-scenario-title", &[]),
    ("ui-file-import-scenario-title", &[]),
    ("ui-file-filter-game", &[]),
    ("ui-file-filter-scenario", &[]),
    ("ui-file-confirm-discard", &[]),
    ("ui-file-confirm-continue", &[]),
    ("ui-file-confirm-cancel", &[]),
    ("ui-file-overwrite", &["file"]),
    ("ui-file-path-protected", &["folder"]),
    ("ui-file-busy", &[]),
    ("ui-notice-scenario-imported", &["file"]),
    ("ui-notice-scenario-exported", &["file"]),
    ("ui-notice-game-saved", &["file"]),
    ("ui-notice-game-loaded", &["file"]),
    ("ui-notice-detail", &["detail"]),
    ("ui-demo-label", &[]),
    ("ui-demo-loading", &[]),
    ("ui-demo-flying", &[]),
    ("ui-demo-firing", &[]),
    ("ui-demo-cruise", &[]),
    ("ui-demo-approach", &[]),
    ("ui-demo-report", &[]),
    ("ui-demo-done", &[]),
    ("ui-event-historical", &[]),
    ("ui-event-historical-hint", &[]),
];

#[test]
fn every_file_demo_and_history_key_has_texts_that_carry_their_arguments() {
    for lang in LANGS {
        let c = catalog(lang);
        for (key, args) in UI_KEYS {
            assert!(keys::ALL.contains(key), "{key} absent de keys::ALL");
            assert_has_text(&c, lang, key);
            for name in *args {
                let text = c.tr(key, &[(*name, Arg::Str("VALEUR"))]);
                assert!(text.contains("VALEUR"), "{lang:?} {key} ({name}): {text}");
            }
        }
    }
}

#[test]
fn the_file_notice_keys_are_the_ones_the_app_emits() {
    assert_eq!(
        keys::ui::NOTICE_SCENARIO_IMPORTED,
        "ui-notice-scenario-imported"
    );
    assert_eq!(
        keys::ui::NOTICE_SCENARIO_EXPORTED,
        "ui-notice-scenario-exported"
    );
    assert_eq!(keys::ui::NOTICE_GAME_SAVED, "ui-notice-game-saved");
    assert_eq!(keys::ui::NOTICE_GAME_LOADED, "ui-notice-game-loaded");
}
