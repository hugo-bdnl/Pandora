//! Corpus : scénario valide et cas de refus d'ADR-0014, construits en code (aucun fichier de 5 Mo dans git).

use std::sync::OnceLock;

use pandora_coords::UniversePos;
use pandora_coords::glam::DVec3;
use pandora_data::FIRST_RUNTIME_OBJECT_ID;
use pandora_model::{Fidelity, FileDigest, ObjectId, Region, RegionId, Selection};
use pandora_scenario::{
    CURRENT_VERSION, FORMAT_ID, MAX_BYTES, MAX_USER_IDENTIFIER, Scenario, Settings,
    TestMassSetName, ViewState,
};
use pandora_world::time::{RANGE_MAX_TDB_S, RANGE_MIN_TDB_S};
use serde_json::{Value, json};

use super::ctx::{BUILD, DUMMY_KIND, T0_S};
use crate::p8b_common;

// ------------------------------------------------------------------------------------------------ Corpus

fn region(id: u32) -> Region {
    Region {
        id: RegionId(id),
        name: format!("region-{id}"),
        origin: UniversePos {
            cell: [0, 0, 0],
            offset_m: DVec3::ZERO,
        },
        fidelity: Fidelity::NBody,
        primary: Some(ObjectId(0)),
    }
}

fn spawn_payload(object: u64) -> Value {
    json!({ "object": object, "kind": "meteor", "name": "m", "region": 0, "mass_kg": 1.0e7, "radius_m": 10.0,
        "trajectory": { "frame": "barycentric",
            "state": { "position_m": [1.5e11, 0.0, 0.0], "velocity_m_per_s": [0.0, 3.0e4, 0.0] } } })
}

fn event(id: u64, kind: &str, payload: Value) -> Value {
    json!({ "id": id, "seq": id, "epoch_tdb_s": T0_S + 10.0 * id as f64, "kind": kind, "schema_version": 1,
        "origin": "User", "payload": payload })
}

/// Un événement de chaque type d'utilisateur (`spawn-body`, `modify-body`, `remove-body`, `set-fidelity`).
fn valid_events() -> Vec<Value> {
    let first = FIRST_RUNTIME_OBJECT_ID;
    vec![
        event(1, "spawn-body", spawn_payload(first)),
        event(
            2,
            "modify-body",
            json!({ "object": 4, "properties":
            [{ "key": "mass", "value_si": 1.0e22, "unit": "Kg" }] }),
        ),
        event(3, "remove-body", json!({ "object": first })),
        event(
            4,
            "set-fidelity",
            json!({ "region": 0, "level": "Analytic" }),
        ),
    ]
}

fn valid_scenario() -> Scenario {
    Scenario {
        format: FORMAT_ID.into(),
        version: CURRENT_VERSION,
        app_version: "0.0.0-fuzz".into(),
        build_id: BUILD.into(),
        t0_tdb_s: T0_S,
        present_tdb_s: T0_S + 100.0,
        data_digests: vec![FileDigest {
            path: "data/sources.json".into(),
            sha256: std::array::from_fn(|i| (i * 7 + 1) as u8),
        }],
        test_mass_set: Some(TestMassSetName::Sample),
        universe_seed: 0,
        generators: vec![(
            pandora_procgen::GENERATOR_ID.into(),
            pandora_procgen::GENERATOR_VERSION,
        )],
        settings: Settings {
            solar_1pn: true,
            warp_s_per_s: 2.0,
            paused: false,
        },
        regions: vec![region(0)],
        events: Vec::new(),
        view: Some(ViewState {
            target: Some(Selection::Object(ObjectId(3))),
            camera: UniversePos {
                cell: [1, -2, 3],
                offset_m: DVec3::new(1.0, 2.0, 3.0),
            },
            orientation_xyzw: [0.0, 0.0, 0.0, 1.0],
        }),
    }
}

/// Le scénario valide en `Value`, avec les événements de [`valid_events`].
fn base() -> Value {
    let mut v = serde_json::to_value(valid_scenario()).expect("valeur");
    v["events"] = Value::Array(valid_events());
    v
}

