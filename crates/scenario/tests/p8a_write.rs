//! P8a : écriture atomique et refus de contenu invalide (ADR-0014 point 4, EF-31). Test a13 du plan P8.

mod support;

use pandora_scenario::{
    ExportError, MAX_BYTES, MAX_EVENTS, MAX_TEXT_CHARS, MAX_USER_IDENTIFIER, parse, read_file,
    to_bytes, write_file,
};
use serde_json::json;
use support::{TempDir, envelope, limits, registries, valid_scenario};

#[test]
fn write_is_atomic_and_refuses_bad_content() {
    let dir = TempDir::new("write");
    let target = dir.file("scenario.pandora.json");
    std::fs::write(&target, b"ancien contenu").unwrap();
    let untouched = |dir: &TempDir| {
        assert_eq!(
            std::fs::read(dir.file("scenario.pandora.json")).unwrap(),
            b"ancien contenu"
        );
        assert_eq!(
            dir.names(),
            vec!["scenario.pandora.json".to_owned()],
            "aucun .tmp restant"
        );
    };

    let mut nan = valid_scenario();
    nan.settings.warp_s_per_s = f64::NAN;
    assert!(matches!(
        write_file(&target, &nan).unwrap_err(),
        ExportError::NonFinite(_)
    ));
    untouched(&dir);
    let mut inf = valid_scenario();
    inf.view.as_mut().unwrap().orientation_xyzw[2] = f64::INFINITY;
    assert!(matches!(
        write_file(&target, &inf).unwrap_err(),
        ExportError::NonFinite(_)
    ));
    untouched(&dir);
    let mut late = valid_scenario();
    late.events[0].epoch_tdb_s = f64::NEG_INFINITY;
    assert!(matches!(
        to_bytes(&late).unwrap_err(),
        ExportError::NonFinite(_)
    ));

    let mut big = valid_scenario();
    big.events[1].payload = json!({ "new": "x".repeat(usize::try_from(MAX_BYTES).unwrap()) });
    match write_file(&target, &big).unwrap_err() {
        ExportError::TooLarge { bytes } => assert!(bytes > MAX_BYTES),
        other => panic!("TooLarge attendu : {other:?}"),
    }
    untouched(&dir);

    let missing = dir.file("absent").join("s.json");
    assert!(matches!(
        write_file(&missing, &valid_scenario()).unwrap_err(),
        ExportError::Io(_)
    ));
    untouched(&dir);

    // Cible impossible à remplacer (un dossier) : refus, fichier temporaire retiré.
    let dir_target = dir.file("cible-dossier");
    std::fs::create_dir(&dir_target).unwrap();
    assert!(matches!(
        write_file(&dir_target, &valid_scenario()).unwrap_err(),
        ExportError::Io(_)
    ));
    assert_eq!(
        dir.names(),
        vec![
            "cible-dossier".to_owned(),
            "scenario.pandora.json".to_owned()
        ]
    );
}

#[test]
fn a_successful_write_replaces_the_existing_target() {
    let dir = TempDir::new("replace");
    let target = dir.file("s.pandora.json");
    std::fs::write(&target, b"ancien contenu").unwrap();
    let s = valid_scenario();
    write_file(&target, &s).expect("écriture");
    assert_eq!(std::fs::read(&target).unwrap(), to_bytes(&s).unwrap());
    assert_eq!(dir.names(), vec!["s.pandora.json".to_owned()]);
    let (back, warnings) = read_file(&target, &registries(), &limits()).expect("relecture");
    assert_eq!(back, s);
    assert!(warnings.is_empty());
    // Une seconde écriture identique donne les mêmes octets.
    let first = std::fs::read(&target).unwrap();
    write_file(&target, &s).unwrap();
    assert_eq!(std::fs::read(&target).unwrap(), first);
    assert!(parse(&first, &registries(), &limits()).is_ok());
}

/// m4 de la revue P8 : l'export applique les bornes de l'import ; un fichier écrit est toujours relisible.
#[test]
fn export_applies_the_import_limits() {
    let dir = TempDir::new("export-limits");
    let target = dir.file("scenario.pandora.json");
    let events = |n: usize| -> Vec<_> {
        (0..n as u64)
            .map(|i| envelope(i, i, 1.0, "strict", 1, json!({})))
            .collect()
    };

    let mut s = valid_scenario();
    s.events = events(MAX_EVENTS);
    let bytes = to_bytes(&s).expect("MAX_EVENTS est permis");
    assert!(parse(&bytes, &registries(), &limits()).is_ok());
    s.events = events(MAX_EVENTS + 1);
    let expected = ExportError::LimitExceeded {
        what: "events",
        max: MAX_EVENTS,
    };
    assert_eq!(to_bytes(&s).unwrap_err(), expected);
    assert_eq!(write_file(&target, &s).unwrap_err(), expected);
    assert!(!target.exists(), "rien d'écrit");
    assert!(dir.names().is_empty(), "aucun .tmp restant");

    let mut s = valid_scenario();
    s.build_id = "é".repeat(MAX_TEXT_CHARS);
    assert!(to_bytes(&s).is_ok());
    s.build_id = "é".repeat(MAX_TEXT_CHARS + 1);
    assert_eq!(
        to_bytes(&s).unwrap_err(),
        ExportError::LimitExceeded {
            what: "text",
            max: MAX_TEXT_CHARS
        }
    );
    let mut s = valid_scenario();
    s.regions[0].name = "n".repeat(MAX_TEXT_CHARS + 1);
    assert!(matches!(
        to_bytes(&s).unwrap_err(),
        ExportError::LimitExceeded { what: "text", .. }
    ));

    let mut s = valid_scenario();
    s.events[0].seq = MAX_USER_IDENTIFIER;
    assert!(matches!(
        to_bytes(&s).unwrap_err(),
        ExportError::LimitExceeded {
            what: "event-seq",
            ..
        }
    ));
    let mut s = valid_scenario();
    s.events[0].id = pandora_model::EventId(MAX_USER_IDENTIFIER);
    assert!(matches!(
        to_bytes(&s).unwrap_err(),
        ExportError::LimitExceeded {
            what: "event-id",
            ..
        }
    ));
}
