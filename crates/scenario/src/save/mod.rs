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
/// Version du conteneur : 2 en E1.2 (lunes, ADR-0029 point 6 ; ADR-0027 amendement D108), 1 en E1.1. La version 1 est refusée
/// par [`SaveError::PreMoons`] (aucune migration) ; la section `nbody-ias15` est en version 2 (champ zonal, rangs des
/// membres, primaire de Roche typé : lot 1g).
pub const SAVE_VERSION: u32 = 2;
/// Dernière version du conteneur d'E1.1 : refusée comme « antérieure aux lunes » (D108).
pub const SAVE_VERSION_E11: u32 = 1;
/// Taille maximale d'un fichier de partie : 32 x 10^6 octets (ADR-0027 points 7 et 8), et non les 5 Mo d'EF-32.
pub const MAX_SAVE_BYTES: u64 = 32_000_000;
/// Taille maximale de l'en-tête JSON : 16 x 10^6 octets.
pub const MAX_SAVE_HEADER_BYTES: u64 = 16_000_000;

/// Nombre maximal d'événements au journal complet d'une partie (utilisateur et simulation traités) et de statuts.
/// Dérivé de la limite d'en-tête : un événement sérialisé pèse au moins 94 octets (`{"id":0,"seq":0,"epoch_tdb_s":0.0,
/// "kind":"","schema_version":1,"origin":"User","payload":null}` = 93 octets, plus la virgule), donc l'en-tête de
/// 16 x 10^6 octets n'en porte pas plus de 16 000 000 / 94 = 170 212, arrondi à 170 000. Les événements de l'utilisateur
/// restent bornés par `MAX_EVENTS` (10 000), comme l'export en scénario ; seuls ceux de simulation (impacts) vont au-delà.
pub const MAX_SAVE_EVENTS: usize = 170_000;

/// Nombre maximal d'objets au magasin d'une partie, et donc de créations : l'en-tête de 16 Mo ne porte pas davantage
/// (un objet pèse environ 300 octets en JSON, ADR-0027 contexte), et le pire cas d'ADR-0027 point 8 (10 000 masses-tests
/// et 10 000 objets créés) en occupe 40 %.
pub const MAX_SAVE_OBJECTS: usize = 50_000;

/// Une partie lue ou à écrire : l'en-tête et les sections binaires, dans l'ordre de l'en-tête.
#[derive(Debug, Clone, PartialEq)]
pub struct SaveFile {
    pub header: SaveHeader,
    pub sections: Vec<Vec<u8>>,
}
