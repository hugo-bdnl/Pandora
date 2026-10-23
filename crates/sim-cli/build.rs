//! Embarque dans le binaire le commit courant (suffixe `-dirty` si l'arbre est modifié) : `PANDORA_GIT_COMMIT`,
//! écho du champ `gitCommit` des sorties `run` et `bench`. Même principe que `crates/app/build.rs` : le champ est
//! INDICATIF (le script ne se relance que si `.git/HEAD` ou `.git/index` change) ; pour une mesure qui compte,
//! compiler depuis un arbre propre : `-dirty` n'est fiable QUE sur un build propre (un fichier suivi modifié après la
//! compilation, sans changement de l'index, n'est pas détecté).
//!
//! Le script se relance aussi quand la référence pointée par HEAD (`refs/heads/<branche>`) ou `packed-refs` change,
//! pour que `gitCommit` suive un commit fait sans toucher à HEAD (comme le prototype).

use std::process::Command;

fn git(args: &[&str]) -> Option<String> {
    Command::new("git")
        .args(args)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
}

fn main() {
    let commit = match git(&["rev-parse", "HEAD"]) {
        Some(hash) => {
            let dirty = git(&["status", "--porcelain", "--untracked-files=no"])
                .is_some_and(|s| !s.is_empty());
            if dirty { format!("{hash}-dirty") } else { hash }
        }
        None => "unknown".to_owned(),
    };
    println!("cargo:rustc-env=PANDORA_GIT_COMMIT={commit}");
    for path in [
        "../../.git/HEAD",
        "../../.git/index",
        "../../.git/packed-refs",
    ] {
        println!("cargo:rerun-if-changed={path}");
    }
    // Référence pointée par HEAD (`ref: refs/heads/<branche>`) : son fichier change à chaque commit.
    if let Ok(head) = std::fs::read_to_string("../../.git/HEAD")
        && let Some(reference) = head.strip_prefix("ref: ")
    {
        println!("cargo:rerun-if-changed=../../.git/{}", reference.trim());
    }
}
