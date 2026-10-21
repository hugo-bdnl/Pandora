//! Erreur des événements (lot P5). Fichier interne ajouté par L0.

use std::fmt;

use pandora_model::{EventId, ModelError};

use crate::envelope::EventKind;

#[derive(Debug, Clone, PartialEq)]
pub enum EventError {
    UnknownKind(EventKind),
    UnsupportedVersion { kind: EventKind, version: u32 },
    InvalidPayload(String),
    DuplicateId(EventId),
    Model(ModelError),
}

impl fmt::Display for EventError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for EventError {}

impl EventError {
    /// Clé i18n du message (lot P5).
    pub fn message_key(&self) -> &'static str {
        unimplemented!("lot P5")
    }

    /// Arguments du message (lot P5).
    pub fn message_args(&self) -> Vec<(String, String)> {
        unimplemented!("lot P5")
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
