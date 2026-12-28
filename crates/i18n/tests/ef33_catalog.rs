//! EF-33, CA-73 volet langue : catalogue Fluent réel, parité FR / EN, clés enregistrées (lot U2a).

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use pandora_i18n::{Arg, Catalog, I18nError, Lang, keys, missing_keys};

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

/// Identifiants de messages (`id =`) et d'attributs (`.attr =`) d'un fichier `.ftl`, ligne à ligne.
fn ftl_ids(text: &str) -> BTreeSet<String> {
    let mut ids = BTreeSet::new();
    let mut current = String::new();
    for line in text.lines() {
        let first = line.chars().next();
        if first.is_some_and(|c| c.is_ascii_alphabetic()) {
            if let Some((id, _)) = line.split_once('=') {
                current = id.trim().to_owned();
                ids.insert(current.clone());
            }
        } else if let Some(rest) = line.trim_start().strip_prefix('.')
            && let Some((attr, _)) = rest.split_once('=')
        {
            ids.insert(format!("{current}.{}", attr.trim()));
        }
    }
    ids
}

fn locale_files(lang: &str) -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("locales")
        .join(lang);
    let mut files: Vec<PathBuf> = fs::read_dir(&dir)
        .expect("locale dir")
        .map(|e| e.expect("entry").path())
        .collect();
    files.sort();
    files
}

fn en() -> Catalog {
    Catalog::new(Lang::En).expect("EN catalog parses")
}

fn fr() -> Catalog {
    Catalog::new(Lang::Fr).expect("FR catalog parses")
}

#[test]
fn ef33_every_key_exists_in_both_languages() {
    assert_eq!(missing_keys(Lang::En), Vec::<&str>::new());
    assert_eq!(missing_keys(Lang::Fr), Vec::<&str>::new());
}

#[test]
fn ef33_both_locales_define_the_same_messages_and_attributes() {
    let en_files = locale_files("en");
    let fr_files = locale_files("fr");
    let names = |files: &[PathBuf]| -> Vec<String> {
        files
            .iter()
            .map(|p| p.file_name().expect("name").to_string_lossy().into_owned())
            .collect()
    };
    assert_eq!(names(&en_files), names(&fr_files), "same file set");
    for (e, f) in en_files.iter().zip(&fr_files) {
        let en_ids = ftl_ids(&fs::read_to_string(e).expect("read en"));
        let fr_ids = ftl_ids(&fs::read_to_string(f).expect("read fr"));
        assert_eq!(en_ids, fr_ids, "{}", e.file_name().expect("name").display());
    }
}

#[test]
fn ef33_all_resources_parse() {
    assert!(Catalog::new(Lang::En).is_ok());
    assert!(Catalog::new(Lang::Fr).is_ok());
}

#[test]
fn ef33_default_language_is_english() {
    assert_eq!(Lang::default(), Lang::En);
}

#[test]
fn with_lang_switches_without_reloading() {
    let catalog = en();
    let switched = catalog.with_lang(Lang::Fr);
    assert_eq!(catalog.lang(), Lang::En);
    assert_eq!(switched.lang(), Lang::Fr);
    assert!(catalog.shares_resources_with(&switched));
    assert_ne!(
        catalog.tr(keys::ui::TIME_RESUME, &[]),
        switched.tr(keys::ui::TIME_RESUME, &[])
    );
}

#[test]
fn ef33_a_missing_key_shows_brackets_and_never_panics() {
    for catalog in [en(), fr()] {
        assert_eq!(catalog.tr("absent", &[]), "⟦absent⟧");
        assert_eq!(
            catalog.tr("absent", &[("x", Arg::Int(1)), ("y", Arg::Str("z"))]),
            "⟦absent⟧"
        );
        assert_eq!(catalog.tr("", &[]), "⟦⟧");
    }
}

#[test]
fn ef33_every_key_produced_by_world_and_app_is_registered() {
    let mut files = Vec::new();
    for krate in ["world", "app"] {
        rust_files(&crates_dir().join(krate).join("src"), &mut files);
    }
    let mut found = BTreeSet::new();
    for file in &files {
        let text = non_test_text(file);
        let mut rest = text.as_str();
        while let Some(start) = rest.find('"') {
            let after = &rest[start + 1..];
            let Some(end) = after.find('"') else { break };
            let literal = &after[..end];
            let is_key = ["world-", "time-", "ui-"].iter().any(|p| {
                literal.strip_prefix(p).is_some_and(|tail| {
                    !tail.is_empty()
                        && tail
                            .chars()
                            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
                })
            });
            if is_key {
                found.insert(literal.to_owned());
            }
            rest = &after[end + 1..];
        }
    }
    assert!(found.len() >= 32, "only {} keys found", found.len());
    let unregistered: Vec<&String> = found
        .iter()
        .filter(|k| !keys::ALL.contains(&k.as_str()))
        .collect();
    assert!(unregistered.is_empty(), "unregistered: {unregistered:?}");
}