fn bytes(v: &Value) -> Vec<u8> {
    serde_json::to_vec(v).expect("octets")
}

fn edited(f: impl FnOnce(&mut Value)) -> Vec<u8> {
    let mut v = base();
    f(&mut v);
    bytes(&v)
}

fn with_text(from: &str, to: &str) -> Vec<u8> {
    let text = String::from_utf8(bytes(&base())).expect("utf-8");
    assert!(text.contains(from), "`{from}` absent");
    text.replacen(from, to, 1).into_bytes()
}

pub struct Case {
    pub name: &'static str,
    pub input: Vec<u8>,
    /// `ok` ou clé i18n de l'erreur attendue.
    pub expect: &'static str,
}

fn case(name: &'static str, expect: &'static str, input: Vec<u8>) -> Case {
    Case {
        name,
        input,
        expect,
    }
}

pub fn nested_arrays(depth: usize) -> Value {
    (0..depth).fold(Value::Null, |inner, _| Value::Array(vec![inner]))
}

fn many_events(n: u64) -> Vec<u8> {
    edited(|v| {
        let level = json!({ "region": 0, "level": "Frozen" });
        v["events"] = Value::Array(
            (1..=n)
                .map(|i| event(i, "set-fidelity", level.clone()))
                .collect(),
        );
    })
}

fn padded_to(len: u64) -> Vec<u8> {
    let mut b = bytes(&base());
    b.resize(len as usize, b' ');
    b
}

/// Les cas d'ADR-0014 et du plan § 2.5 : entrées valides et refus, avec la clé attendue.
pub fn corpus() -> Vec<Case> {
    let mut c = vec![case("valid", "ok", bytes(&base()))];
    c.extend(valid_cases());
    c.extend(real_cases());
    c.extend(header_cases());
    c.extend(unknown_key_cases());
    c.extend(number_and_limit_cases());
    c.extend(event_cases());
    c.extend(size_cases());
    c
}

/// Export réel (`World::to_scenario`) d'un monde échantillon portant la démo, mis en cache (la construction du monde
/// coûte une dérivation de masses-tests).
fn real_export() -> &'static [u8] {
    static EXPORT: OnceLock<Vec<u8>> = OnceLock::new();
    EXPORT.get_or_init(|| {
        let env = p8b_common::Env::load();
        let mut world = env.world(1);
        p8b_common::submit_all_at_t0(
            &mut world,
            &p8b_common::load_script(&p8b_common::demo_path()),
        );
        let mut meta = p8b_common::meta(p8b_common::t0());
        meta.build_id = BUILD.into();
        pandora_scenario::to_bytes(&world.to_scenario(&meta).expect("export réel")).expect("octets")
    })
}

/// Fichier de démo versionné (plan § 2.5 : « export valide d'un monde échantillon, démo »).
fn demo_file() -> Vec<u8> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../data/scenarios/demo-meteor-moon.pandora.json");
    std::fs::read(&path).unwrap_or_else(|e| panic!("démo {} : {e}", path.display()))
}

/// Le fichier de démo livré est encore celui d'E1.1 (version 1) : lot 3f à venir (régénération avec le jeu E1.2). Tant que c'est
/// le cas, il est refusé comme antérieur aux lunes ; régénéré, il redevient un cas valide, sans autre changement.
pub fn demo_is_pre_moons() -> bool {
    let doc: serde_json::Value = serde_json::from_slice(&demo_file()).expect("démo en JSON");
    doc["version"] == json!(pandora_scenario::format::E11_VERSION)
}

fn real_cases() -> Vec<Case> {
    let demo_key = if demo_is_pre_moons() {
        "scenario-pre-moons"
    } else {
        "ok"
    };
    vec![
        case("real-export-sample", "ok", real_export().to_vec()),
        case("real-demo-file", demo_key, demo_file()),
    ]
}

