//! Rapport du banc B0 : en-tête de run (machine, commit, arbre propre ou non) et écriture des sorties.

use std::path::Path;
use std::process::Command;

/// Ce qui identifie un run : machine déclarée (`PANDORA_MACHINE`), commit, arbre git propre ou non.
#[derive(Debug, Clone)]
pub struct RunInfo {
    pub machine: Option<String>,
    pub commit: String,
    pub dirty: bool,
    pub logical_cpus: usize,
    pub profile: &'static str,
}

fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .args(args)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

/// Relevé de l'identité du run.
pub fn run_info() -> RunInfo {
    RunInfo {
        machine: std::env::var("PANDORA_MACHINE")
            .ok()
            .filter(|m| !m.trim().is_empty()),
        commit: git(&["rev-parse", "--short=9", "HEAD"]).unwrap_or_else(|| "inconnu".into()),
        dirty: git(&["status", "--porcelain", "--untracked-files=no"])
            .is_none_or(|s| !s.is_empty()),
        logical_cpus: std::thread::available_parallelism().map_or(1, usize::from),
        profile: if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        },
    }
}

impl RunInfo {
    /// Bloc Markdown d'en-tête. Sans `PANDORA_MACHINE`, la mesure est « non officielle ».
    pub fn markdown(&self) -> String {
        let machine = self.machine.as_deref().map_or(
            "**non renseignée : mesure non officielle**".to_owned(),
            str::to_owned,
        );
        format!(
            "- Machine (`PANDORA_MACHINE`) : {machine}\n- Commit : `{}`{}\n- Processeurs logiques visibles : {}\n- Profil : {}\n",
            self.commit,
            if self.dirty {
                " (arbre modifié : mesure non officielle)"
            } else {
                ""
            },
            self.logical_cpus,
            self.profile
        )
    }

    /// Mesure officielle : machine déclarée, arbre propre, build `release`.
    pub fn official(&self) -> bool {
        self.machine.is_some() && !self.dirty && self.profile == "release"
    }
}

/// Affiche `text` et l'écrit dans `dir/name` (dossier créé au besoin).
pub fn emit(dir: &Path, name: &str, text: &str) {
    println!("{text}");
    if let Err(e) = std::fs::create_dir_all(dir).and_then(|()| std::fs::write(dir.join(name), text))
    {
        eprintln!("écriture de {name} impossible : {e}");
    }
}

/// Médiane d'une liste de mesures (copie triée), 0 pour une liste vide.
pub fn median(values: &[f64]) -> f64 {
    let mut v = values.to_vec();
    v.sort_by(f64::total_cmp);
    match v.len() {
        0 => 0.0,
        n if n % 2 == 1 => v[n / 2],
        n => 0.5 * (v[n / 2 - 1] + v[n / 2]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn median_of_odd_and_even_lists() {
        assert_eq!(median(&[3.0, 1.0, 2.0]), 2.0);
        assert_eq!(median(&[4.0, 1.0, 2.0, 3.0]), 2.5);
        assert_eq!(median(&[]), 0.0);
    }

    #[test]
    fn a_run_without_machine_is_not_official() {
        let info = RunInfo {
            machine: None,
            commit: "abc".into(),
            dirty: false,
            logical_cpus: 12,
            profile: "release",
        };
        assert!(!info.official());
        assert!(info.markdown().contains("non officielle"));
    }
}
