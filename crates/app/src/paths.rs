//! Racine des données et dossier utilisateur (`workspace-e1.1.md` § 5).
//!
//! Racine : `--root` si fourni ; sinon le dossier de l'exécutable s'il contient `data/sources.json` (forme portable) ;
//! sinon ses ancêtres, 4 niveaux au plus (forme `cargo run` : `target/<profil>/` -> racine du dépôt) ; sinon `None`
//! (l'appelant affiche la boîte de dialogue « données introuvables »).

use std::path::{Path, PathBuf};

/// Fichier dont la présence désigne une racine de données.
pub const ROOT_MARKER: &str = "data/sources.json";
/// Nombre maximal d'ancêtres examinés au-dessus du dossier de l'exécutable.
pub const MAX_ANCESTORS: usize = 4;

fn is_root(dir: &Path) -> bool {
    dir.join(ROOT_MARKER).is_file()
}

/// Résout la racine ; `explicit` doit lui aussi contenir `data/sources.json`.
pub fn resolve_root(explicit: Option<&Path>, exe_dir: &Path) -> Option<PathBuf> {
    if let Some(dir) = explicit {
        return is_root(dir).then(|| dir.to_path_buf());
    }
    exe_dir
        .ancestors()
        .take(MAX_ANCESTORS + 1)
        .find(|dir| is_root(dir))
        .map(Path::to_path_buf)
}

/// Dossier `user/` (créé avec `saves/`, `scenarios/` et `logs/`) : à côté de l'exécutable, sinon `%LOCALAPPDATA%\Pandora\user`.
/// Retourne le dossier et, en cas de repli, un message à journaliser.
pub fn ensure_user_dir(
    exe_dir: &Path,
    local_app_data: Option<&Path>,
) -> Result<(PathBuf, Option<String>), String> {
    let create = |base: &Path| -> std::io::Result<()> {
        std::fs::create_dir_all(base.join("saves"))?;
        std::fs::create_dir_all(base.join("scenarios"))?;
        std::fs::create_dir_all(base.join("logs"))
    };
    let primary = exe_dir.join("user");
    match create(&primary) {
        Ok(()) => Ok((primary, None)),
        Err(first) => {
            let fallback = local_app_data
                .ok_or_else(|| {
                    format!(
                        "{} non inscriptible ({first}) et pas de %LOCALAPPDATA%",
                        primary.display()
                    )
                })?
                .join("Pandora")
                .join("user");
            create(&fallback).map_err(|e| format!("{} : {e}", fallback.display()))?;
            Ok((
                fallback.clone(),
                Some(format!(
                    "{} non inscriptible ({first}) : repli sur {}",
                    primary.display(),
                    fallback.display()
                )),
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("pandora-paths-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dossier temporaire");
        dir
    }

    fn make_root(dir: &Path) {
        std::fs::create_dir_all(dir.join("data")).expect("data/");
        std::fs::write(dir.join(ROOT_MARKER), "{}").expect("marqueur");
    }

    #[test]
    fn explicit_root_wins_and_must_be_valid() {
        let base = scratch("explicit");
        let (good, bad) = (base.join("good"), base.join("bad"));
        make_root(&good);
        std::fs::create_dir_all(&bad).expect("bad/");
        assert_eq!(resolve_root(Some(&good), &base), Some(good.clone()));
        assert_eq!(resolve_root(Some(&bad), &good), None);
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn portable_form_uses_the_executable_directory() {
        let base = scratch("portable");
        make_root(&base);
        assert_eq!(resolve_root(None, &base), Some(base.clone()));
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn cargo_run_form_climbs_at_most_four_levels() {
        let base = scratch("climb");
        make_root(&base);
        let four = base.join("a/b/c/d");
        let five = four.join("e");
        std::fs::create_dir_all(&five).expect("arbre");
        assert_eq!(resolve_root(None, &four), Some(base.clone()));
        assert_eq!(resolve_root(None, &five), None);
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn user_dir_is_created_next_to_the_executable() {
        let base = scratch("user");
        let (dir, note) = ensure_user_dir(&base, None).expect("créé");
        assert_eq!(dir, base.join("user"));
        assert!(note.is_none() && dir.join("scenarios").is_dir() && dir.join("logs").is_dir());
        assert!(dir.join("saves").is_dir());
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn user_dir_falls_back_to_local_app_data() {
        let base = scratch("fallback");
        let blocked = base.join("exe");
        std::fs::write(&blocked, "fichier, pas un dossier").expect("bloqueur");
        let local = base.join("local");
        let (dir, note) = ensure_user_dir(&blocked, Some(&local)).expect("repli");
        assert_eq!(dir, local.join("Pandora").join("user"));
        assert!(note.is_some());
        assert!(ensure_user_dir(&blocked, None).is_err());
        let _ = std::fs::remove_dir_all(base);
    }
}
