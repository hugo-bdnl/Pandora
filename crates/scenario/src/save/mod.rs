//! Conteneur de la partie instantanée (ADR-0027, A-41, EF-31b). **Squelette du lot U4w** : les types publics et les
//! signatures sont posés pour que `world` et `ui` s'y appuient ; aucune logique d'encodage n'existe encore. Les
//! fonctions rendent [`SaveError::Invalid`] (pas de `unimplemented!`). U4i les remplace et complète
//! [`SaveHeader`] (origine, régions, magasin, journal, compteurs, sections : ADR-0027 point 2).
//!
//! Les textes des erreurs sont dans `i18n/locales/{fr,en}/errors-save.ftl`, les clés dans `i18n/src/keys/save.rs`.

use std::fmt;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::format::{Settings, ViewState};

pub const SAVE_FORMAT_ID: &str = "pandora-save";
pub const SAVE_VERSION: u32 = 1;
/// Taille maximale d'un fichier de partie : 32 x 10^6 octets (ADR-0027 points 7 et 8), et non les 5 Mo d'EF-32.
pub const MAX_SAVE_BYTES: u64 = 32_000_000;
/// Taille maximale de l'en-tête JSON : 16 x 10^6 octets.
pub const MAX_SAVE_HEADER_BYTES: u64 = 16_000_000;

/// En-tête d'une partie (squelette : voir le commentaire du module).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaveHeader {
    /// Vaut [`SAVE_FORMAT_ID`].
    pub format: String,
    /// Vaut [`SAVE_VERSION`] à l'écriture.
    pub version: u32,
    pub app_version: String,
    /// Commit du build ; `""` = fichier non lié à un build (partie de démo).
    pub build_id: String,
    /// Instant de l'état, s TDB.
    pub present_tdb_s: f64,
    pub settings: Settings,
    pub view: Option<ViewState>,
}

/// Une partie lue ou à écrire : l'en-tête et les sections binaires, dans l'ordre de l'en-tête.
#[derive(Debug, Clone, PartialEq)]
pub struct SaveFile {
    pub header: SaveHeader,
    pub sections: Vec<Vec<u8>>,
}

/// Refus de lecture ou d'écriture d'une partie. Chaque erreur porte une clé i18n `save-*` (EF-33).
#[derive(Debug, Clone, PartialEq)]
pub enum SaveError {
    Io(String),
    TooLarge,
    Signature,
    VersionUnsupported(u32),
    /// Une migration ne peut pas produire un état exact (ADR-0027 point 7) ; l'argument est la version lue.
    StateObsolete(u32),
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
            Self::Signature => Vec::new(),
            Self::VersionUnsupported(v) => {
                vec![arg("version", v), arg("current", SAVE_VERSION)]
            }
            Self::StateObsolete(v) => vec![arg("version", v)],
            Self::Section { what } => vec![arg("what", what)],
        }
    }
}

fn not_yet(what: &str) -> SaveError {
    SaveError::Invalid(format!(
        "{what}: le conteneur de partie n'est pas encore écrit (U4i)"
    ))
}

/// Lit et valide un fichier de partie. Squelette : refuse toujours.
pub fn read_save(_path: &Path) -> Result<SaveFile, SaveError> {
    Err(not_yet("read_save"))
}

/// Analyse les octets d'un fichier de partie. Squelette : refuse toujours.
pub fn parse_save(_bytes: &[u8]) -> Result<SaveFile, SaveError> {
    Err(not_yet("parse_save"))
}

/// Écrit une partie de manière atomique (fichier temporaire, puis renommage). Squelette : refuse toujours, sans rien
/// écrire.
pub fn write_save(_path: &Path, _file: &SaveFile) -> Result<(), SaveError> {
    Err(not_yet("write_save"))
}