fn valid_cases() -> Vec<Case> {
    vec![
        case("valid-no-events", "ok", edited(|v| v["events"] = json!([]))),
        case(
            "valid-pretty",
            "ok",
            serde_json::to_vec_pretty(&base()).expect("octets"),
        ),
        case("valid-ten-thousand-events", "ok", many_events(10_000)),
        case(
            "valid-other-build",
            "ok",
            edited(|v| v["build_id"] = json!("autre")),
        ),
        case(
            "valid-generator-version",
            "ok",
            edited(|v| {
                v["generators"] = json!([[pandora_procgen::GENERATOR_ID, 99]]);
            }),
        ),
        case(
            // Accepté avant la revue P8 (M1) : un `EventId` de `u64::MAX` fait saturer les compteurs du monde.
            "id-u64-max-refused",
            "scenario-limit-exceeded",
            edited(|v| {
                v["events"][3]["id"] = json!(u64::MAX);
            }),
        ),
        case("valid-max-bytes", "ok", padded_to(MAX_BYTES)),
    ]
}

fn header_cases() -> Vec<Case> {
    vec![
        case("empty", "scenario-syntax", Vec::new()),
        case("not-utf8", "scenario-syntax", vec![0xFF, 0xFE, 0x00, 0x80]),
        case(
            "truncated",
            "scenario-syntax",
            bytes(&base())[..200].to_vec(),
        ),
        case(
            "wrong-format",
            "scenario-unknown-format",
            edited(|v| v["format"] = json!("autre")),
        ),
        case(
            "version-0",
            "scenario-unsupported-version",
            edited(|v| v["version"] = json!(0)),
        ),
        case(
            "version-1-pre-moons",
            "scenario-pre-moons",
            edited(|v| v["version"] = json!(1)),
        ),
        case(
            "version-3",
            "scenario-unsupported-version",
            edited(|v| v["version"] = json!(3)),
        ),
        case(
            "version-u32-max",
            "scenario-unsupported-version",
            edited(|v| v["version"] = json!(u32::MAX)),
        ),
        case(
            "version-negative",
            "scenario-syntax",
            edited(|v| v["version"] = json!(-1)),
        ),
        case(
            "header-then-garbage",
            "scenario-syntax",
            br#"{"format":"pandora-scenario","version":2,"events":"x"}"#.to_vec(),
        ),
        case(
            "max-bytes-plus-one",
            "scenario-too-large",
            padded_to(MAX_BYTES + 1),
        ),
        case(
            "nesting-129",
            "scenario-syntax",
            edited(|v| v["events"][0]["payload"] = nested_arrays(129)),
        ),
        case(
            "nesting-127-in-payload",
            "scenario-event-invalid",
            edited(|v| v["events"][0]["payload"] = nested_arrays(100)),
        ),
    ]
}

fn unknown_key_cases() -> Vec<Case> {
    let add = |path: &'static str| {
        edited(|v| {
            v.pointer_mut(path)
                .expect("chemin")
                .as_object_mut()
                .expect("objet")
                .insert("zz".into(), json!(1));
        })
    };
    vec![
        case("unknown-key-top", "scenario-syntax", add("")),
        case("unknown-key-settings", "scenario-syntax", add("/settings")),
        case("unknown-key-view", "scenario-syntax", add("/view")),
        case("unknown-key-camera", "scenario-syntax", add("/view/camera")),
        case("unknown-key-region", "scenario-syntax", add("/regions/0")),
        case(
            "unknown-key-region-origin",
            "scenario-syntax",
            add("/regions/0/origin"),
        ),
        case("unknown-key-envelope", "scenario-syntax", add("/events/0")),
        case(
            "unknown-key-payload",
            "scenario-event-invalid",
            add("/events/0/payload"),
        ),
        case(
            "bad-digest-hex",
            "scenario-syntax",
            with_text("0108", "zz08"),
        ),
    ]
}

