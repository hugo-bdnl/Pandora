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
    /// Clé i18n du message (lot P7).
    pub fn message_key(&self) -> &'static str {
        unimplemented!("lot P7")
    }

    /// Arguments du message (lot P7).
    pub fn message_args(&self) -> Vec<(String, String)> {
        unimplemented!("lot P7")
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
