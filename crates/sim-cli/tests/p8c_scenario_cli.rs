//! P8c, sortie de CLI : `pandora-sim scenario export / run / check` (EF-31 en ligne de commande, plan-p8.md § P8c).
//!
//! | Test | Critère |
//! |---|---|
//! | `export_then_run_gives_the_events_hash` | c1 : démo, échantillon, 0,1 an : `events` contre `scenario export` puis `scenario run` (1 et 3 fils) : même `state_hash`, mêmes compteurs |
//! | `check_reports_keys` | c2 : fichier valide (code 0) ; 5 000 001 octets (code 1, `scenario-too-large`) ; version 2 (code 1, `scenario-unsupported-version`) |
//! | `export_is_reproducible` | c3 : deux exports `--neutral-build` : mêmes octets, `"build_id": ""` |
//! | `export_with_present_days_*` | `--present-days` avance la date présentée ; sans `--neutral-build`, `build_id` = commit |
//! | `bad_*` | arguments ou fichier refusés : code 2 (clap) ou 1, message en clair sur stderr, aucun fichier écrit |
//!
//! Non-régression de `events` : `p6f_events_cli.rs` (c4).

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn demo_script() -> PathBuf {
    repo().join("crates/world/tests/fixtures/demo-meteor-moon.json")
}

/// Fichier temporaire propre au processus et au test ; retiré à la destruction.
struct Temp(PathBuf);

