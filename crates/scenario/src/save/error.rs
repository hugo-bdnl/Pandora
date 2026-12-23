//! Refus de lecture ou d'écriture d'une partie : une clé i18n `save-*` par variante (EF-33).
//! Les textes sont dans `i18n/locales/{fr,en}/errors-save.ftl`, les clés dans `i18n/src/keys/save.rs`.

use std::fmt;

use super::{MAX_SAVE_BYTES, SAVE_VERSION};

/// Refus de lecture ou d'écriture d'une partie. Chaque erreur porte une clé i18n `save-*` (EF-33).
#[derive(Debug, Clone, PartialEq)]
pub enum SaveError {
    Io(String),
    TooLarge,
    Signature,
    VersionUnsupported(u32),
    /// Une migration ne peut pas produire un état exact (ADR-0027 point 7) ; l'argument est la version lue.
    StateObsolete(u32),
    /// Fichier d'E1.1, antérieur aux lunes (D108, ADR-0027 amendement) : l'étape de migration « E1.1 vers E1.2 » refuse
    /// toujours ; l'argument est la version lue. Textes FR et EN : `scenario-pre-moons` et `save-pre-moons` de `i18n`.
    PreMoons(u32),
    /// Partie d'avant le correctif des masses des systèmes de lunes (lot 4b : version 2 du codec N-corps ou 1 du codec
    /// analytique) : jamais lue, à recréer. Texte FR et EN : `save-pre-barycentre-gm` de `i18n`.
    PreBarycentreGm,
    Syntax(String),
    Invalid(String),
    /// Section incohérente avec l'en-tête ; `what` : `length`, `digest` ou `codec`.
    Section {
        what: &'static str,
    },
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for SaveError {}

fn arg(name: &str, value: impl ToString) -> (String, String) {
    (name.to_owned(), value.to_string())
}

impl SaveError {
    /// Clé i18n du message (`save-*`).
    pub fn message_key(&self) -> &'static str {
        match self {
            Self::Io(_) => "save-io",
            Self::TooLarge => "save-too-large",
            Self::Signature => "save-signature",
            Self::VersionUnsupported(_) => "save-version-unsupported",
            Self::StateObsolete(_) => "save-state-obsolete",
            Self::PreMoons(_) => "save-pre-moons",
            Self::PreBarycentreGm => "save-pre-barycentre-gm",
            Self::Syntax(_) => "save-syntax",
            Self::Invalid(_) => "save-invalid",
            Self::Section { .. } => "save-section",
        }
    }

    /// Arguments du message : `detail` ; `max_bytes` ; `version`, `current` ; `version` ; `what`, selon la variante.
    pub fn message_args(&self) -> Vec<(String, String)> {
        match self {
            Self::Io(d) | Self::Syntax(d) | Self::Invalid(d) => vec![arg("detail", d)],
            Self::TooLarge => vec![arg("max_bytes", MAX_SAVE_BYTES)],
            Self::Signature | Self::PreBarycentreGm => Vec::new(),
            Self::VersionUnsupported(v) => {
                vec![arg("version", v), arg("current", SAVE_VERSION)]
            }
            Self::StateObsolete(v) | Self::PreMoons(v) => vec![arg("version", v)],
            Self::Section { what } => vec![arg("what", what)],
        }
    }
}
