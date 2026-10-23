//! Tests du binaire `pandora-sim procgen` : CA-52 (reprise de CA-16 de la spec 002) de bout en bout et codes de
//! sortie (spec 002 § 4.2).

use std::path::{Path, PathBuf};
use std::process::Command;

fn scratch_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("pandora-cli-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("répertoire temporaire");
    dir
}

fn run(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_pandora-sim"))
        .arg("procgen")
        .args(args)
        .output()
        .expect("lancement de pandora-sim")
}

fn hash_of(dir: &Path, version: &str, order: &str) -> String {
    let out = dir.join(format!("{version}-{}.json", order.replace(':', "_")));
    let result = run(&[
        "--seed",
        "42",
        "--regions",
        "10",
        "--per-region",
        "1000",
        "--version",
        version,
        "--order",
        order,
        "--out",
        out.to_str().expect("chemin utf-8"),
    ]);
    assert_eq!(result.status.code(), Some(0), "{result:?}");
    let json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(out).expect("lecture")).expect("json");
    assert_eq!(json["schema"], "pandora-procgen/1");
    assert_eq!(json["count"], 10_000);
    json["paramsSha256"].as_str().expect("hachage").to_string()
}

#[test]
fn ca52_hash_is_order_independent_repeatable_and_version_sensitive() {
    let dir = scratch_dir("ca52");
    let forward = hash_of(&dir, "0", "forward");
    assert_eq!(
        forward,
        "36d696bd49ad979ab4d97b2c0abd91c2f70306e3dcfc4f8ca5a075ae16780542"
    );
    assert_eq!(forward, hash_of(&dir, "0", "reverse"));
    assert_eq!(forward, hash_of(&dir, "0", "shuffle:42"));
    assert_eq!(forward, hash_of(&dir, "0", "forward"));
    assert_ne!(forward, hash_of(&dir, "1", "forward"));
    println!("CA-52 CLI : 10 000 objets, forward = reverse = shuffle:42 = {forward}");
    std::fs::remove_dir_all(&dir).expect("nettoyage");
}

#[test]
fn invalid_arguments_exit_with_code_2() {
    let base = ["--seed", "1", "--version", "0", "--out", "x.json"];
    let cases: [&[&str]; 6] = [
        &["--regions", "0", "--per-region", "1", "--order", "forward"],
        &["--regions", "1", "--per-region", "1", "--order", "sideways"],
        &["--regions", "1", "--per-region", "1", "--order", "shuffle:"],
        &["--regions", "-1", "--per-region", "1", "--order", "forward"],
        // Juste au-dessus du plafond (2^24 objets).
        &[
            "--regions",
            "16777217",
            "--per-region",
            "1",
            "--order",
            "forward",
        ],
        // Produit hors limite.
        &[
            "--regions",
            "100000",
            "--per-region",
            "100000",
            "--order",
            "forward",
        ],
    ];
    for case in cases {
        let args: Vec<&str> = case.iter().chain(base.iter()).copied().collect();
        assert_eq!(run(&args).status.code(), Some(2), "{case:?}");
    }
    // Argument obligatoire manquant (--out).
    let missing = run(&[
        "--seed",
        "1",
        "--regions",
        "1",
        "--per-region",
        "1",
        "--version",
        "0",
        "--order",
        "forward",
    ]);
    assert_eq!(missing.status.code(), Some(2));
}

#[test]
fn unwritable_output_exits_with_code_1() {
    let dir = scratch_dir("io");
    let bad = dir.join("absent").join("out.json");
    let result = run(&[
        "--seed",
        "1",
        "--regions",
        "1",
        "--per-region",
        "1",
        "--version",
        "0",
        "--order",
        "forward",
        "--out",
        bad.to_str().expect("chemin utf-8"),
    ]);
    assert_eq!(result.status.code(), Some(1));
    std::fs::remove_dir_all(&dir).expect("nettoyage");
}
