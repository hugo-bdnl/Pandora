//! P8a : refus à la frontière d'un fichier non fiable (EF-32, ENF-19, ADR-0014 § Preuves P8). Tests a2 à a6, a8, a10,
//! a11 du plan P8.

mod support;

use std::time::Instant;

use pandora_model::FileDigest;
use pandora_scenario::{
    ImportError, MAX_BYTES, MAX_DIGESTS, MAX_EVENTS, MAX_GENERATORS, MAX_REGIONS, MAX_TEXT_CHARS,
    parse, read_file,
};
use serde_json::{Value, json};
use support::{
    FIRST_RUNTIME, TempDir, envelope, limits, mutated, registries, replaced, valid_scenario,
};

fn err(bytes: &[u8]) -> ImportError {
    parse(bytes, &registries(), &limits()).expect_err("un refus était attendu")
}

fn is_syntax_or_non_finite(e: &ImportError) -> bool {
    matches!(e, ImportError::Syntax(_) | ImportError::NonFinite(_))
}

fn padded(len: usize) -> Vec<u8> {
    let mut bytes = support::compact(&valid_scenario());
    assert!(bytes.len() <= len);
    bytes.resize(len, b' ');
    bytes
}

#[test]
fn max_bytes_is_accepted_and_one_more_is_refused() {
    let reg = registries();
    let lim = limits();
    let max = usize::try_from(MAX_BYTES).unwrap();
    assert!(parse(&padded(max), &reg, &lim).is_ok());
    assert_eq!(err(&padded(max + 1)), ImportError::TooLarge);

    let dir = TempDir::new("max-bytes");
    let (ok, one_more, big) = (
        dir.file("ok.json"),
        dir.file("plus-un.json"),
        dir.file("gros.json"),
    );
    std::fs::write(&ok, padded(max)).unwrap();
    std::fs::write(&one_more, padded(max + 1)).unwrap();
    std::fs::write(&big, vec![b' '; 6_000_000]).unwrap();
    assert!(read_file(&ok, &reg, &lim).is_ok());
    assert_eq!(
        read_file(&one_more, &reg, &lim).unwrap_err(),
        ImportError::TooLarge
    );
    assert_eq!(
        read_file(&big, &reg, &lim).unwrap_err(),
        ImportError::TooLarge
    );
    assert!(matches!(
        read_file(&dir.file("absent.json"), &reg, &lim).unwrap_err(),
        ImportError::Io(_)
    ));
}

