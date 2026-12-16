//! Erreurs d'import / export (lot P8). Chaque erreur porte une clé i18n et ses arguments (EF-33) ; les textes sont
//! dans `i18n/locales/{fr,en}/errors-scenario.ftl`, les clés dans `i18n/src/keys/scenario.rs`.

use std::fmt;

use pandora_events::EventError;

use crate::format::MAX_BYTES;

#[derive(Debug, Clone, PartialEq)]
pub enum ImportError {
    TooLarge,
    Io(String),
    Syntax(String),
    UnknownFormat,
    UnsupportedVersion(u32),
    /// Fichier d'E1.1, antérieur aux lunes (D108, ADR-0014 amendement) : l'étape de migration « E1.1 vers E1.2 » refuse
    /// toujours ; l'argument est la version lue. Textes FR et EN : `scenario-pre-moons` et `save-pre-moons` de `i18n`.
    PreMoons(u32),
    Invalid(String),
    /// Identifiant en double : `event:<id>`, `seq:<n>` ou `object:<id>`.
    DuplicateId(String),
    /// `ObjectId` créé par un événement sous `FIRST_RUNTIME_OBJECT_ID` (collision avec les objets de `data/`).
    IdCollision(u64),
    EpochOutOfRange(f64),
    UnknownMessageKey(String),
    Event(EventError),
    /// Une borne de taille du format est dépassée (`what` : `events`, `data-digests`, `generators`, `regions`, `text`, ou, pour `max` = dernier
    /// identifiant permis, `event-id`, `event-seq`, `object-id` : `MAX_USER_IDENTIFIER`).
    LimitExceeded {
        what: &'static str,
        max: usize,
    },
    /// Nombre non fini ; l'argument nomme le champ. Défense sans chemin depuis des octets : le JSON n'a ni NaN ni
    /// Infinity et `serde_json` refuse `1e400` en `Syntax`.
    NonFinite(String),
    /// Le fichier contient un événement d'origine `Simulation` (ADR-0021 règle 8) ; l'argument est son `EventId`.
    SimulationEvent(u64),
    UnknownGenerator(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum ExportError {
    Io(String),
    NonFinite(String),
    TooLarge {
        bytes: u64,
    },
    /// Une borne du format est dépassée à l'écriture : les mêmes que `ImportError::LimitExceeded` (revue P8, m4), pour
    /// qu'un fichier écrit soit toujours relisible.
    LimitExceeded {
        what: &'static str,
        max: usize,
    },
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

fn arg(name: &str, value: impl ToString) -> (String, String) {
    (name.to_owned(), value.to_string())
}

impl ImportError {
    /// Clé i18n du message (`scenario-*`).
    pub fn message_key(&self) -> &'static str {
        match self {
            Self::TooLarge => "scenario-too-large",
            Self::Io(_) => "scenario-io",
            Self::Syntax(_) => "scenario-syntax",
            Self::UnknownFormat => "scenario-unknown-format",
            Self::PreMoons(_) => "scenario-pre-moons",
            Self::UnsupportedVersion(_) => "scenario-unsupported-version",
            Self::Invalid(_) => "scenario-invalid",
            Self::DuplicateId(_) => "scenario-duplicate-id",
            Self::IdCollision(_) => "scenario-id-collision",
            Self::EpochOutOfRange(_) => "scenario-epoch-out-of-range",
            Self::UnknownMessageKey(_) => "scenario-unknown-message-key",
            Self::Event(_) => "scenario-event-invalid",
            Self::LimitExceeded { .. } => "scenario-limit-exceeded",
            Self::NonFinite(_) => "scenario-non-finite",
            Self::SimulationEvent(_) => "scenario-simulation-event",
            Self::UnknownGenerator(_) => "scenario-unknown-generator",
        }
    }

    /// Arguments du message : `max_bytes` ; `detail` ; `version`, `current` ; `id` ; `t_tdb_s` ; `key` ; `cause`
    /// (clé de l'erreur d'événement) ; `what`, `max` ; `field` ; `generator`, selon la variante.
    pub fn message_args(&self) -> Vec<(String, String)> {
        match self {
            Self::TooLarge => vec![arg("max_bytes", MAX_BYTES)],
            Self::Io(d) | Self::Syntax(d) | Self::Invalid(d) => vec![arg("detail", d)],
            Self::UnknownFormat => Vec::new(),
            Self::UnsupportedVersion(v) => vec![
                arg("version", v),
                arg("current", crate::format::CURRENT_VERSION),
            ],
            Self::PreMoons(v) => vec![arg("version", v)],
            Self::DuplicateId(id) => vec![arg("id", id)],
            // Le plancher des identifiants d'exécution est connu de l'appelant (`ImportLimits`), pas de l'erreur.
            Self::IdCollision(id) | Self::SimulationEvent(id) => vec![arg("id", id)],
            Self::EpochOutOfRange(t) => vec![arg("t_tdb_s", t)],
            Self::UnknownMessageKey(k) => vec![arg("key", k)],
            Self::Event(e) => vec![arg("cause", e.message_key())],
            Self::LimitExceeded { what, max } => vec![arg("what", what), arg("max", max)],
            Self::NonFinite(field) => vec![arg("field", field)],
            Self::UnknownGenerator(g) => vec![arg("generator", g)],
        }
    }
}

impl ExportError {
    /// Clé i18n du message (`scenario-export-*`).
    pub fn message_key(&self) -> &'static str {
        match self {
            Self::Io(_) => "scenario-export-io",
            Self::NonFinite(_) => "scenario-export-non-finite",
            Self::TooLarge { .. } => "scenario-export-too-large",
            Self::LimitExceeded { .. } => "scenario-export-limit-exceeded",
        }
    }

    /// Arguments du message : `detail` ; `field` ; `bytes`, `max_bytes` ; `what`, `max`.
    pub fn message_args(&self) -> Vec<(String, String)> {
        match self {
            Self::Io(d) => vec![arg("detail", d)],
            Self::NonFinite(field) => vec![arg("field", field)],
            Self::TooLarge { bytes } => vec![arg("bytes", bytes), arg("max_bytes", MAX_BYTES)],
            Self::LimitExceeded { what, max } => vec![arg("what", what), arg("max", max)],
        }
    }
}

impl From<EventError> for ImportError {
    fn from(e: EventError) -> Self {
        Self::Event(e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_names_the_variant() {
        assert!(ImportError::TooLarge.to_string().contains("TooLarge"));
        assert!(
            ExportError::NonFinite("w".into())
                .to_string()
                .contains("NonFinite")
        );
    }

    #[test]
    fn size_arguments_come_from_the_format_constant() {
        assert_eq!(
            ImportError::TooLarge.message_args(),
            vec![("max_bytes".to_owned(), "5000000".to_owned())]
        );
    }
}
