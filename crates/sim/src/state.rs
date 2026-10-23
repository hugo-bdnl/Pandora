//! État de simulation (ex-`scene.rs` du prototype, sans lecture de fichier : la lecture est dans `data`) et erreur
//! du crate. Lot P1, porté.
//!
//! Convention de `sim` : le corps d'indice 0 d'un [`State`] est l'étoile primaire, porteuse du terme 1PN solaire
//! (`ForceModel::solar_1pn`). Le prototype passait cet indice dans l'état ; le contrat d'API de production ne le
//! porte pas (voir `forces::PRIMARY_BODY_INDEX`).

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
#[derive(Debug, Clone, PartialEq)]
pub enum SimError {
    /// Fichier illisible.
    Io(String),
    /// Entrée invalide (état, configuration, argument).
    Invalid(String),
    /// Échec numérique de l'intégration (état non fini, pas rejeté trop souvent).
    Integration(String),
    /// Le 1PN solaire est actif mais le corps 0 (étoile primaire) n'a pas de GM strictement positif.
    PrimaryWithoutMass,
}

impl fmt::Display for SimError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(m) => write!(f, "erreur d'E/S : {m}"),
            Self::Invalid(m) => write!(f, "entrée invalide : {m}"),
            Self::Integration(m) => write!(f, "échec de l'intégration : {m}"),
            Self::PrimaryWithoutMass => write!(
                f,
                "1PN solaire actif mais le corps 0 (étoile primaire) n'a pas de GM > 0"
            ),
        }
    }
}

impl std::error::Error for SimError {}

impl SimError {
    /// Clé i18n du message (`errors-sim.ftl`, déclarée dans `pandora_i18n::keys::sim`).
    pub fn message_key(&self) -> &'static str {
        match self {
            Self::Io(_) => "sim-io",
            Self::Invalid(_) => "sim-invalid",
            Self::Integration(_) => "sim-integration",
            Self::PrimaryWithoutMass => "sim-primary-without-mass",
        }
    }

    /// Arguments du message : `detail`, le texte technique (journal ; non traduit).
    pub fn message_args(&self) -> Vec<(String, String)> {
        match self {
            Self::Io(detail) | Self::Invalid(detail) | Self::Integration(detail) => {
                vec![("detail".to_string(), detail.clone())]
            }
            Self::PrimaryWithoutMass => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_variant_has_a_distinct_key_and_a_detail_argument() {
        let errors = [
            SimError::Io("a".into()),
            SimError::Invalid("b".into()),
            SimError::Integration("c".into()),
        ];
        let keys: Vec<_> = errors.iter().map(SimError::message_key).collect();
        assert_eq!(keys, ["sim-io", "sim-invalid", "sim-integration"]);
        assert_eq!(
            SimError::PrimaryWithoutMass.message_key(),
            "sim-primary-without-mass"
        );
        assert!(SimError::PrimaryWithoutMass.message_args().is_empty());
        for (e, detail) in errors.iter().zip(["a", "b", "c"]) {
            assert_eq!(
                e.message_args(),
                vec![("detail".to_string(), detail.to_string())]
            );
            assert!(e.to_string().contains(detail));
        }
    }
}
