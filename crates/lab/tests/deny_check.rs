//! L0, CA-04 : `cargo deny check licenses bans sources` dans la commande unique de test (ADR-0010).
//! Aucune dépendance GPL / LGPL / AGPL (D10) ; registre crates.io seul ; pas de dépendance générique `*`.

use std::path::Path;
use std::process::Command;

#[test]
fn cargo_deny_licenses_bans_sources_pass() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());
    let out = Command::new(cargo)
        .args(["deny", "--locked", "check", "licenses", "bans", "sources"])
        .current_dir(&root)
        .output()
        .expect("cargo-deny introuvable : `cargo install cargo-deny --locked`");
    assert!(
        out.status.success(),
        "cargo deny a échoué :\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
}
