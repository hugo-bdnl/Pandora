//! Conteneur de la partie instantanée (ADR-0027, A-41, EF-31b, lot U4i) : fichier `*.pandora-save`.
//!
//! - [`container`] : signature, version, en-tête JSON strict, sections binaires avec SHA-256, bornes
//!   [`MAX_SAVE_BYTES`] et [`MAX_SAVE_HEADER_BYTES`], lecture bornée, écriture atomique ;
//! - [`header`] : [`SaveHeader`] et ses parties (ADR-0027 point 2) ;
//! - [`check`] : contrôles de cohérence communs à la lecture et à l'écriture ;
//! - [`error`] : [`SaveError`], une clé `save-*` par refus.
//!
//! Ce crate transporte des octets : le contenu des sections est encodé et décodé par le crate qui possède chaque type
//! (`sim`, `world`). Les textes des erreurs sont dans `i18n/locales/{fr,en}/errors-save.ftl`.

mod check;
mod container;
mod error;
mod header;

pub use check::check_known_codecs;
pub use container::{parse_save, read_save, to_bytes, write_save};
pub use error::SaveError;
pub use header::{
    SaveCreation, SaveEventKey, SaveEventStatus, SaveHeader, SaveOrigin, SaveSection, SaveStatus,
};

pub const SAVE_FORMAT_ID: &str = "pandora-save";
pub const SAVE_VERSION: u32 = 1;
/// Taille maximale d'un fichier de partie : 32 x 10^6 octets (ADR-0027 points 7 et 8), et non les 5 Mo d'EF-32.
pub const MAX_SAVE_BYTES: u64 = 32_000_000;
/// Taille maximale de l'en-tête JSON : 16 x 10^6 octets.
pub const MAX_SAVE_HEADER_BYTES: u64 = 16_000_000;

/// Une partie lue ou à écrire : l'en-tête et les sections binaires, dans l'ordre de l'en-tête.
#[derive(Debug, Clone, PartialEq)]
pub struct SaveFile {
    pub header: SaveHeader,
    pub sections: Vec<Vec<u8>>,
}