fn number_and_limit_cases() -> Vec<Case> {
    let long = |n: usize| "a".repeat(n);
    vec![
        case(
            "nan-token",
            "scenario-syntax",
            with_text("\"warp_s_per_s\":2.0", "\"warp_s_per_s\":NaN"),
        ),
        case(
            "infinity-token",
            "scenario-syntax",
            with_text("\"warp_s_per_s\":2.0", "\"warp_s_per_s\":Infinity"),
        ),
        case(
            "overflow-1e400",
            "scenario-syntax",
            with_text("\"warp_s_per_s\":2.0", "\"warp_s_per_s\":1e400"),
        ),
        case(
            "warp-zero",
            "scenario-invalid",
            edited(|v| v["settings"]["warp_s_per_s"] = json!(0.0)),
        ),
        case(
            "warp-negative",
            "scenario-invalid",
            edited(|v| v["settings"]["warp_s_per_s"] = json!(-2.0)),
        ),
        case(
            "quaternion-norm",
            "scenario-invalid",
            edited(|v| v["view"]["orientation_xyzw"] = json!([0, 0, 0, 2])),
        ),
        case(
            "regions-not-increasing",
            "scenario-invalid",
            edited(|v| {
                v["regions"] = json!([
                    serde_json::to_value(region(1)).expect("v"),
                    serde_json::to_value(region(1)).expect("v")
                ]);
            }),
        ),
        case(
            "t0-before-range",
            "scenario-epoch-out-of-range",
            edited(|v| v["t0_tdb_s"] = json!(RANGE_MIN_TDB_S - 1.0)),
        ),
        case(
            "t0-after-range",
            "scenario-epoch-out-of-range",
            edited(|v| {
                v["t0_tdb_s"] = json!(RANGE_MAX_TDB_S + 1.0);
                v["present_tdb_s"] = json!(RANGE_MAX_TDB_S + 2.0);
            }),
        ),
        case(
            "present-before-t0",
            "scenario-epoch-out-of-range",
            edited(|v| v["present_tdb_s"] = json!(T0_S - 1.0)),
        ),
        case(
            "epoch-before-t0",
            "scenario-epoch-out-of-range",
            edited(|v| v["events"][0]["epoch_tdb_s"] = json!(T0_S - 1.0)),
        ),
        case(
            "epoch-after-range",
            "scenario-epoch-out-of-range",
            edited(|v| v["events"][0]["epoch_tdb_s"] = json!(RANGE_MAX_TDB_S + 1.0)),
        ),
        case(
            "events-10001",
            "scenario-limit-exceeded",
            many_events(10_001),
        ),
        case(
            "digests-65",
            "scenario-limit-exceeded",
            edited(|v| {
                let d = v["data_digests"][0].clone();
                v["data_digests"] = Value::Array(vec![d; 65]);
            }),
        ),
        case(
            "generators-65",
            "scenario-limit-exceeded",
            edited(|v| {
                v["generators"] = Value::Array(vec![json!(["g", 1]); 65]);
            }),
        ),
        case(
            "regions-65",
            "scenario-limit-exceeded",
            edited(|v| {
                v["regions"] = Value::Array(
                    (0..65)
                        .map(|i| serde_json::to_value(region(i)).expect("v"))
                        .collect(),
                );
            }),
        ),
        case(
            "text-257-chars",
            "scenario-limit-exceeded",
            edited(|v| v["app_version"] = json!(long(257))),
        ),
        case(
            "unknown-generator",
            "scenario-unknown-generator",
            edited(|v| v["generators"] = json!([["inconnu", 1]])),
        ),
    ]
}

