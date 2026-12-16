//! P8a : aller-retour exact, événements connus / migrés / validés, avertissements, clés de messages (EF-31, EF-32,
//! ENF-19, ENF-23, EF-33). Tests a1, a7, a9, a12 du plan P8.

mod support;

use std::time::Instant;

use pandora_events::{EventError, EventKind, EventLog, EventOrigin};
use pandora_scenario::{ExportError, ImportError, ImportLimits, ImportWarning, parse, to_bytes};
use serde_json::{Value, json};
use support::{
    BUILD, FIRST_RUNTIME, KNOWN_GENERATORS, envelope, limits, mutated, registries, valid_scenario,
};

#[test]
fn a_scenario_roundtrips_through_bytes_exactly() {
    let mut s = valid_scenario();
    s.settings.warp_s_per_s = 1.797_693_134_862_315_7e308;
    s.present_tdb_s = 0.1;
    s.events[0].epoch_tdb_s = -0.0;
    s.events[1].payload =
        json!({ "zeta": 5e-324, "alpha": 0.1, "new": 1.797_693_134_862_315_7e308 });
    let bytes = to_bytes(&s).expect("écriture");
    let (back, warnings) = parse(&bytes, &registries(), &limits()).expect("relecture");
    assert_eq!(back, s);
    assert!(warnings.is_empty());
    assert_eq!(back.events[0].epoch_tdb_s.to_bits(), (-0.0f64).to_bits());
    assert_eq!(to_bytes(&back).unwrap(), bytes, "mêmes octets");
    assert_eq!(to_bytes(&s).unwrap(), bytes, "deux écritures, mêmes octets");

    let text = String::from_utf8(bytes).unwrap();
    assert!(text.contains("\n  \"format\""), "JSON indenté");
    assert!(
        text.find("\"alpha\"").unwrap() < text.find("\"zeta\"").unwrap(),
        "clés des charges triées"
    );
    let v: Value = serde_json::from_str(&text).unwrap();
    let hex = v["data_digests"][1]["sha256"].as_str().expect("chaîne");
    assert_eq!(hex, "ab".repeat(32));
    let first = v["data_digests"][0]["sha256"].as_str().unwrap();
    assert_eq!(first.len(), 64);
    assert!(
        first
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
    );
    assert_eq!(v["test_mass_set"], "sample");
}

#[test]
fn events_are_known_migrated_and_validated() {
    let reg = registries();
    let lim = limits();
    let with = |events| {
        let mut s = valid_scenario();
        s.events = events;
        support::compact(&s)
    };

    let unknown = with(vec![envelope(1, 1, 1.0, "nope", 1, Value::Null)]);
    assert_eq!(
        parse(&unknown, &reg, &lim).unwrap_err(),
        ImportError::Event(EventError::UnknownKind(EventKind("nope".into())))
    );

    let too_new = with(vec![envelope(
        1,
        1,
        1.0,
        "evolving",
        3,
        json!({ "new": 1 }),
    )]);
    assert_eq!(
        parse(&too_new, &reg, &lim).unwrap_err(),
        ImportError::Event(EventError::UnsupportedVersion {
            kind: EventKind("evolving".into()),
            version: 3
        })
    );

    let old = with(vec![envelope(
        1,
        1,
        1.0,
        "evolving",
        1,
        json!({ "old": 7 }),
    )]);
    let (s, _) = parse(&old, &reg, &lim).expect("migré puis validé");
    assert_eq!(
        s.events[0].schema_version, 2,
        "l'enveloppe porte le schéma courant"
    );
    assert_eq!(s.events[0].payload, json!({ "new": 7 }));

    let bad = with(vec![envelope(
        1,
        1,
        1.0,
        "strict",
        1,
        json!({ "bad": true }),
    )]);
    assert!(matches!(
        parse(&bad, &reg, &lim).unwrap_err(),
        ImportError::Event(EventError::InvalidPayload(_))
    ));

    let mut sim = envelope(9, 1, 1.0, "strict", 1, Value::Null);
    sim.origin = EventOrigin::Simulation;
    assert_eq!(
        parse(&with(vec![sim]), &reg, &lim).unwrap_err(),
        ImportError::SimulationEvent(9)
    );
}