impl Temp {
    fn new(name: &str) -> Self {
        Self(std::env::temp_dir().join(format!("pandora-p8c-{}-{name}", std::process::id())))
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn sim() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pandora-sim"))
}

fn run_ok(mut c: Command) -> Output {
    let out = c.output().expect("lancement de pandora-sim");
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    out
}

fn events(script: &Path, years: f64) -> Value {
    let mut c = sim();
    c.arg("events")
        .arg("--data")
        .arg(repo())
        .arg("--script")
        .arg(script)
        .args(["--years", &years.to_string()])
        .args(["--threads", "2", "--testmasses", "sample"]);
    serde_json::from_slice(&run_ok(c).stdout).expect("JSON")
}

fn export_cmd(script: &Path, out: &Path, extra: &[&str]) -> Command {
    let mut c = sim();
    c.args(["scenario", "export", "--data"])
        .arg(repo())
        .arg("--script")
        .arg(script)
        .args(["--testmasses", "sample", "--threads", "2"])
        .arg("--out")
        .arg(out)
        .args(extra);
    c
}

fn scenario_run(file: &Path, years: f64, threads: usize) -> Value {
    let mut c = sim();
    c.args(["scenario", "run", "--data"])
        .arg(repo())
        .arg("--file")
        .arg(file)
        .args(["--years", &years.to_string()])
        .args(["--threads", &threads.to_string()]);
    serde_json::from_slice(&run_ok(c).stdout).expect("JSON")
}

fn check(file: &Path) -> (Option<i32>, Value, String) {
    let out = sim()
        .args(["scenario", "check", "--file"])
        .arg(file)
        .output()
        .expect("lancement de pandora-sim");
    let doc = serde_json::from_slice(&out.stdout).unwrap_or(Value::Null);
    (
        out.status.code(),
        doc,
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn export_then_run_gives_the_events_hash() {
    let reference = events(&demo_script(), 0.1);
    let file = Temp::new("c1.pandora.json");
    run_ok(export_cmd(&demo_script(), &file.0, &[]));
    for threads in [1, 3] {
        let replay = scenario_run(&file.0, 0.1, threads);
        assert_eq!(replay["schema"], "pandora-events/1");
        assert_eq!(
            replay["state_hash"], reference["state_hash"],
            "{threads} fils"
        );
        assert_eq!(replay["t_end_tdb_s"], reference["t_end_tdb_s"]);
        assert_eq!(replay["counters"], reference["counters"], "{threads} fils");
        assert_eq!(replay["counters"]["impacts"], 1);
        assert_eq!(replay["warnings"], serde_json::json!([]));
    }
    println!("c1 hachage {}", reference["state_hash"]);
}

#[test]
fn check_reports_keys() {
    let file = Temp::new("c2.pandora.json");
    run_ok(export_cmd(&demo_script(), &file.0, &["--neutral-build"]));
    let (code, doc, stderr) = check(&file.0);
    assert_eq!(code, Some(0), "{stderr}");
    assert_eq!(doc["ok"], true);
    assert_eq!(doc["warnings"], serde_json::json!([]));

    let big = Temp::new("c2-big.pandora.json");
    std::fs::write(&big.0, vec![b' '; 5_000_001]).unwrap();
    let (code, doc, _) = check(&big.0);
    assert_eq!(code, Some(1));
    assert_eq!(doc["ok"], false);
    assert_eq!(doc["key"], "scenario-too-large");

    let v3 = Temp::new("c2-v3.pandora.json");
    std::fs::write(&v3.0, r#"{"format":"pandora-scenario","version":3}"#).unwrap();
    let (code, doc, _) = check(&v3.0);
    assert_eq!(code, Some(1));
    assert_eq!(doc["key"], "scenario-unsupported-version");
    assert_eq!(doc["args"]["version"], "3");

    // Lot 1g : la version 1 est celle d'E1.1, refusée comme antérieure aux lunes.
    let v1 = Temp::new("c2-v1.pandora.json");
    std::fs::write(&v1.0, r#"{"format":"pandora-scenario","version":1}"#).unwrap();
    let (code, doc, _) = check(&v1.0);
    assert_eq!(code, Some(1));
    assert_eq!(doc["key"], "scenario-pre-moons");
    assert_eq!(doc["args"]["version"], "1");
}

#[test]
fn export_is_reproducible() {
    let (a, b) = (Temp::new("c3a.pandora.json"), Temp::new("c3b.pandora.json"));
    run_ok(export_cmd(&demo_script(), &a.0, &["--neutral-build"]));
    run_ok(export_cmd(&demo_script(), &b.0, &["--neutral-build"]));
    let (bytes_a, bytes_b) = (std::fs::read(&a.0).unwrap(), std::fs::read(&b.0).unwrap());
    assert_eq!(bytes_a, bytes_b, "deux exports : mêmes octets");
    let doc: Value = serde_json::from_slice(&bytes_a).unwrap();
    assert_eq!(doc["build_id"], "");
    assert_eq!(doc["present_tdb_s"], doc["t0_tdb_s"]);
    assert_eq!(doc["test_mass_set"], "sample");
    let user = doc["events"].as_array().unwrap();
    assert!(!user.is_empty());
    assert!(user.iter().all(|e| e["origin"] == "User"));
}

#[test]
fn export_with_present_days_advances_the_present() {
    let file = Temp::new("p.pandora.json");
    run_ok(export_cmd(
        &demo_script(),
        &file.0,
        &["--present-days", "12.5"],
    ));
    let doc: Value = serde_json::from_slice(&std::fs::read(&file.0).unwrap()).unwrap();
    let delta = doc["present_tdb_s"].as_f64().unwrap() - doc["t0_tdb_s"].as_f64().unwrap();
    assert_eq!(delta, 12.5 * 86_400.0);
    assert_ne!(doc["build_id"], "", "sans --neutral-build : le commit");
}

#[test]
fn bad_arguments_are_refused_before_any_work() {
    let out = Temp::new("bad.pandora.json");
    for extra in [["--present-days", "-1"], ["--present-days", "nan"]] {
        let result = export_cmd(&demo_script(), &out.0, &extra).output().unwrap();
        assert_eq!(result.status.code(), Some(2), "{extra:?}");
    }
    let too_far = export_cmd(&demo_script(), &out.0, &["--present-days", "1e12"])
        .output()
        .unwrap();
    assert_eq!(too_far.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&too_far.stderr).contains("erreur"));
    let threads = export_cmd(&demo_script(), &out.0, &["--threads", "257"])
        .output()
        .unwrap();
    assert_eq!(threads.status.code(), Some(2));
    assert!(!out.0.exists(), "aucun fichier écrit");
}

#[test]
fn bad_run_inputs_exit_one_with_a_clear_message() {
    let missing = Temp::new("absent.pandora.json");
    let result = sim()
        .args(["scenario", "run", "--file"])
        .arg(&missing.0)
        .args(["--years", "0.1"])
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&result.stderr).contains("scenario-io"));

    let years = sim()
        .args(["scenario", "run", "--file"])
        .arg(&missing.0)
        .args(["--years", "0"])
        .output()
        .unwrap();
    assert_eq!(years.status.code(), Some(2));
}

/// ADR-0033 § 2 : un événement en 2100 (date présentée en 2026) est exporté puis relu ; les bornes de lecture de la CLI
/// vont jusqu'à `SIM_MAX_TDB_S`, pas jusqu'à la dernière date de départ.
#[test]
fn a_scenario_with_an_event_after_2076_is_exported_and_read() {
    let script = Temp::new("e22-script.json");
    std::fs::write(
        &script.0,
        r#"[{ "offset_days": 27028, "kind": "modify-body", "payload": { "object": 4,
            "properties": [{ "key": "mass", "value_si": 7.0e22, "unit": "Kg" }] } }]"#,
    )
    .expect("script");
    let file = Temp::new("e22.pandora.json");
    run_ok(export_cmd(&script.0, &file.0, &[]));
    let (code, _, stderr) = check(&file.0);
    assert_eq!(code, Some(0), "{stderr}");
}
