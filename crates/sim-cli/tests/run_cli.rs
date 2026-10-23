//! Tests du binaire `pandora-sim run`, `bench` et `hash` : de bout en bout contre la référence TS (hachages D7 et
//! nombre de pas), CA-15 / CA-23 côté CLI, et codes de sortie (spec 002 § 4.2 : arguments invalides = 2, erreur
//! d'exécution = 1). Les fixtures sont celles de `crates/sim/tests/fixtures/` (octets du prototype).

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;

fn fixture(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../sim/tests/fixtures")
        .join(rel)
}

fn scratch_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("pandora-run-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("répertoire temporaire");
    dir
}

fn cli(subcommand: &str, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_pandora-sim"))
        .arg(subcommand)
        .args(args)
        .output()
        .expect("lancement de pandora-sim")
}

fn run(args: &[&str]) -> Output {
    cli("run", args)
}

fn run_json(extra: &[&str], out: &Path) -> Value {
    let scene = fixture("scenes/r1-massive.json");
    let mut args = vec!["--scene", scene.to_str().expect("utf-8")];
    args.extend_from_slice(extra);
    args.extend(["--out", out.to_str().expect("utf-8")]);
    let result = run(&args);
    assert_eq!(
        result.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    serde_json::from_str(&std::fs::read_to_string(out).expect("lecture")).expect("JSON")
}

#[test]
fn r1_100y_output_reproduces_the_ts_reference_hashes_and_step_counts() {
    let dir = scratch_dir("ref");
    let out = run_json(
        &["--years", "100", "--sample-years", "1"],
        &dir.join("r1.json"),
    );
    let reference: Value = serde_json::from_str(
        &std::fs::read_to_string(fixture("reference-ts/r1-100y.json")).expect("référence"),
    )
    .expect("JSON");
    assert_eq!(out["schema"], "pandora-state/1");
    assert_eq!(out["variant"], "rs");
    assert_eq!(
        (
            out["pn"].as_str(),
            out["kernel"].as_str(),
            out["threads"].as_u64()
        ),
        (Some("on"), Some("pairwise"), Some(1))
    );
    assert_eq!(out["scene"], reference["scene"]);
    assert_eq!(out["eps"], reference["eps"]);
    let (mine, theirs) = (
        out["samples"].as_array().expect("samples"),
        reference["samples"].as_array().expect("samples"),
    );
    assert_eq!(mine.len(), 101);
    for (k, (a, b)) in mine.iter().zip(theirs).enumerate() {
        assert_eq!(a["tTdbS"].as_f64(), b["tTdbS"].as_f64(), "instant {k}");
        assert_eq!(a["stepsSoFar"], b["stepsSoFar"], "pas cumulés {k}");
        assert_eq!(a["stateSha256"], b["stateSha256"], "hachage D7 {k}");
    }
    assert_eq!(
        out["final"]["stateSha256"],
        reference["final"]["stateSha256"]
    );
    assert_eq!(out["stepCount"], reference["stepCount"]);
    let ratio = out["meanIterations"].as_f64().expect("it")
        / reference["meanIterations"].as_f64().expect("it");
    println!(
        "CLI run r1 100 ans : {} pas (TS {}), hachage final identique au TS, itérations moyennes x{ratio:.6}",
        out["stepCount"], reference["stepCount"]
    );
    assert!((ratio - 1.0).abs() < 0.05, "itérations : {ratio}");
    std::fs::remove_dir_all(&dir).expect("nettoyage");
}

#[test]
fn slices_and_snapshot_options_keep_the_final_hash_of_the_continuous_run() {
    let dir = scratch_dir("ca15");
    let base = run_json(&["--years", "10"], &dir.join("a.json"));
    let sliced = run_json(&["--years", "10", "--slices", "3600"], &dir.join("b.json"));
    let snap = run_json(
        &["--years", "10", "--snapshot-at-years", "4.9"],
        &dir.join("c.json"),
    );
    let again = run_json(&["--years", "10"], &dir.join("d.json"));
    assert_eq!(
        base["final"]["stateSha256"], sliced["final"]["stateSha256"],
        "--slices 3600"
    );
    assert_eq!(
        base["final"]["stateSha256"], snap["final"]["stateSha256"],
        "snapshot à mi-parcours"
    );
    assert_eq!(
        base["final"]["stateSha256"], again["final"]["stateSha256"],
        "deux exécutions"
    );
    assert_eq!(base["stepCount"], snap["stepCount"]);
    std::fs::remove_dir_all(&dir).expect("nettoyage");
}

#[test]
fn per_target_with_several_threads_reproduces_the_pairwise_hash() {
    let dir = scratch_dir("d4");
    let base = run_json(&["--years", "5"], &dir.join("a.json"));
    for threads in ["1", "2", "3", "6"] {
        let out = run_json(
            &[
                "--years",
                "5",
                "--kernel",
                "per-target",
                "--threads",
                threads,
            ],
            &dir.join(format!("t{threads}.json")),
        );
        assert_eq!(
            out["final"]["stateSha256"], base["final"]["stateSha256"],
            "{threads} fil(s)"
        );
        assert_eq!(out["kernel"], "per-target");
        assert_eq!(
            out["threads"].as_u64().map(|t| t.to_string()).as_deref(),
            Some(threads)
        );
    }
    std::fs::remove_dir_all(&dir).expect("nettoyage");
}

#[test]
fn invalid_arguments_exit_with_code_2() {
    let scene = fixture("scenes/r1-massive.json");
    let scene = scene.to_str().expect("utf-8");
    let cases: [&[&str]; 11] = [
        &["--scene", scene, "--years", "0", "--out", "x.json"],
        &["--scene", scene, "--years", "-1", "--out", "x.json"],
        &["--scene", scene, "--years", "nan", "--out", "x.json"],
        &[
            "--scene", scene, "--years", "1", "--eps", "0", "--out", "x.json",
        ],
        &[
            "--scene", scene, "--years", "1", "--pn", "maybe", "--out", "x.json",
        ],
        &[
            "--scene", scene, "--years", "1", "--kernel", "gpu", "--out", "x.json",
        ],
        &[
            "--scene",
            scene,
            "--years",
            "1",
            "--snapshot-at-years",
            "1",
            "--out",
            "x.json",
        ],
        &[
            "--scene",
            scene,
            "--years",
            "100",
            "--sample-years",
            "1e-9",
            "--out",
            "x.json",
        ],
        // Plusieurs fils avec le noyau pairwise (séquentiel).
        &[
            "--scene",
            scene,
            "--years",
            "1",
            "--threads",
            "4",
            "--out",
            "x.json",
        ],
        // Durée nulle après arrondi au temps TDB ; durée au-delà du plafond documenté (1e6 ans).
        &["--scene", scene, "--years", "1e-15", "--out", "x.json"],
        &["--scene", scene, "--years", "2e6", "--out", "x.json"],
    ];
    for case in cases {
        assert_eq!(run(case).status.code(), Some(2), "{case:?}");
    }
    assert_eq!(
        run(&["--scene", scene, "--years", "1"]).status.code(),
        Some(2),
        "--out manquant"
    );
}

#[test]
fn runtime_errors_exit_with_code_1() {
    let dir = scratch_dir("err");
    let out = dir.join("o.json");
    let out = out.to_str().expect("utf-8");
    let missing = run(&[
        "--scene",
        "/chemin/inexistant.json",
        "--years",
        "1",
        "--out",
        out,
    ]);
    assert_eq!(missing.status.code(), Some(1), "scène absente");
    let bad_scene = dir.join("bad.json");
    std::fs::write(&bad_scene, "{ pas du json").expect("écriture");
    let invalid = run(&[
        "--scene",
        bad_scene.to_str().expect("utf-8"),
        "--years",
        "1",
        "--out",
        out,
    ]);
    assert_eq!(invalid.status.code(), Some(1), "scène invalide");
    let scene = fixture("scenes/r1-massive.json");
    let unwritable = dir.join("absent").join("o.json");
    let io = run(&[
        "--scene",
        scene.to_str().expect("utf-8"),
        "--years",
        "1",
        "--out",
        unwritable.to_str().expect("utf-8"),
    ]);
    assert_eq!(io.status.code(), Some(1), "sortie non écrivable");
    std::fs::remove_dir_all(&dir).expect("nettoyage");
}

// ---- bench (CA-23) ------------------------------------------------------------------------------------------

#[test]
fn bench_reports_identical_hashes_for_1_2_3_6_threads_and_matches_the_pairwise_run() {
    let scene = fixture("scenes/r1-massive.json");
    let result = cli(
        "bench",
        &[
            "--scene",
            scene.to_str().expect("utf-8"),
            "--years",
            "3",
            "--pairwise-reference",
        ],
    );
    assert_eq!(
        result.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let report: Value = serde_json::from_slice(&result.stdout).expect("JSON sur stdout");
    assert_eq!(report["schema"], "pandora-bench/1");
    assert_eq!(report["hashesIdentical"], true);
    let runs = report["runs"].as_array().expect("runs");
    let threads: Vec<u64> = runs
        .iter()
        .map(|r| r["threads"].as_u64().expect("fils"))
        .collect();
    assert_eq!(threads, [1, 2, 3, 6], "valeurs par défaut de CA-23");
    for r in runs {
        assert_eq!(r["stateSha256"], runs[0]["stateSha256"]);
        assert_eq!(r["effectiveThreads"], r["threads"]);
    }
    assert_eq!(report["pairwise"]["stateSha256"], runs[0]["stateSha256"]);
}

#[test]
fn bench_step_count_equals_the_run_step_count_of_the_same_duration() {
    // `bench` s'arrête au premier pas naturel au-delà de la durée ; `run` échantillonne la sortie dense à l'instant
    // exact : les hachages finaux diffèrent par construction, mais le nombre de pas est le même.
    let dir = scratch_dir("bench-vs-run");
    let scene = fixture("scenes/r1-massive.json");
    let scene = scene.to_str().expect("utf-8");
    let bench = cli(
        "bench",
        &["--scene", scene, "--years", "2", "--threads", "3"],
    );
    assert_eq!(bench.status.code(), Some(0));
    let report: Value = serde_json::from_slice(&bench.stdout).expect("JSON");
    let run_out = run_json(
        &["--years", "2", "--kernel", "per-target", "--threads", "3"],
        &dir.join("r.json"),
    );
    assert_eq!(report["runs"][0]["stepCount"], run_out["stepCount"]);
    std::fs::remove_dir_all(&dir).expect("nettoyage");
}

#[test]
fn bench_arguments_and_errors_use_the_documented_exit_codes() {
    let scene = fixture("scenes/r1-massive.json");
    let scene = scene.to_str().expect("utf-8");
    assert_eq!(
        cli("bench", &["--scene", scene, "--threads", "1,1"])
            .status
            .code(),
        Some(2),
        "fils en double"
    );
    assert_eq!(
        cli("bench", &["--scene", scene, "--threads", "0"])
            .status
            .code(),
        Some(2)
    );
    assert_eq!(
        cli("bench", &["--scene", "/chemin/inexistant.json"])
            .status
            .code(),
        Some(1)
    );
    assert_eq!(cli("bench", &[]).status.code(), Some(2), "--scene manquant");
}

// ---- hash ---------------------------------------------------------------------------------------------------

#[test]
fn hash_of_the_initial_state_equals_the_hash_recorded_by_the_ts_reference() {
    let scene = fixture("scenes/r1-massive.json");
    let result = cli("hash", &["--scene", scene.to_str().expect("utf-8")]);
    assert_eq!(result.status.code(), Some(0));
    let report: Value = serde_json::from_slice(&result.stdout).expect("JSON");
    let reference: Value = serde_json::from_str(
        &std::fs::read_to_string(fixture("reference-ts/r1-100y.json")).expect("référence"),
    )
    .expect("JSON");
    assert_eq!(report["schema"], "pandora-hash/1");
    assert_eq!(
        report["stateSha256"],
        reference["samples"][0]["stateSha256"]
    );
}

#[test]
fn hash_checks_the_recorded_hash_of_a_run_output() {
    let dir = scratch_dir("hash");
    let out = run_json(&["--years", "2"], &dir.join("r.json"));
    let scene = fixture("scenes/r1-massive.json");
    let scene = scene.to_str().expect("utf-8");
    let state_path = dir.join("r.json");
    let ok = cli(
        "hash",
        &[
            "--scene",
            scene,
            "--state",
            state_path.to_str().expect("utf-8"),
        ],
    );
    assert_eq!(
        ok.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&ok.stderr)
    );
    let report: Value = serde_json::from_slice(&ok.stdout).expect("JSON");
    assert_eq!(report["matches"], true);
    assert_eq!(report["stateSha256"], out["final"]["stateSha256"]);
    // Un fichier d'états altéré (une position) est détecté : code 1.
    let mut tampered = out.clone();
    tampered["final"]["bodies"][3]["positionM"][0] = Value::from(1.0);
    let bad_path = dir.join("tampered.json");
    std::fs::write(&bad_path, tampered.to_string()).expect("écriture");
    let bad = cli(
        "hash",
        &[
            "--scene",
            scene,
            "--state",
            bad_path.to_str().expect("utf-8"),
        ],
    );
    assert_eq!(bad.status.code(), Some(1));
    std::fs::remove_dir_all(&dir).expect("nettoyage");
}

// ---- bornes d'entrée et primaire sans masse -----------------------------------------------------------------

#[test]
fn out_of_range_eps_slices_and_output_size_exit_with_code_2() {
    let scene = fixture("scenes/r1-massive.json");
    let scene = scene.to_str().expect("utf-8");
    let cases: [&[&str]; 5] = [
        &[
            "--scene", scene, "--years", "1", "--eps", "1e-17", "--out", "x.json",
        ],
        &[
            "--scene", scene, "--years", "1", "--eps", "0.01", "--out", "x.json",
        ],
        &[
            "--scene", scene, "--years", "1", "--slices", "1000001", "--out", "x.json",
        ],
        // 14 corps × (1e6 + 2) états > 2 000 000 valeurs de sortie.
        &[
            "--scene",
            scene,
            "--years",
            "1000",
            "--sample-years",
            "0.001",
            "--out",
            "x.json",
        ],
        &[
            "--scene", scene, "--years", "1", "--eps", "nan", "--out", "x.json",
        ],
    ];
    for case in cases {
        assert_eq!(run(case).status.code(), Some(2), "{case:?}");
    }
    assert_eq!(
        cli("bench", &["--scene", scene, "--eps", "1e-2"])
            .status
            .code(),
        Some(2)
    );
}

#[test]
fn a_massless_primary_is_refused_with_the_1pn_and_accepted_without() {
    let dir = scratch_dir("massless");
    let text = std::fs::read_to_string(fixture("scenes/r1-massive.json")).expect("scène");
    let massless = text.replacen("132712440041279470000", "0", 1);
    assert_ne!(text, massless, "le GM du Soleil doit avoir été remplacé");
    let path = dir.join("massless.json");
    std::fs::write(&path, massless).expect("écriture");
    let scene = path.to_str().expect("utf-8");
    let out = dir.join("o.json");
    let out = out.to_str().expect("utf-8");
    let refused = run(&["--scene", scene, "--years", "1", "--pn", "on", "--out", out]);
    assert_eq!(refused.status.code(), Some(2));
    let message = String::from_utf8_lossy(&refused.stderr);
    assert!(
        message.contains("GM > 0") && message.contains("--pn off"),
        "{message}"
    );
    assert_eq!(
        cli("bench", &["--scene", scene, "--years", "1"])
            .status
            .code(),
        Some(2),
        "bench, 1PN par défaut"
    );
    let accepted = run(&[
        "--scene", scene, "--years", "0.1", "--pn", "off", "--out", out,
    ]);
    assert_eq!(
        accepted.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&accepted.stderr)
    );
    std::fs::remove_dir_all(&dir).expect("nettoyage");
}