#[test]
fn the_import_context_carries_the_limits_of_the_caller() {
    // `Evolving::validate` refuse un contexte sans la clé `k1` : la preuve que les limites de l'appelant arrivent.
    let reg = registries();
    let bytes = support::compact(&valid_scenario());
    let without_keys = ImportLimits {
        known_message_keys: &[],
        ..limits()
    };
    assert!(matches!(
        parse(&bytes, &reg, &without_keys).unwrap_err(),
        ImportError::Event(EventError::InvalidPayload(_))
    ));
    let other_floor = ImportLimits {
        first_runtime_object_id: FIRST_RUNTIME + 1,
        ..limits()
    };
    assert!(parse(&bytes, &reg, &other_floor).is_err());
    // L'époque du contexte est celle de l'enveloppe.
    let mut s = valid_scenario();
    s.events[1].payload = json!({ "new": 1, "t": 60.0 });
    assert!(parse(&support::compact(&s), &reg, &limits()).is_ok());
    s.events[1].payload = json!({ "new": 1, "t": 61.0 });
    assert!(parse(&support::compact(&s), &reg, &limits()).is_err());
}

#[test]
fn warnings_follow_enf23_and_build_rules() {
    let reg = registries();
    let lim = limits();
    let run = |f: &dyn Fn(&mut Value)| parse(&mutated(f), &reg, &lim);

    let (_, w) = run(&|v| v["generators"] = json!([["gen-a", KNOWN_GENERATORS[0].1]])).unwrap();
    assert!(w.is_empty(), "générateur connu, même version");

    let (_, w) = run(&|v| v["generators"] = json!([["gen-a", 2]])).unwrap();
    assert_eq!(
        w,
        vec![ImportWarning::GeneratorVersion {
            generator: "gen-a".into(),
            saved: 2,
            current: 3
        }]
    );

    let err = run(&|v| v["generators"] = json!([["gen-z", 1]])).unwrap_err();
    assert_eq!(err, ImportError::UnknownGenerator("gen-z".into()));

    let (_, w) = run(&|v| v["build_id"] = json!("build-2")).unwrap();
    assert_eq!(
        w,
        vec![ImportWarning::OtherBuild {
            saved: "build-2".into()
        }]
    );
    let (_, w) = run(&|v| v["build_id"] = json!("")).unwrap();
    assert!(w.is_empty(), "build vide : fichier non lié à un build");
    let (_, w) = run(&|v| v["build_id"] = json!(BUILD)).unwrap();
    assert!(w.is_empty());
}

fn ftl_messages(text: &str) -> Vec<(String, Vec<String>)> {
    text.lines()
        .filter(|l| !l.starts_with('#') && l.contains(" = "))
        .map(|l| {
            let (key, message) = l.split_once(" = ").unwrap();
            let vars = message
                .split("{ $")
                .skip(1)
                .map(|rest| rest.split_once(" }").unwrap().0.to_owned())
                .collect();
            (key.trim().to_owned(), vars)
        })
        .collect()
}

fn args(names: &[&str]) -> Vec<String> {
    names.iter().map(|n| (*n).to_owned()).collect()
}

