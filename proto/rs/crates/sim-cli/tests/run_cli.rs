//! Tests du binaire `pandora-sim run` : de bout en bout contre la référence TS (CA-11, CA-12, CA-15 partiel) et
//! codes de sortie (spec 002 § 4.2 : arguments invalides = 2, erreur d'exécution = 1).

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;

fn shared(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../shared")
        .join(rel)
}

fn scratch_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("pandora-run-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("répertoire temporaire");
    dir
}

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_pandora-sim"))
        .arg("run")
        .args(args)
        .output()
        .expect("lancement de pandora-sim")
}

fn run_json(extra: &[&str], out: &Path) -> Value {
    let scene = shared("data/scenes/r1-massive.json");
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
        &std::fs::read_to_string(shared("reference/ts/r1-100y.json")).expect("référence"),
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
    assert!((ratio - 1.0).abs() < 0.05, "CA-12 itérations : {ratio}");
    assert!(out["yearsPerS"].as_f64().expect("débit") > 0.0);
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
    let dir = scratch_dir("ca14");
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
    let scene = shared("data/scenes/r1-massive.json");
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
    let scene = shared("data/scenes/r1-massive.json");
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
