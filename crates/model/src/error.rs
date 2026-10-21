//! Erreur du modèle (lot P7). Fichier interne ajouté par L0 : le contrat place `ModelError` après `region.rs`.

use std::fmt;

use crate::ids::{CategoryId, ObjectId, PropertyKey};

#[derive(Debug, Clone, PartialEq)]
pub enum ModelError {
    UnknownCategory(CategoryId),
    DuplicateCategory(CategoryId),
    DuplicateObject(ObjectId),
    UnknownObject(ObjectId),
    MissingProperty(PropertyKey),
    OutOfRange { key: PropertyKey, value_si: f64 },
    NonFinite(PropertyKey),
    UnitMismatch(PropertyKey),
}

impl fmt::Display for ModelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for ModelError {}

impl ModelError {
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