#[test]
fn every_error_has_a_key_and_its_arguments() {
    let imports: Vec<(ImportError, &str, Vec<String>)> = vec![
        (
            ImportError::TooLarge,
            "scenario-too-large",
            args(&["max_bytes"]),
        ),
        (
            ImportError::Io("x".into()),
            "scenario-io",
            args(&["detail"]),
        ),
        (
            ImportError::Syntax("x".into()),
            "scenario-syntax",
            args(&["detail"]),
        ),
        (
            ImportError::UnknownFormat,
            "scenario-unknown-format",
            args(&[]),
        ),
        (
            ImportError::UnsupportedVersion(7),
            "scenario-unsupported-version",
            args(&["version", "current"]),
        ),
        (
            ImportError::PreMoons(1),
            "scenario-pre-moons",
            args(&["version"]),
        ),
        (
            ImportError::Invalid("x".into()),
            "scenario-invalid",
            args(&["detail"]),
        ),
        (
            ImportError::DuplicateId("e:1".into()),
            "scenario-duplicate-id",
            args(&["id"]),
        ),
        (
            ImportError::IdCollision(4),
            "scenario-id-collision",
            args(&["id"]),
        ),
        (
            ImportError::EpochOutOfRange(1.0),
            "scenario-epoch-out-of-range",
            args(&["t_tdb_s"]),
        ),
        (
            ImportError::UnknownMessageKey("k".into()),
            "scenario-unknown-message-key",
            args(&["key"]),
        ),
        (
            ImportError::Event(EventError::AimUnavailable),
            "scenario-event-invalid",
            args(&["cause"]),
        ),
        (
            ImportError::LimitExceeded {
                what: "events",
                max: 3,
            },
            "scenario-limit-exceeded",
            args(&["what", "max"]),
        ),
        (
            ImportError::NonFinite("t0".into()),
            "scenario-non-finite",
            args(&["field"]),
        ),
        (
            ImportError::SimulationEvent(2),
            "scenario-simulation-event",
            args(&["id"]),
        ),
        (
            ImportError::UnknownGenerator("g".into()),
            "scenario-unknown-generator",
            args(&["generator"]),
        ),
    ];
    let exports: Vec<(ExportError, &str, Vec<String>)> = vec![
        (
            ExportError::Io("x".into()),
            "scenario-export-io",
            args(&["detail"]),
        ),
        (
            ExportError::NonFinite("w".into()),
            "scenario-export-non-finite",
            args(&["field"]),
        ),
        (
            ExportError::TooLarge { bytes: 9 },
            "scenario-export-too-large",
            args(&["bytes", "max_bytes"]),
        ),
        (
            ExportError::LimitExceeded {
                what: "events",
                max: 3,
            },
            "scenario-export-limit-exceeded",
            args(&["what", "max"]),
        ),
    ];
    let warnings: Vec<(ImportWarning, &str, Vec<String>)> = vec![
        (
            ImportWarning::DataDigestMismatch { path: "p".into() },
            "scenario-warning-data-digest",
            args(&["path"]),
        ),
        (
            ImportWarning::GeneratorVersion {
                generator: "g".into(),
                saved: 1,
                current: 2,
            },
            "scenario-warning-generator-version",
            args(&["generator", "saved", "current"]),
        ),
        (
            ImportWarning::OtherBuild { saved: "b".into() },
            "scenario-warning-other-build",
            args(&["saved"]),
        ),
    ];
    let mut rows: Vec<(&'static str, Vec<String>, String, Vec<String>)> = Vec::new();
    let names = |a: Vec<(String, String)>| a.into_iter().map(|(k, _)| k).collect::<Vec<_>>();
    for (e, key, want) in &imports {
        rows.push((
            e.message_key(),
            names(e.message_args()),
            format!("{e:?}"),
            want.clone(),
        ));
        assert_eq!(e.message_key(), *key, "{e:?}");
    }
    for (e, key, want) in &exports {
        rows.push((
            e.message_key(),
            names(e.message_args()),
            format!("{e:?}"),
            want.clone(),
        ));
        assert_eq!(e.message_key(), *key, "{e:?}");
    }
    for (e, key, want) in &warnings {
        rows.push((
            e.message_key(),
            names(e.message_args()),
            format!("{e:?}"),
            want.clone(),
        ));
        assert_eq!(e.message_key(), *key, "{e:?}");
    }
    for (_, got, what, want) in &rows {
        assert_eq!(got, want, "arguments de {what}");
    }
    let mut keys: Vec<&str> = rows.iter().map(|r| r.0).collect();
    keys.sort_unstable();
    keys.dedup();
    assert_eq!(keys.len(), rows.len(), "une clé par variante");

    // Les textes (fr, en) définissent exactement ces clés, avec ces arguments.
    for text in [
        include_str!("../../i18n/locales/fr/errors-scenario.ftl"),
        include_str!("../../i18n/locales/en/errors-scenario.ftl"),
    ] {
        let defined = ftl_messages(text);
        assert_eq!(defined.len(), rows.len(), "autant de messages que de clés");
        for (key, _, what, want) in &rows {
            let (_, vars) = defined
                .iter()
                .find(|(k, _)| k == key)
                .unwrap_or_else(|| panic!("clé {key} absente des .ftl ({what})"));
            let mut vars = vars.clone();
            vars.sort_unstable();
            vars.dedup();
            let mut want = want.clone();
            // U4b (b2) : les trois phrases génériques n'intègrent plus `$detail` ; l'argument reste disponible pour le journal.
            if ["scenario-io", "scenario-syntax", "scenario-invalid"].contains(key) {
                want.retain(|v| v != "detail");
            }
            want.sort_unstable();
            assert_eq!(vars, want, "variables du message {key}");
        }
    }
    // Les clés sont enregistrées dans `i18n::keys::scenario` (le crate `scenario` ne dépend pas d'`i18n`).
    let registered = include_str!("../../i18n/src/keys/scenario.rs");
    for key in &keys {
        assert!(
            registered.contains(&format!("\"{key}\"")),
            "{key} non enregistrée"
        );
    }
}

#[test]
fn from_envelopes_of_ten_thousand_events_is_fast() {
    let events: Vec<_> = (0..10_000u64)
        .map(|i| {
            envelope(
                i,
                i,
                ((i * 7919) % 10_000) as f64,
                "strict",
                1,
                json!({ "i": i }),
            )
        })
        .collect();
    let start = Instant::now();
    let log = EventLog::from_envelopes(events).expect("journal");
    let elapsed = start.elapsed();
    assert_eq!(log.len(), 10_000);
    let epochs: Vec<f64> = log.iter().map(|e| e.epoch_tdb_s).collect();
    assert!(epochs.windows(2).all(|w| w[0] <= w[1]));
    assert!(
        elapsed.as_secs_f64() < 1.0,
        "10 000 enveloppes en {elapsed:?}"
    );
}