#[test]
fn header_refusals() {
    let header =
        |format: &str, version: &str| format!(r#"{{"format":"{format}","version":{version}}}"#);
    assert_eq!(
        err(header("autre", "1").as_bytes()),
        ImportError::UnknownFormat
    );
    assert_eq!(
        err(header("pandora-scenario", "0").as_bytes()),
        ImportError::UnsupportedVersion(0)
    );
    assert_eq!(
        err(header("pandora-scenario", "2").as_bytes()),
        ImportError::UnsupportedVersion(2)
    );
    for bad in [
        r#"{"format":"pandora-scenario"}"#,
        r#"{"format":"pandora-scenario","version":"1"}"#,
        r#"{"format":"pandora-scenario","version":-1}"#,
        r#"{"version":1}"#,
        "",
        "   ",
        "[]",
        "42",
        r#""texte""#,
        "null",
        "{",
    ] {
        assert!(
            matches!(err(bad.as_bytes()), ImportError::Syntax(_)),
            "{bad:?}"
        );
    }
    // En-tête valide mais le reste est vide : refus typé, pas de panique.
    assert!(matches!(
        err(header("pandora-scenario", "1").as_bytes()),
        ImportError::Syntax(_)
    ));
    let mut trailing = support::compact(&valid_scenario());
    trailing.extend_from_slice(b" {}");
    assert!(matches!(err(&trailing), ImportError::Syntax(_)));
}

#[test]
fn unknown_fields_are_refused_at_every_level() {
    let paths: [&dyn Fn(&mut Value); 6] = [
        &|v| v["extra"] = json!(1),
        &|v| v["settings"]["extra"] = json!(1),
        &|v| v["view"]["extra"] = json!(1),
        &|v| v["view"]["camera"]["extra"] = json!(1),
        &|v| v["regions"][0]["extra"] = json!(1),
        &|v| v["events"][0]["extra"] = json!(1),
    ];
    for (i, mutate) in paths.iter().enumerate() {
        let e = err(&mutated(mutate));
        assert!(matches!(e, ImportError::Syntax(_)), "niveau {i} : {e:?}");
    }
    let duplicate = replaced(r#""paused":false"#, r#""paused":false,"paused":true"#);
    assert!(matches!(err(&duplicate), ImportError::Syntax(_)));
    let digest_extra = replaced(
        r#""path":"data/sources.json""#,
        r#""path":"data/sources.json","x":1"#,
    );
    assert!(matches!(err(&digest_extra), ImportError::Syntax(_)));

    // Limite connue et assumée (plan § 2.4) : dans une charge utile, la dernière clé en double l'emporte.
    let dup_payload = replaced(r#"{"objects":[1000]}"#, r#"{"objects":[1000],"x":1,"x":2}"#);
    let (s, _) = parse(&dup_payload, &registries(), &limits()).expect("accepté");
    assert_eq!(s.events[0].payload["x"], json!(2));
}

#[test]
fn non_finite_and_out_of_range_numbers_are_refused() {
    let fields = [
        r#""t0_tdb_s":0.0"#,
        r#""epoch_tdb_s":50.0"#,
        r#""warp_s_per_s":2.0"#,
        r#""offset_m":[1.0,2.0,3.0]"#,
    ];
    let replacement = |field: &str, token: &str| {
        let (key, _) = field.split_once(':').unwrap();
        if key == r#""offset_m""# {
            format!("{key}:[{token},2.0,3.0]")
        } else {
            format!("{key}:{token}")
        }
    };
    for field in fields {
        for token in ["NaN", "Infinity", "-Infinity", "1e400", "-1e400"] {
            let e = err(&replaced(field, &replacement(field, token)));
            assert!(is_syntax_or_non_finite(&e), "{field} <- {token} : {e:?}");
        }
    }
    let nonpositive = |w: f64| mutated(|v| v["settings"]["warp_s_per_s"] = json!(w));
    assert!(matches!(err(&nonpositive(0.0)), ImportError::Invalid(_)));
    assert!(matches!(err(&nonpositive(-1.0)), ImportError::Invalid(_)));
    let epoch = |t: f64| mutated(|v| v["events"][0]["epoch_tdb_s"] = json!(t));
    assert_eq!(err(&epoch(-1.0)), ImportError::EpochOutOfRange(-1.0));
    assert_eq!(err(&epoch(2.0e10)), ImportError::EpochOutOfRange(2.0e10));
    let t0 = mutated(|v| v["t0_tdb_s"] = json!(-2.0e10));
    assert_eq!(err(&t0), ImportError::EpochOutOfRange(-2.0e10));
    let before_t0 = mutated(|v| v["present_tdb_s"] = json!(-5.0));
    assert_eq!(err(&before_t0), ImportError::EpochOutOfRange(-5.0));
    let after_max = mutated(|v| v["present_tdb_s"] = json!(2.0e10));
    assert_eq!(err(&after_max), ImportError::EpochOutOfRange(2.0e10));
}

/// Comportement constaté de `serde_json` sur `1e400` (NON VÉRIFIÉ dans le plan) : refus `Syntax` (« number out of
/// range »), jamais une valeur infinie acceptée.
#[test]
fn serde_json_refuses_an_overflowing_exponent_as_syntax() {
    let e = err(&replaced(r#""t0_tdb_s":0.0"#, r#""t0_tdb_s":1e400"#));
    assert!(
        matches!(&e, ImportError::Syntax(m) if m.contains("number out of range")),
        "{e:?}"
    );
    let e = err(&replaced(r#""t0_tdb_s":0.0"#, r#""t0_tdb_s":-1e400"#));
    assert!(
        matches!(&e, ImportError::Syntax(m) if m.contains("number out of range")),
        "{e:?}"
    );
}

#[test]
fn identifiers_are_unique_and_above_the_runtime_floor() {
    let with = |events| {
        let mut s = valid_scenario();
        s.events = events;
        support::compact(&s)
    };
    let spawn = |id, seq, object| {
        envelope(
            id,
            seq,
            1.0,
            "spawn-dummy",
            1,
            json!({ "objects": [object] }),
        )
    };
    let dup_id = with(vec![spawn(1, 1, 1000), spawn(1, 2, 1001)]);
    assert!(matches!(err(&dup_id), ImportError::DuplicateId(_)));
    let dup_seq = with(vec![spawn(1, 5, 1000), spawn(2, 5, 1001)]);
    assert!(matches!(err(&dup_seq), ImportError::DuplicateId(_)));
    let dup_object = with(vec![spawn(1, 1, 1000), spawn(2, 2, 1000)]);
    assert!(matches!(err(&dup_object), ImportError::DuplicateId(_)));
    let low_object = with(vec![spawn(1, 1, FIRST_RUNTIME - 1)]);
    assert_eq!(
        err(&low_object),
        ImportError::IdCollision(FIRST_RUNTIME - 1)
    );
    let floor = with(vec![spawn(1, 1, FIRST_RUNTIME)]);
    assert!(parse(&floor, &registries(), &limits()).is_ok());
}

/// Borne (exclusive) des `EventId`, des `seq` et des `ObjectId` créés (M1 de la revue P8) : 2^62, loin sous la base des
/// `seq` de simulation (2^63) et de `u64::MAX`, pour que les compteurs du monde ne saturent jamais.
const IDENTIFIER_BOUND: u64 = pandora_scenario::MAX_USER_IDENTIFIER;

#[test]
fn the_identifier_bound_is_two_to_the_sixty_two() {
    assert_eq!(IDENTIFIER_BOUND, 1 << 62);
}

#[test]
fn extreme_identifiers_are_refused_and_values_just_below_the_bound_accepted() {
    let with = |events| {
        let mut s = valid_scenario();
        s.events = events;
        support::compact(&s)
    };
    let spawn = |id, seq, object| {
        envelope(
            id,
            seq,
            1.0,
            "spawn-dummy",
            1,
            json!({ "objects": [object] }),
        )
    };
    let below = IDENTIFIER_BOUND - 1;
    for (what, hostile) in [
        ("event-seq", spawn(1, 1 << 63, 1000)),
        ("event-seq", spawn(1, u64::MAX, 1000)),
        ("event-seq", spawn(1, IDENTIFIER_BOUND, 1000)),
        ("event-id", spawn(u64::MAX, 1, 1000)),
        ("event-id", spawn(IDENTIFIER_BOUND, 1, 1000)),
        ("object-id", spawn(1, 1, u64::MAX)),
        ("object-id", spawn(1, 1, IDENTIFIER_BOUND)),
    ] {
        let e = err(&with(vec![hostile.clone()]));
        assert!(
            matches!(&e, ImportError::LimitExceeded { what: w, .. } if *w == what),
            "{what} {hostile:?} : {e:?}"
        );
    }
    let accepted = with(vec![spawn(below, below, below)]);
    assert!(parse(&accepted, &registries(), &limits()).is_ok());
}

fn many_events(n: usize) -> Vec<pandora_events::EventEnvelope> {
    (0..n as u64)
        .map(|i| envelope(i, i, 1.0, "strict", 1, json!({})))
        .collect()
}

#[test]
fn size_limits_are_enforced() {
    let mut s = valid_scenario();
    s.events = many_events(MAX_EVENTS);
    assert!(parse(&support::compact(&s), &registries(), &limits()).is_ok());
    s.events = many_events(MAX_EVENTS + 1);
    assert_eq!(
        err(&support::compact(&s)),
        ImportError::LimitExceeded {
            what: "events",
            max: MAX_EVENTS
        }
    );

    let mut s = valid_scenario();
    s.data_digests = (0..=MAX_DIGESTS)
        .map(|i| FileDigest {
            path: format!("data/{i}"),
            sha256: [0; 32],
        })
        .collect();
    assert_eq!(
        err(&support::compact(&s)),
        ImportError::LimitExceeded {
            what: "data-digests",
            max: MAX_DIGESTS
        }
    );

    let mut s = valid_scenario();
    s.generators = (0..=MAX_GENERATORS).map(|i| (format!("g{i}"), 1)).collect();
    assert_eq!(
        err(&support::compact(&s)),
        ImportError::LimitExceeded {
            what: "generators",
            max: MAX_GENERATORS
        }
    );

    let mut s = valid_scenario();
    s.regions = (0..=MAX_REGIONS as u32).map(support::region).collect();
    assert_eq!(
        err(&support::compact(&s)),
        ImportError::LimitExceeded {
            what: "regions",
            max: MAX_REGIONS
        }
    );

    let mut s = valid_scenario();
    s.app_version = "é".repeat(MAX_TEXT_CHARS);
    assert!(parse(&support::compact(&s), &registries(), &limits()).is_ok());
    s.app_version = "é".repeat(MAX_TEXT_CHARS + 1);
    assert_eq!(
        err(&support::compact(&s)),
        ImportError::LimitExceeded {
            what: "text",
            max: MAX_TEXT_CHARS
        }
    );
    let mut s = valid_scenario();
    s.regions[0].name = "n".repeat(MAX_TEXT_CHARS + 1);
    assert!(matches!(
        err(&support::compact(&s)),
        ImportError::LimitExceeded { what: "text", .. }
    ));
    let mut s = valid_scenario();
    s.data_digests[0].path = "p".repeat(MAX_TEXT_CHARS + 1);
    assert!(matches!(
        err(&support::compact(&s)),
        ImportError::LimitExceeded { what: "text", .. }
    ));
}

fn nested(depth: usize) -> Value {
    (0..depth).fold(Value::Null, |inner, _| Value::Array(vec![inner]))
}

#[test]
fn nesting_is_bounded_by_the_json_recursion_limit() {
    let with_payload = |payload: Value| {
        let mut s = valid_scenario();
        s.events = vec![envelope(1, 1, 1.0, "strict", 1, payload)];
        // `serde_json::to_vec` n'a pas de limite de profondeur en écriture.
        serde_json::to_vec(&s).unwrap()
    };
    assert!(parse(&with_payload(nested(100)), &registries(), &limits()).is_ok());
    let e = err(&with_payload(nested(129)));
    assert!(
        matches!(&e, ImportError::Syntax(m) if m.contains("recursion limit")),
        "{e:?}"
    );
}

fn timed(bytes: &[u8]) -> (Result<(), ImportError>, f64) {
    let start = Instant::now();
    let result = parse(bytes, &registries(), &limits()).map(|_| ());
    (result, start.elapsed().as_secs_f64())
}

/// Entrées hostiles de la taille maximale : chacune rend en moins d'une seconde (profil `test`). Un nombre décimal
/// de 5 Mo de chiffres reste un nombre valide (arrondi à l'`f64` le plus proche) : il est accepté, vite.
#[test]
fn pathological_inputs_return_quickly() {
    let max = usize::try_from(MAX_BYTES).unwrap();
    let base = support::compact_text(&valid_scenario());
    let slot = r#""t0_tdb_s":0.0"#;
    let overhead = base.len() - slot.len() + r#""t0_tdb_s":"#.len();
    let digits = max - overhead;
    let integer = base.replacen(slot, &format!(r#""t0_tdb_s":{}"#, "1".repeat(digits)), 1);
    let decimal = base.replacen(
        slot,
        &format!(r#""t0_tdb_s":0.{}"#, "1".repeat(digits - 2)),
        1,
    );
    let payload_slot = r#""new":1.5"#;
    let payload_overhead = base.len() - payload_slot.len() + r#""new":1."#.len();
    let in_payload = base.replacen(
        payload_slot,
        &format!(r#""new":1.{}"#, "7".repeat(max - payload_overhead)),
        1,
    );
    let long_text = base.replacen("0.0.0-test", &"a".repeat(4_900_000), 1);
    let brackets = "[".repeat(200_000);
    let header_then_brackets =
        format!(r#"{{"format":"pandora-scenario","version":1,"x":{brackets}"#);
    for case in [&integer, &decimal, &in_payload] {
        assert_eq!(case.len(), max);
    }
    // (nom, octets, refus attendu)
    let cases = [
        ("entier de 5 Mo", integer.into_bytes(), true),
        ("décimal de 5 Mo", decimal.into_bytes(), false),
        (
            "décimal de 5 Mo dans une charge",
            in_payload.into_bytes(),
            false,
        ),
        ("chaîne de 4,9 Mo", long_text.into_bytes(), true),
        ("200 000 crochets", brackets.into_bytes(), true),
        (
            "en-tête puis crochets",
            header_then_brackets.into_bytes(),
            true,
        ),
    ];
    for (name, bytes, refused) in cases {
        let (result, seconds) = timed(&bytes);
        eprintln!("{name} : {result:?} en {seconds:.3} s");
        assert_eq!(result.is_err(), refused, "{name}");
        assert!(seconds < 1.0, "{name} : {seconds:.3} s");
    }
}

#[test]
fn view_and_regions_are_checked() {
    let quaternion = |q: [f64; 4]| mutated(|v| v["view"]["orientation_xyzw"] = json!(q));
    assert!(matches!(
        err(&quaternion([0.0, 0.0, 0.0, 1.01])),
        ImportError::Invalid(_)
    ));
    assert!(matches!(
        err(&quaternion([0.0; 4])),
        ImportError::Invalid(_)
    ));
    assert!(
        parse(
            &quaternion([0.0, 0.0, 0.0, 1.000_000_5]),
            &registries(),
            &limits()
        )
        .is_ok()
    );
    assert!(parse(&quaternion([0.5, 0.5, 0.5, 0.5]), &registries(), &limits()).is_ok());

    for ids in [[1, 1], [2, 1]] {
        let mut s = valid_scenario();
        s.regions = ids.into_iter().map(support::region).collect();
        assert!(
            matches!(err(&support::compact(&s)), ImportError::Invalid(_)),
            "{ids:?}"
        );
    }
    let mut s = valid_scenario();
    s.regions = [1, 2, 9].into_iter().map(support::region).collect();
    assert!(parse(&support::compact(&s), &registries(), &limits()).is_ok());

    let nan_offset = replaced(r#""offset_m":[0.0,0.0,0.0]"#, r#""offset_m":[NaN,0.0,0.0]"#);
    assert!(is_syntax_or_non_finite(&err(&nan_offset)));
    let nan_camera = replaced(r#""offset_m":[1.0,2.0,3.0]"#, r#""offset_m":[1.0,NaN,3.0]"#);
    assert!(is_syntax_or_non_finite(&err(&nan_camera)));
}
