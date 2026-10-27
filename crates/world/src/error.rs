//! Erreur du monde (lot P7). Fichier interne ajouté par L0.

use std::fmt;

use pandora_data::DataError;
use pandora_events::EventError;
use pandora_model::ModelError;
use pandora_scenario::ImportError;
use pandora_sim::SimError;

use crate::time::TimeError;

#[derive(Debug)]
pub enum WorldError {
    Sim(SimError),
    Event(EventError),
    Model(ModelError),
    Data(DataError),
    Import(ImportError),
    Time(TimeError),
    OutOfRange(f64),
    Channel,
}

impl fmt::Display for WorldError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for WorldError {}

impl WorldError {
    /// Clé i18n du message : celle de l'erreur enveloppée pour `Sim`, `Event`, `Model`, `Data`, `Import` et `Time`
    /// (chaque crate fournit la sienne) ; `world-out-of-range` et `world-channel` pour les deux variantes propres.
    pub fn message_key(&self) -> &'static str {
        match self {
            Self::Sim(e) => e.message_key(),
            Self::Event(e) => e.message_key(),
            Self::Model(e) => e.message_key(),
            Self::Data(e) => e.message_key(),
            Self::Import(e) => e.message_key(),
            Self::Time(e) => e.message_key(),
            Self::OutOfRange(_) => "world-out-of-range",
            Self::Channel => "world-channel",
        }
    }

    /// Arguments du message : ceux de l'erreur enveloppée, ou `t_tdb_s` pour `OutOfRange`.
    pub fn message_args(&self) -> Vec<(String, String)> {
        match self {
            Self::Sim(e) => e.message_args(),
            Self::Event(e) => e.message_args(),
            Self::Model(e) => e.message_args(),
            Self::Data(e) => e.message_args(),
            Self::Import(e) => e.message_args(),
            Self::Time(e) => e.message_args(),
            Self::OutOfRange(t) => vec![("t_tdb_s".to_string(), format!("{t:e}"))],
            Self::Channel => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pandora_model::ObjectId;

    #[test]
    fn own_variants_have_world_keys() {
        assert_eq!(
            WorldError::OutOfRange(1.0).message_key(),
            "world-out-of-range"
        );
        assert_eq!(WorldError::OutOfRange(1.0).message_args()[0].0, "t_tdb_s");
        assert_eq!(WorldError::Channel.message_key(), "world-channel");
    }

    #[test]
    fn wrapped_errors_keep_the_key_of_their_crate() {
        let model = WorldError::Model(ModelError::UnknownObject(ObjectId(3)));
        assert_eq!(model.message_key(), "model-unknown-object");
        assert_eq!(
            model.message_args(),
            vec![("object".to_string(), "3".to_string())]
        );
        let sim = WorldError::Sim(SimError::PrimaryWithoutMass);
        assert_eq!(sim.message_key(), "sim-primary-without-mass");
    }
}
