//! État de simulation (ex-`scene.rs` sans lecture de fichier : la lecture passe dans `data`), lot P1.

use std::fmt;

/// Corps de l'état (unités SI).
#[derive(Debug, Clone, PartialEq)]
pub struct BodyState {
    pub position_m: [f64; 3],
    pub velocity_m_per_s: [f64; 3],
    pub gm_m3_per_s2: f64,
    pub radius_m: f64,
}

/// État complet à un instant TDB.
#[derive(Debug, Clone, PartialEq)]
pub struct State {
    pub t_tdb_s: f64,
    pub bodies: Vec<BodyState>,
}

/// Erreur de la bibliothèque de simulation (variantes du prototype).
#[derive(Debug)]
pub enum SimError {
    /// Fichier illisible.
    Io(String),
    /// Contenu invalide.
    Invalid(String),
    /// Échec numérique de l'intégration (état non fini, pas rejeté trop souvent).
    Integration(String),
}

impl fmt::Display for SimError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for SimError {}

impl SimError {
    /// Clé i18n du message (lot P1).
    pub fn message_key(&self) -> &'static str {
        unimplemented!("lot P1")
    }

    /// Arguments du message (lot P1).
    pub fn message_args(&self) -> Vec<(String, String)> {
        unimplemented!("lot P1")
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
