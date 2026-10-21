//! Erreurs d'import / export (lot P8). Fichier interne ajouté par L0.

use std::fmt;

use pandora_events::EventError;
use pandora_model::ModelError;

#[derive(Debug, Clone, PartialEq)]
pub enum ImportError {
    TooLarge,
    Io(String),
    Syntax(String),
    UnknownFormat,
    UnsupportedVersion(u32),
    Invalid(String),
    DuplicateId(String),
    IdCollision(u64),
    EpochOutOfRange(f64),
    UnknownMessageKey(String),
    Event(EventError),
    Model(ModelError),
}

#[derive(Debug, Clone, PartialEq)]
pub enum ExportError {
    Io(String),
    NonFinite(String),
}

impl fmt::Display for ImportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl fmt::Display for ExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for ImportError {}
impl std::error::Error for ExportError {}

impl ImportError {
    /// Clé i18n du message (lot P8).
    pub fn message_key(&self) -> &'static str {
        unimplemented!("lot P8")
    }

    /// Arguments du message (lot P8).
    pub fn message_args(&self) -> Vec<(String, String)> {
        unimplemented!("lot P8")
    }
}

impl ExportError {
    /// Clé i18n du message (lot P8).
    pub fn message_key(&self) -> &'static str {
        unimplemented!("lot P8")
    }

    /// Arguments du message (lot P8).
    pub fn message_args(&self) -> Vec<(String, String)> {
        unimplemented!("lot P8")
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
