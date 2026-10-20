//! Horloge de simulation de G1 : temps TDB présenté = époque de la scène + warp × temps mural.
//! Le temps présenté sert à échantillonner `sim::runner` (G5) : le rendu lit l'état, il ne le modifie jamais.

use std::path::{Path, PathBuf};

/// Année julienne en secondes (IAU).
pub const JULIAN_YEAR_S: f64 = 365.25 * 86_400.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SimClock {
    pub epoch_tdb_s: f64,
    pub warp_years_per_s: f64,
}

impl SimClock {
    /// Temps TDB présenté à `wall_s` secondes après la première frame.
    pub fn t_tdb_s(&self, wall_s: f64) -> f64 {
        self.epoch_tdb_s + self.warp_years_per_s * JULIAN_YEAR_S * wall_s
    }
}

/// Nom de fichier de la scène (`r1` -> `r1-massive.json`).
fn scene_file_name(scene: &str) -> Result<String, String> {
    if scene.is_empty() || !scene.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err(format!("nom de scène invalide : `{scene}`"));
    }
    Ok(format!("{scene}-massive.json"))
}

/// Cherche `proto/shared/data/scenes/<scène>-massive.json` en remontant depuis `start`.
pub fn find_scene_file(start: &Path, scene: &str) -> Result<PathBuf, String> {
    let name = scene_file_name(scene)?;
    start
        .ancestors()
        .map(|dir| dir.join("proto/shared/data/scenes").join(&name))
        .find(|candidate| candidate.is_file())
        .ok_or_else(|| format!("scène `{name}` introuvable depuis {}", start.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_is_declared() {}

    #[test]
    fn clock_advances_by_warp_years_per_second() {
        let clock = SimClock {
            epoch_tdb_s: 100.0,
            warp_years_per_s: 1.0,
        };
        assert_eq!(clock.t_tdb_s(2.0), 100.0 + 2.0 * JULIAN_YEAR_S);
    }

    #[test]
    fn scene_names_are_validated() {
        assert!(scene_file_name("r1").is_ok());
        assert!(scene_file_name("../x").is_err());
        assert!(scene_file_name("").is_err());
    }
}
