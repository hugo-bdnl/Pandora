//! Expose le commit Git du build (`PANDORA_GIT_COMMIT`) pour le champ `gitCommit` de la sortie `run`.
//! Le commit est celui de HEAD au moment de la compilation ; `unknown` si Git est indisponible.

use std::process::Command;

fn main() {
    let commit = Command::new("git")
        .args(["rev-parse", "HEAD"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map_or_else(|| "unknown".to_string(), |s| s.trim().to_string());
    println!("cargo:rustc-env=PANDORA_GIT_COMMIT={commit}");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../../../../.git/HEAD");
    if let Ok(head) = std::fs::read_to_string("../../../../.git/HEAD")
        && let Some(reference) = head.strip_prefix("ref: ")
    {
        println!(
            "cargo:rerun-if-changed=../../../../.git/{}",
            reference.trim()
        );
    }
}
