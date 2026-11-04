//! Erreur des événements (lot P5).

use std::fmt;

use pandora_model::{EventId, ModelError, ObjectId};

use crate::envelope::EventKind;

#[derive(Debug, Clone, PartialEq)]
pub enum EventError {
    UnknownKind(EventKind),
    UnsupportedVersion {
        kind: EventKind,
        version: u32,
    },
    InvalidPayload(String),
    DuplicateId(EventId),
    /// `seq` déjà pris dans le journal.
    DuplicateSeq(u64),
    /// Un type du même `EventKind` est déjà enregistré.
    DuplicateKind(EventKind),
    /// La cible n'a pas le rôle de masse-test : `modify-body` et `remove-body` ne valent que pour elles (ADR-0022).
    NotATestMass(ObjectId),
    /// Saisie hors des bornes physiques (modele-dynamique.md § Bornes physiques des saisies, EF-16, ENF-19) :
    /// `quantity` nomme la grandeur (`mass`, `radius`, `gm`, `position`, `velocity`), `value` la valeur refusée (SI).
    OutOfBounds {
        quantity: String,
        value: f64,
    },
    Model(ModelError),
}

impl fmt::Display for EventError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for EventError {}

impl EventError {
    /// Clé i18n du message : celle du modèle pour `Model`, `event-*` sinon (`errors-event.ftl`).
    pub fn message_key(&self) -> &'static str {
        match self {
            Self::UnknownKind(_) => "event-unknown-kind",
            Self::UnsupportedVersion { .. } => "event-unsupported-version",
            Self::InvalidPayload(_) => "event-invalid-payload",
            Self::DuplicateId(_) => "event-duplicate-id",
            Self::DuplicateSeq(_) => "event-duplicate-seq",
            Self::DuplicateKind(_) => "event-duplicate-kind",
            Self::NotATestMass(_) => "event-not-a-test-mass",
            Self::OutOfBounds { .. } => "event-out-of-bounds",
            Self::Model(e) => e.message_key(),
        }
    }

    /// Arguments du message : `kind`, `version`, `reason`, `event`, `seq`, `object` selon la variante ; ceux du modèle
    /// pour `Model`.
    pub fn message_args(&self) -> Vec<(String, String)> {
        let arg = |k: &str, v: String| (k.to_string(), v);
        match self {
            Self::UnknownKind(k) | Self::DuplicateKind(k) => vec![arg("kind", k.0.clone())],
            Self::UnsupportedVersion { kind, version } => {
                vec![
                    arg("kind", kind.0.clone()),
                    arg("version", version.to_string()),
                ]
            }
            Self::InvalidPayload(reason) => vec![arg("reason", reason.clone())],
            Self::DuplicateId(id) => vec![arg("event", id.0.to_string())],
            Self::DuplicateSeq(seq) => vec![arg("seq", seq.to_string())],
            Self::NotATestMass(id) => vec![arg("object", id.0.to_string())],
            Self::OutOfBounds { quantity, value } => {
                vec![
                    arg("quantity", quantity.clone()),
                    arg("value", format!("{value:e}")),
                ]
            }
            Self::Model(e) => e.message_args(),
        }
    }
}

impl From<ModelError> for EventError {
    fn from(e: ModelError) -> Self {
        Self::Model(e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_variant_has_a_key_and_arguments() {
        let kind = || EventKind("k".into());
        let errors = [
            EventError::UnknownKind(kind()),
            EventError::UnsupportedVersion {
                kind: kind(),
                version: 3,
            },
            EventError::InvalidPayload("r".into()),
            EventError::DuplicateId(EventId(1)),
            EventError::DuplicateSeq(2),
            EventError::DuplicateKind(kind()),
            EventError::NotATestMass(ObjectId(4)),
            EventError::OutOfBounds {
                quantity: "mass".into(),
                value: 0.0,
            },
            EventError::Model(ModelError::UnknownObject(ObjectId(5))),
        ];
        let mut keys = Vec::new();
        for e in &errors {
            assert!(!e.message_args().is_empty(), "{e:?}");
            keys.push(e.message_key());
        }
        assert!(keys[..8].iter().all(|k| k.starts_with("event-")));
        assert_eq!(keys[8], "model-unknown-object");
        let mut unique = keys.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), keys.len());
    }
}