#[test]
fn ef33_no_literal_text_in_ui_sources() {
    let forbidden = [
        ".label(\"",
        ".button(\"",
        ".heading(\"",
        ".on_hover_text(\"",
        "tr(\"",
    ];
    let mut files = Vec::new();
    rust_files(&crates_dir().join("ui").join("src"), &mut files);
    let mut offences = Vec::new();
    for file in &files {
        let text = non_test_text(file);
        for (n, line) in text.lines().enumerate() {
            let mut bad = forbidden.iter().any(|f| line.contains(f));
            for call in [".checkbox(", ".selectable_label("] {
                if let Some(at) = line.find(call)
                    && line[at..].contains('"')
                {
                    bad = true;
                }
            }
            if bad {
                offences.push(format!("{}:{}", file.display(), n + 1));
            }
        }
    }
    assert!(offences.is_empty(), "literal UI text: {offences:?}");
}

/// Noms anglais des corps de `data/bodies/bodies.json` (champ `"name"` des lignes qui ont un `horizons_id`).
fn body_names() -> Vec<String> {
    let path = crates_dir().join("../data/bodies/bodies.json");
    let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    text.lines()
        .filter(|l| l.contains("\"horizons_id\""))
        .filter_map(|l| {
            let tail = l.split("\"name\": \"").nth(1)?;
            Some(tail.split('"').next()?.to_owned())
        })
        .collect()
}

#[test]
fn the_fourteen_bodies_have_a_name_in_both_languages() {
    let names = body_names();
    assert_eq!(names.len(), 14, "{names:?}");
    for name in &names {
        let key = format!("body-{}", name.to_lowercase());
        assert!(keys::ALL.contains(&key.as_str()), "{key} not registered");
        for catalog in [en(), fr()] {
            let text = catalog.tr(&key, &[]);
            assert!(!text.is_empty() && !text.contains('⟦'), "{key}: {text}");
        }
        assert_eq!(en().tr(&key, &[]), *name, "EN name of {key}");
    }
    assert_eq!(fr().tr("body-saturn", &[]), "Saturne");
    assert_eq!(fr().tr("body-ceres", &[]), "Cérès");
    assert_eq!(fr().tr("body-sun", &[]), "Soleil");
    assert_eq!(fr().tr("body-earth", &[]), "Terre");
    assert_eq!(fr().tr("body-moon", &[]), "Lune");
    assert_eq!(fr().tr("body-pluto", &[]), "Pluton");
}

/// Tous les noms d'arguments `$nom` de tous les fichiers `.ftl`.
fn all_argument_names() -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for lang in ["en", "fr"] {
        for file in locale_files(lang) {
            let text = fs::read_to_string(file).expect("read");
            for part in text.split('$').skip(1) {
                let name: String = part
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
                    .collect();
                names.insert(name);
            }
        }
    }
    names
}

