//! Localisation des assets partagés (`proto/shared/assets`) pour les fabriques de passes.

use std::path::{Path, PathBuf};

/// Remonte depuis `start` jusqu'à trouver `proto/shared/assets`.
pub fn find_assets_dir(start: &Path) -> Option<PathBuf> {
    start
        .ancestors()
        .map(|dir| dir.join("proto/shared/assets"))
        .find(|candidate| candidate.is_dir())
}

/// Dossier des assets partagés, cherché depuis le répertoire courant puis l'exécutable.
pub fn shared_assets_dir() -> Result<PathBuf, String> {
    let from_cwd = std::env::current_dir()
        .ok()
        .and_then(|d| find_assets_dir(&d));
    let from_exe = std::env::current_exe()
        .ok()
        .and_then(|e| find_assets_dir(&e));
    from_cwd
        .or(from_exe)
        .ok_or_else(|| "dossier proto/shared/assets introuvable".to_string())
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_is_declared() {}

    #[test]
    fn shared_assets_are_found_from_the_workspace() {
        let dir = super::shared_assets_dir().expect("assets partagés");
        assert!(dir.is_dir());
    }
}
