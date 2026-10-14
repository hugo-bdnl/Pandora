//! Scène et état : `load_scene(path)`, format `r1-massive.json` (spec § 2.2).

use std::fmt;
use std::path::Path;

/// Erreur de la bibliothèque de simulation.
#[derive(Debug)]
pub enum SimError {
    /// Fichier illisible.
    Io(String),
    /// Contenu invalide.
    Invalid(String),
}

impl fmt::Display for SimError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(m) => write!(f, "erreur d'E/S : {m}"),
            Self::Invalid(m) => write!(f, "scène invalide : {m}"),
        }
    }
}

impl std::error::Error for SimError {}

/// Corps de la scène (unités SI).
#[derive(Debug, Clone, PartialEq)]
pub struct BodyState {
    pub id: String,
    pub name: String,
    pub gm_m3_per_s2: f64,
    pub radius_m: f64,
    pub position_m: [f64; 3],
    pub velocity_m_per_s: [f64; 3],
}

/// Scène chargée depuis un fichier JSON.
#[derive(Debug, Clone, PartialEq)]
pub struct Scene {
    pub format_version: u32,
    pub name: String,
    pub epoch_tdb_s: f64,
    pub primary_index: usize,
    pub bodies: Vec<BodyState>,
}

/// État complet à un instant TDB.
#[derive(Debug, Clone, PartialEq)]
pub struct State {
    pub t_tdb_s: f64,
    pub bodies: Vec<BodyState>,
}

/// Charge une scène. À implémenter en P2.
pub fn load_scene(_path: &Path) -> Result<Scene, SimError> {
    todo!("P2 : lecture et validation de la scène JSON")
}

#[cfg(test)]
mod tests {
    /// Test vide : le module est déclaré et compile (squelette L0).
    #[test]
    fn module_is_declared() {}
}
