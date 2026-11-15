//! Embarque dans le binaire le commit courant (suffixe `-dirty` si l'arbre est modifié) : `PANDORA_GIT_COMMIT`.
//! `run.json` ne peut pas le demander à `git` à l'exécution (le dossier portable n'a pas de dépôt).
//!
//! `gitCommit` est INDICATIF. Le script ne se relance que si `.git/HEAD` ou `.git/index` change. Un source modifié
//! sans que l'index change (édition d'un fichier suivi, non indexé, après une compilation) laisse donc un binaire
//! dont `gitCommit` peut être faux et SANS `-dirty`, alors que l'arbre ne correspond pas au commit. Élargir
//! `rerun-if-changed` aux sources relancerait ce script (et le crate) à chaque édition, ce qui fausserait la mesure
//! de CA-12 (temps de reconstruction incrémentale) : c'est volontairement évité. Pour une mesure qui compte,
//! compiler depuis un arbre propre (le harnais l'exige).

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
    // Le commit change sans que le source change : relancer quand HEAD ou l'index bougent.
    for path in ["../../.git/HEAD", "../../.git/index"] {
        println!("cargo:rerun-if-changed={path}");
    }
}