fn event_cases() -> Vec<Case> {
    let first = FIRST_RUNTIME_OBJECT_ID;
    let dummy = |objects: Value| {
        edited(|v| v["events"][0] = event(1, DUMMY_KIND, json!({ "objects": objects })))
    };
    vec![
        case(
            "dummy-object-below-runtime",
            "scenario-id-collision",
            dummy(json!([first - 1])),
        ),
        case(
            "dummy-object-twice",
            "scenario-duplicate-id",
            dummy(json!([first, first])),
        ),
        case("dummy-objects-ok", "ok", dummy(json!([first, first + 1]))),
        case(
            "event-id-duplicate",
            "scenario-duplicate-id",
            edited(|v| v["events"][1]["id"] = json!(1)),
        ),
        case(
            "event-seq-duplicate",
            "scenario-duplicate-id",
            edited(|v| v["events"][1]["seq"] = json!(1)),
        ),
        // M1 de la revue P8 : identifiants au-delà de 2^62 refusés, juste en dessous acceptés.
        case(
            "event-seq-simulation-band",
            "scenario-limit-exceeded",
            edited(|v| v["events"][0]["seq"] = json!(1_u64 << 63)),
        ),
        case(
            "event-id-max",
            "scenario-limit-exceeded",
            edited(|v| v["events"][0]["id"] = json!(u64::MAX)),
        ),
        case(
            "object-id-max",
            "scenario-limit-exceeded",
            dummy(json!([u64::MAX])),
        ),
        case(
            "object-id-at-bound",
            "scenario-limit-exceeded",
            dummy(json!([MAX_USER_IDENTIFIER])),
        ),
        case(
            "identifiers-just-below-bound",
            "ok",
            edited(|v| {
                v["events"][0]["id"] = json!(MAX_USER_IDENTIFIER - 1);
                v["events"][0]["seq"] = json!(MAX_USER_IDENTIFIER - 1);
                v["events"][0]["payload"]["object"] = json!(MAX_USER_IDENTIFIER - 1);
            }),
        ),
        case(
            "object-id-duplicate",
            "scenario-duplicate-id",
            edited(|v| {
                v["events"][1] = event(2, "spawn-body", spawn_payload(first));
            }),
        ),
        case(
            "object-id-below-runtime",
            "scenario-event-invalid",
            edited(|v| {
                v["events"][0]["payload"]["object"] = json!(FIRST_RUNTIME_OBJECT_ID - 1);
            }),
        ),
        case(
            "origin-simulation",
            "scenario-simulation-event",
            edited(|v| v["events"][0]["origin"] = json!("Simulation")),
        ),
        case(
            "kind-unknown",
            "scenario-event-invalid",
            edited(|v| v["events"][0]["kind"] = json!("inconnu")),
        ),
        case(
            "kind-impact-simulation",
            "scenario-simulation-event",
            edited(|v| {
                v["events"][0] = event(1, "impact", json!({ "target": 4, "projectile": first }));
                v["events"][0]["origin"] = json!("Simulation");
            }),
        ),
        case(
            "schema-future",
            "scenario-event-invalid",
            edited(|v| v["events"][0]["schema_version"] = json!(9)),
        ),
        case(
            "modify-empty",
            "scenario-event-invalid",
            edited(|v| v["events"][1]["payload"] = json!({ "object": 4 })),
        ),
        case(
            "modify-mass-negative",
            "scenario-event-invalid",
            edited(|v| {
                v["events"][1]["payload"]["properties"][0]["value_si"] = json!(-1.0);
            }),
        ),
        case(
            "spawn-mass-huge",
            "scenario-event-invalid",
            edited(|v| {
                v["events"][0]["payload"]["mass_kg"] = json!(1.0e308);
            }),
        ),
        case(
            "payload-not-object",
            "scenario-event-invalid",
            edited(|v| v["events"][3]["payload"] = json!([0, "Analytic"])),
        ),
        case(
            "payload-null",
            "scenario-event-invalid",
            edited(|v| v["events"][2]["payload"] = Value::Null),
        ),
    ]
}

fn size_cases() -> Vec<Case> {
    let digits = |n: usize| {
        let text = String::from_utf8(bytes(&base())).expect("utf-8");
        text.replacen(
            "\"universe_seed\":0",
            &format!("\"universe_seed\":1{}", "0".repeat(n)),
            1,
        )
        .into_bytes()
    };
    vec![
        case(
            "number-4999000-digits",
            "scenario-syntax",
            digits(4_998_000),
        ),
        case(
            "string-4900000-chars",
            "scenario-limit-exceeded",
            edited(|v| {
                v["build_id"] = json!("b".repeat(4_900_000));
            }),
        ),
        case(
            "unicode-text-over-limit",
            "scenario-limit-exceeded",
            edited(|v| {
                v["app_version"] = json!("\u{1F680}".repeat(257));
            }),
        ),
    ]
}
