//! Lot U3b : toute clé produite par `content`, `events` et `world` pour les événements et les impacts a son texte FR et
//! EN, et les mentions obligatoires (EF-19, EF-27, EF-28, EF-29, EF-29b) disent ce que les critères exigent.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use pandora_i18n::{Arg, Catalog, Lang, keys};

/// Préfixes des clés produites par le noyau (plan U3 § 2.8).
const PREFIXES: &[&str] = &[
    "event-",
    "impact-",
    "crater-",
    "regime-",
    "debris-",
    "roche-",
    "tidal-",
    "spawn-",
    "provenance-",
    "stellar-",
    "collins-",
    "leinhardt-",
    "radius-",
];

/// Littéraux qui ressemblent à une clé sans en être une : noms de champs passés à `check_identifier`
/// (`world/src/world_scenario.rs`), jamais affichés.
const NOT_KEYS: &[&str] = &["event-id", "event-seq"];

fn crates_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates dir")
        .to_path_buf()
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap_or_else(|e| panic!("read_dir {}: {e}", dir.display())) {
        let path = entry.expect("dir entry").path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// Texte d'un fichier jusqu'à la première ligne `#[cfg(test)]` (exclue).
fn non_test_text(path: &Path) -> String {
    let text = fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    let mut kept = String::new();
    for line in text.lines() {
        if line.trim_start().starts_with("#[cfg(test)]") {
            break;
        }
        kept.push_str(line);
        kept.push('\n');
    }
    kept
}

fn string_literals(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find('"') {
        let after = &rest[start + 1..];
        let Some(end) = after.find('"') else { break };
        out.push(&after[..end]);
        rest = &after[end + 1..];
    }
    out
}

fn looks_like_key(literal: &str) -> bool {
    PREFIXES.iter().any(|p| {
        literal.strip_prefix(p).is_some_and(|tail| {
            !tail.is_empty()
                && tail
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        })
    })
}

fn producer_sources() -> Vec<PathBuf> {
    let mut files = Vec::new();
    for krate in ["content", "events", "world"] {
        rust_files(&crates_dir().join(krate).join("src"), &mut files);
    }
    files
}

fn registered(key: &str) -> bool {
    keys::ALL.contains(&key)
}

fn en() -> Catalog {
    Catalog::new(Lang::En).expect("EN catalog parses")
}

fn fr() -> Catalog {
    Catalog::new(Lang::Fr).expect("FR catalog parses")
}

#[test]
fn u3_every_key_produced_by_content_events_and_world_is_registered() {
    let mut found = BTreeSet::new();
    for file in producer_sources() {
        let text = non_test_text(&file);
        for literal in string_literals(&text) {
            if looks_like_key(literal) && !NOT_KEYS.contains(&literal) {
                found.insert(literal.to_owned());
            }
        }
    }
    assert!(found.len() >= 60, "only {} keys found", found.len());
    let without_text: Vec<&String> = found
        .iter()
        .filter(|k| {
            !registered(k)
                && !registered(&format!("ui-model-{k}"))
                && !registered(&format!("ui-event-kind-{k}"))
        })
        .collect();
    assert!(without_text.is_empty(), "no text for: {without_text:?}");
}

#[test]
fn u3_every_event_kind_has_a_label() {
    let mut kinds = BTreeSet::new();
    for file in producer_sources() {
        let text = non_test_text(&file);
        for line in text.lines() {
            if let Some(rest) = line.trim_start().strip_prefix("pub const KIND: &str = \"")
                && let Some((kind, _)) = rest.split_once('"')
            {
                kinds.insert(kind.to_owned());
            }
        }
    }
    assert_eq!(kinds.len(), 11, "{kinds:?}");
    for kind in &kinds {
        assert!(
            registered(&format!("ui-event-kind-{kind}")),
            "ui-event-kind-{kind}"
        );
    }
}

#[test]
fn u3_core_key_modules_have_the_documented_size() {
    assert_eq!(
        keys::events::ALL.len(),
        32,
        "12 erreurs, 7 titres, 11 avertissements, 2 mentions de formulaire"
    );
    assert_eq!(keys::impact::ALL.len(), 45, "19 grandeurs, 26 mentions");
    assert!(keys::events::ALL.iter().all(|k| k.starts_with("event-")));
    assert!(keys::impact::ALL.iter().all(|k| looks_like_key(k)));
}

#[test]
fn u3_model_and_kind_labels_exist_in_both_languages() {
    let models = [
        "impact-geometry",
        "impact-energy-reduced-mass",
        "collins-2005-crater",
        "leinhardt-stewart-2012-regime",
        "roche-fluid-murray-dermott-1999",
        "impact-perfect-merge",
        "tidal-entry-geometry",
    ];
    let kinds = [
        "modify-body",
        "spawn-body",
        "remove-body",
        "set-fidelity",
        "impact",
        "tidal-warning",
    ];
    let wanted = models
        .iter()
        .map(|m| format!("ui-model-{m}"))
        .chain(kinds.iter().map(|k| format!("ui-event-kind-{k}")));
    for key in wanted {
        assert!(registered(&key), "{key} not registered");
        for catalog in [en(), fr()] {
            let text = catalog.tr(&key, &[]);
            assert!(!text.contains('⟦') && !text.is_empty(), "{key}: {text}");
        }
    }
}

#[test]
fn ef27_atmosphere_mention_in_both_languages() {
    let key = "impact-atmosphere-not-modelled";
    assert!(fr().tr(key, &[]).contains("atmosphère non modélisée"));
    assert!(en().tr(key, &[]).contains("atmosphere not modelled"));
}

#[test]
fn ef28_regime_label_says_estimated_not_simulated() {
    let key = "impact-regime-estimated-not-simulated";
    assert!(fr().tr(key, &[]).contains("régime estimé, non simulé"));
    assert!(
        en().tr(key, &[])
            .contains("estimated regime, not simulated")
    );
}

#[test]
fn ef29_debris_labels_say_estimate() {
    let debris: Vec<&&str> = keys::ALL
        .iter()
        .filter(|k| k.starts_with("debris-"))
        .collect();
    assert_eq!(debris.len(), 2, "{debris:?}");
    for key in debris {
        assert!(fr().tr(key, &[]).contains("estimation"), "{key} FR");
        assert!(en().tr(key, &[]).contains("estimate"), "{key} EN");
    }
}

#[test]
fn ef29b_tidal_mention_in_both_languages() {
    let key = "impact-tidal-disruption-not-simulated";
    assert!(
        fr().tr(key, &[])
            .contains("limite de marée d'un corps fluide")
    );
    assert!(en().tr(key, &[]).contains("tidal limit of a fluid body"));
}

/// Valeur d'une constante `pub const NAME: f64 = <x>;` lue dans le source de `content` : les bornes du texte ne sont
/// pas écrites de mémoire.
fn content_constant(file: &str, name: &str) -> f64 {
    let path = crates_dir().join("content").join("src").join(file);
    let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    let prefix = format!("pub const {name}: f64 = ");
    let line = text
        .lines()
        .find_map(|l| l.trim_start().strip_prefix(&prefix))
        .unwrap_or_else(|| panic!("{name} absent de {file}"));
    let literal = line.split(';').next().expect("literal").trim();
    literal
        .parse()
        .unwrap_or_else(|e| panic!("{name} = {literal}: {e}"))
}

#[test]
fn ef19_star_mass_range_warning_names_the_domain() {
    let key = "event-warning-star-mass-range";
    let min = content_constant("stellar.rs", "DOMAIN_MIN_SOLAR");
    let max = content_constant("stellar.rs", "DOMAIN_MAX_SOLAR");
    let (min_en, max_en) = (format!("{min}"), format!("{max}"));
    let min_fr = min_en.replace('.', ",");
    let (fr_text, en_text) = (fr().tr(key, &[]), en().tr(key, &[]));
    assert!(fr_text.contains(&min_fr), "{fr_text}");
    assert!(fr_text.contains(&max_en), "{fr_text}");
    assert!(en_text.contains(&min_en), "{en_text}");
    assert!(en_text.contains(&max_en), "{en_text}");
    assert_eq!((min_en.as_str(), max_en.as_str()), ("0.179", "31"));
}

#[test]
fn d57_info_and_refusal_keys_differ() {
    let refusal = "world-jump-drops-runtime-objects";
    let info = "world-jump-changes-dropped";
    let args = [
        ("applied_events", Arg::Str("11")),
        ("pending_events", Arg::Str("12")),
        ("runtime_objects", Arg::Str("13")),
        ("created_regions", Arg::Str("14")),
        ("target_tdb_s", Arg::Str("5.5e8")),
    ];
    assert_ne!(refusal, info);
    assert_ne!(fr().tr(refusal, &args), fr().tr(info, &args));
    assert_ne!(en().tr(refusal, &args), en().tr(info, &args));
    assert!(fr().tr(info, &args).contains("ont été perdus"));
    assert!(en().tr(info, &args).contains("were lost"));
    assert!(fr().tr(refusal, &args).contains("Confirmez"));
    assert!(en().tr(refusal, &args).contains("Confirm"));
}

#[test]
fn u3_keys_with_arguments_render_them() {
    let cases: &[(&str, &[(&str, &str)])] = &[
        ("event-unknown-kind", &[("kind", "k-1")]),
        (
            "event-unsupported-version",
            &[("kind", "k-2"), ("version", "7")],
        ),
        ("event-invalid-payload", &[("reason", "raison-3")]),
        ("event-duplicate-id", &[("event", "41")]),
        ("event-duplicate-seq", &[("seq", "42")]),
        ("event-duplicate-kind", &[("kind", "k-4")]),
        ("event-not-a-test-mass", &[("object", "43")]),
        (
            "event-out-of-bounds",
            &[("quantity", "mass"), ("value", "1e40")],
        ),
        (
            "event-out-of-bounds",
            &[("quantity", "other"), ("value", "2e40")],
        ),
        ("event-aim-failed", &[("reason", "raison-5")]),
        ("event-requires-n-body", &[("object", "44")]),
        ("ui-event-date-past", &[]),
        (
            "ui-notice-tidal-group",
            &[
                ("body", "Rocher"),
                ("primary", "Terre"),
                ("count", "439"),
                ("date", "2027-03-02"),
            ],
        ),
        (
            "ui-form-star-out-of-domain",
            &[("min", "0.179"), ("max", "31")],
        ),
    ];
    for catalog in [en(), fr()] {
        for (key, args) in cases {
            let typed: Vec<(&str, Arg<'_>)> = args.iter().map(|(n, v)| (*n, Arg::Str(v))).collect();
            let text = catalog.tr(key, &typed);
            assert!(!text.contains('⟦'), "{key} missing");
            for (name, value) in *args {
                assert!(text.contains(value), "{key} ({name}) in {text:?}");
            }
        }
    }
}

#[test]
fn u3_ui_event_keys_are_registered_with_text() {
    for key in [
        "ui-event-date-past",
        "ui-events-button",
        "ui-events-title",
        "ui-journal-title",
        "ui-report-close",
        "ui-notice-view-report",
        "ui-inspector-modify",
        "ui-form-mass",
    ] {
        assert!(registered(key), "{key}");
        for catalog in [en(), fr()] {
            let text = catalog.tr(key, &[]);
            assert!(!text.is_empty() && !text.contains('⟦'), "{key}: {text}");
        }
    }
}