#[test]
fn arguments_carry_no_bidi_isolation_marks() {
    let names = all_argument_names();
    assert!(!names.is_empty());
    let args: Vec<(&str, Arg<'_>)> = names.iter().map(|n| (n.as_str(), Arg::Str("42"))).collect();
    for catalog in [en(), fr()] {
        for key in keys::ALL {
            let text = catalog.tr(key, &args);
            assert!(
                !text.contains('\u{2068}') && !text.contains('\u{2069}'),
                "{key}: {text:?}"
            );
        }
    }
    let with_arg = en().tr("world-out-of-range", &[("t_tdb_s", Arg::Str("1.5e9"))]);
    assert!(with_arg.contains("1.5e9"), "{with_arg}");
}

#[test]
fn world_out_of_range_and_time_keys_take_their_arguments() {
    let cases: &[(&str, &[(&str, &str)])] = &[
        ("world-out-of-range", &[("t_tdb_s", "7.5e8")]),
        (
            "world-rewind-before-anchor",
            &[("t_tdb_s", "1.1e8"), ("anchor_tdb_s", "2.2e8")],
        ),
        (
            "world-rewind-to-future",
            &[("t_tdb_s", "3.3e8"), ("time_tdb_s", "4.4e8")],
        ),
        (
            "world-jump-drops-runtime-objects",
            &[
                ("applied_events", "11"),
                ("pending_events", "12"),
                ("runtime_objects", "13"),
                ("created_regions", "14"),
                ("target_tdb_s", "5.5e8"),
            ],
        ),
        (
            "world-jump-changes-dropped",
            &[
                ("applied_events", "11"),
                ("pending_events", "12"),
                ("runtime_objects", "13"),
                ("created_regions", "14"),
                ("target_tdb_s", "5.5e8"),
            ],
        ),
        ("world-event-not-found", &[("event", "77")]),
        (
            "world-event-before-anchor",
            &[("epoch_tdb_s", "5.5e8"), ("anchor_tdb_s", "6.6e8")],
        ),
        (
            "world-event-before-present",
            &[("epoch_tdb_s", "5.5e8"), ("present_tdb_s", "6.6e8")],
        ),
        ("world-scenario-mismatch", &[("what", "regions")]),
        (
            "world-fidelity-unchanged",
            &[("region", "9"), ("level", "NBody")],
        ),
        ("world-fidelity-unbound-orbit", &[("object", "88")]),
        (
            "world-publish-object-omitted",
            &[("object", "31"), ("cause", "world-out-of-range")],
        ),
        ("time-invalid-date", &[("reason", "other")]),
        ("time-before-leap-table", &[("year", "1969")]),
        (
            "time-invalid-warp",
            &[
                ("s_per_s", "0.25e0"),
                ("min_s_per_s", "1e0"),
                ("max_s_per_s", "3.2e9"),
            ],
        ),
        (
            "ui-date-out-of-range",
            &[
                ("date", "1971-06-01 00:00:00"),
                ("min", "1976-01-01"),
                ("max", "2076-12-31"),
            ],
        ),
        ("ui-notice-event-applied", &[("event", "4")]),
        ("ui-progress-replay", &[("percent", "50")]),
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
fn i18n_error_has_a_registered_key() {
    let err = I18nError::Parse {
        lang: Lang::Fr,
        message: "boom".to_owned(),
    };
    assert!(keys::ALL.contains(&err.message_key()));
    let args = err.message_args();
    assert!(args.iter().any(|(k, v)| k == "message" && v == "boom"));
    assert!(args.iter().any(|(k, _)| k == "lang"));
    let text = en().tr(
        err.message_key(),
        &args
            .iter()
            .map(|(k, v)| (k.as_str(), Arg::Str(v.as_str())))
            .collect::<Vec<_>>(),
    );
    assert!(text.contains("boom"), "{text}");
}

#[test]
fn every_registered_key_is_unique() {
    let mut sorted = keys::ALL.to_vec();
    sorted.sort_unstable();
    let before = sorted.len();
    sorted.dedup();
    assert_eq!(before, sorted.len(), "duplicate key in keys::ALL");
}

/// Lot 3a d'E1.2 (CA-130, EF-33) : les 12 lunes simulées ; la liste est confrontée aux données par `pandora-ui` (`e12_3a_planet_mass`).
const SIMULATED_MOONS: [&str; 12] = [
    "Io", "Europa", "Ganymede", "Callisto", "Titan", "Miranda", "Ariel", "Umbriel", "Titania",
    "Oberon", "Triton", "Charon",
];

/// Lunes repliées dans une masse effective (`subsystems.json`, `folded`) et Phobos et Déimos (Mars).
const FOLDED_MOONS: [&str; 19] = [
    "401", "402", "505", "514", "515", "516", "601", "602", "603", "604", "605", "612", "715",
    "803", "804", "805", "806", "807", "808",
];

#[test]
fn the_twelve_moons_have_a_name_in_both_languages() {
    for name in SIMULATED_MOONS {
        let key = format!("body-{}", name.to_lowercase());
        assert!(keys::ALL.contains(&key.as_str()), "{key} not registered");
        assert_eq!(en().tr(&key, &[]), name, "EN name of {key}");
        assert!(!fr().tr(&key, &[]).contains('⟦'), "{key}");
    }
    assert_eq!(fr().tr("body-europa", &[]), "Europe");
    assert_eq!(en().tr("body-europa", &[]), "Europa");
    assert_eq!(fr().tr("body-ganymede", &[]), "Ganymède");
    assert_eq!(fr().tr("body-oberon", &[]), "Obéron");
}

#[test]
fn every_folded_moon_has_a_name_in_both_languages() {
    for id in FOLDED_MOONS {
        let key = format!("body-folded-{id}");
        assert!(keys::ALL.contains(&key.as_str()), "{key} not registered");
        for catalog in [en(), fr()] {
            assert!(!catalog.tr(&key, &[]).contains('⟦'), "{key}");
        }
    }
    assert_eq!(fr().tr("body-folded-505", &[]), "Amalthée");
    assert_eq!(en().tr("body-folded-402", &[]), "Deimos");
}

/// CA-130 : plus aucune « masse du système » dans les catalogues (la masse affichée est celle de la planète seule).
#[test]
fn no_catalog_speaks_of_the_system_mass() {
    for lang in ["en", "fr"] {
        let dir = crates_dir().join("i18n/locales").join(lang);
        for entry in fs::read_dir(&dir).expect("locales") {
            let path = entry.expect("entry").path();
            let text = fs::read_to_string(&path).expect("read").to_lowercase();
            for banned in ["masse du système", "system mass", "mass of the system"] {
                assert!(!text.contains(banned), "{banned} in {}", path.display());
            }
        }
    }
}

#[test]
fn an_out_of_range_date_refusal_does_not_name_a_scenario_when_a_game_is_loaded() {
    // Le même refus sert à la partie et au scénario (vu en 0.2.0) : il parle du fichier.
    for (catalog, wrong, right) in [(fr(), "scénario", "fichier"), (en(), "scenario", "file")] {
        let text = catalog.tr(
            keys::scenario::EPOCH_OUT_OF_RANGE,
            &[("t_tdb_s", Arg::Str("2100-01-01"))],
        );
        assert!(!text.contains(wrong) && text.contains(right), "{text}");
    }
}
