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
    /// Clé i18n du message (`i18n::keys::model`, `errors-model.ftl`).
    pub fn message_key(&self) -> &'static str {
        match self {
            Self::UnknownCategory(_) => "model-unknown-category",
            Self::DuplicateCategory(_) => "model-duplicate-category",
            Self::DuplicateObject(_) => "model-duplicate-object",
            Self::UnknownObject(_) => "model-unknown-object",
            Self::MissingProperty(_) => "model-missing-property",
            Self::OutOfRange { .. } => "model-out-of-range",
            Self::NonFinite(_) => "model-non-finite",
            Self::UnitMismatch(_) => "model-unit-mismatch",
        }
    }

    /// Arguments du message : `category`, `object` (identifiant), `key`, `value` (SI, notation scientifique).
    pub fn message_args(&self) -> Vec<(String, String)> {
        let arg = |k: &str, v: String| (k.to_string(), v);
        match self {
            Self::UnknownCategory(c) | Self::DuplicateCategory(c) => {
                vec![arg("category", c.0.clone())]
            }
            Self::DuplicateObject(id) | Self::UnknownObject(id) => {
                vec![arg("object", id.0.to_string())]
            }
            Self::MissingProperty(k) | Self::NonFinite(k) | Self::UnitMismatch(k) => {
                vec![arg("key", k.0.clone())]
            }
            Self::OutOfRange { key, value_si } => {
                vec![
                    arg("key", key.0.clone()),
                    arg("value", format!("{value_si:e}")),
                ]
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_variant_has_a_model_prefixed_key_and_arguments() {
        let key = || PropertyKey("k".into());
        let category = || CategoryId("c".into());
        let errors = [
            ModelError::UnknownCategory(category()),
            ModelError::DuplicateCategory(category()),
            ModelError::DuplicateObject(ObjectId(1)),
            ModelError::UnknownObject(ObjectId(1)),
            ModelError::MissingProperty(key()),
            ModelError::OutOfRange {
                key: key(),
                value_si: 1.0,
            },
            ModelError::NonFinite(key()),
            ModelError::UnitMismatch(key()),
        ];
        for e in errors {
            assert!(e.message_key().starts_with("model-"));
            assert!(!e.message_args().is_empty());
        }
    }
}
