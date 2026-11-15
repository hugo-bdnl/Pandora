//! Conteneur binaire d'une partie (ADR-0027 point 1) : signature, version, longueur de l'en-tête, en-tête JSON,
//! sections. Lecture bornée et écriture atomique.
//!
//! ```text
//! offset 0   8 octets   "PNDRSAVE"
//! offset 8   u32 LE     version du conteneur
//! offset 12  u32 LE     longueur H de l'en-tête
//! offset 16  H octets   en-tête JSON UTF-8 (SaveHeader, compact)
//! offset 16+H           sections, dans l'ordre de l'en-tête, sans trou ni octet de reste
//! ```

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use super::check::{check_header, check_version};
use super::{MAX_SAVE_BYTES, MAX_SAVE_HEADER_BYTES, SAVE_VERSION, SaveError, SaveFile, SaveHeader};

/// Signature d'un fichier de partie.
const SIGNATURE: &[u8; 8] = b"PNDRSAVE";
/// Signature, version du conteneur et longueur de l'en-tête.
const PREFIX_LEN: usize = 16;

fn u32_at(bytes: &[u8], at: usize) -> Result<u32, SaveError> {
    bytes
        .get(at..at + 4)
        .and_then(|b| <[u8; 4]>::try_from(b).ok())
        .map(u32::from_le_bytes)
        .ok_or_else(|| SaveError::Invalid("fichier tronqué : en-tête fixe incomplet".into()))
}

/// Découpe `rest` selon `header.sections` : somme des longueurs exacte, puis SHA-256 de chaque section.
fn split_sections(header: &SaveHeader, rest: &[u8]) -> Result<Vec<Vec<u8>>, SaveError> {
    let length = SaveError::Section { what: "length" };
    let total = header
        .sections
        .iter()
        .try_fold(0_u64, |sum, s| sum.checked_add(s.len))
        .ok_or_else(|| length.clone())?;
    if total != rest.len() as u64 {
        return Err(length);
    }
    let mut sections = Vec::with_capacity(header.sections.len());
    let mut at = 0_usize;
    for s in &header.sections {
        let len = usize::try_from(s.len).map_err(|_| length.clone())?;
        let bytes = &rest[at..at + len];
        if Sha256::digest(bytes).as_slice() != s.sha256 {
            return Err(SaveError::Section { what: "digest" });
        }
        sections.push(bytes.to_vec());
        at += len;
    }
    Ok(sections)
}

/// Analyse les octets d'un fichier de partie. Ordre des contrôles : taille, signature, version du conteneur, longueur
/// de l'en-tête, `serde` strict, cohérence de l'en-tête, sections (longueurs, SHA-256).
///
/// # Errors
/// Toute violation : `TooLarge`, `Signature`, `VersionUnsupported`, `StateObsolete`, `Syntax`, `Invalid`, `Section`.
pub fn parse_save(bytes: &[u8]) -> Result<SaveFile, SaveError> {
    if bytes.len() as u64 > MAX_SAVE_BYTES {
        return Err(SaveError::TooLarge);
    }
    if bytes.get(..SIGNATURE.len()) != Some(SIGNATURE.as_slice()) {
        return Err(SaveError::Signature);
    }
    check_version(u32_at(bytes, 8)?)?;
    let header_len = u64::from(u32_at(bytes, 12)?);
    if header_len > MAX_SAVE_HEADER_BYTES {
        return Err(SaveError::TooLarge);
    }
    let body = &bytes[PREFIX_LEN..];
    let header_len = usize::try_from(header_len)
        .ok()
        .filter(|n| *n <= body.len())
        .ok_or_else(|| SaveError::Invalid("fichier tronqué : en-tête incomplet".into()))?;
    let (json, rest) = body.split_at(header_len);
    let header: SaveHeader =
        serde_json::from_slice(json).map_err(|e| SaveError::Syntax(e.to_string()))?;
    check_version(header.version)?;
    if header.version != u32_at(bytes, 8)? {
        return Err(SaveError::Invalid(
            "version de l'en-tête différente de celle du conteneur".into(),
        ));
    }
    check_header(&header)?;
    let sections = split_sections(&header, rest)?;
    Ok(SaveFile { header, sections })
}

/// Lit au plus `MAX_SAVE_BYTES + 1` octets (`take`) : un fichier plus gros est refusé sans être lu en entier.
///
/// # Errors
/// `Io`, puis celles de [`parse_save`].
pub fn read_save(path: &Path) -> Result<SaveFile, SaveError> {
    let io = |e: std::io::Error| SaveError::Io(format!("{} : {e}", path.display()));
    let file = File::open(path).map_err(io)?;
    let mut bytes = Vec::new();
    file.take(MAX_SAVE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(io)?;
    parse_save(&bytes)
}

/// Les sections de `file` sont celles que décrit son en-tête : même nombre, longueurs et SHA-256 égaux.
fn check_sections_match(file: &SaveFile) -> Result<(), SaveError> {
    let described = &file.header.sections;
    if described.len() != file.sections.len() {
        return Err(SaveError::Section { what: "length" });
    }
    for (entry, bytes) in described.iter().zip(&file.sections) {
        if entry.len != bytes.len() as u64 {
            return Err(SaveError::Section { what: "length" });
        }
        if Sha256::digest(bytes).as_slice() != entry.sha256 {
            return Err(SaveError::Section { what: "digest" });
        }
    }
    Ok(())
}

/// Les octets du fichier : mêmes entrées, mêmes octets. Contrôle l'en-tête (nombres finis, cohérence), la
/// correspondance des sections avec leur description et les bornes de taille.
///
/// # Errors
/// `Invalid` (nombre non fini, incohérence), `Section`, `TooLarge`, `Syntax` (sérialisation).
pub fn to_bytes(file: &SaveFile) -> Result<Vec<u8>, SaveError> {
    if file.header.version != SAVE_VERSION {
        return Err(SaveError::VersionUnsupported(file.header.version));
    }
    check_header(&file.header)?;
    check_sections_match(file)?;
    let json = serde_json::to_vec(&file.header).map_err(|e| SaveError::Syntax(e.to_string()))?;
    let header_len = u32::try_from(json.len())
        .ok()
        .filter(|n| u64::from(*n) <= MAX_SAVE_HEADER_BYTES)
        .ok_or(SaveError::TooLarge)?;
    let payload: usize = file.sections.iter().map(Vec::len).sum();
    let total = PREFIX_LEN + json.len() + payload;
    if total as u64 > MAX_SAVE_BYTES {
        return Err(SaveError::TooLarge);
    }
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(SIGNATURE);
    out.extend_from_slice(&SAVE_VERSION.to_le_bytes());
    out.extend_from_slice(&header_len.to_le_bytes());
    out.extend_from_slice(&json);
    for section in &file.sections {
        out.extend_from_slice(section);
    }
    Ok(out)
}

/// `<fichier>.<pid>.tmp` dans le dossier de la cible (même volume : le renommage est atomique).
fn temp_path(path: &Path) -> Result<PathBuf, SaveError> {
    let name = path
        .file_name()
        .ok_or_else(|| SaveError::Io(format!("{} : nom de fichier absent", path.display())))?;
    Ok(path.with_file_name(format!(
        "{}.{}.tmp",
        name.to_string_lossy(),
        std::process::id()
    )))
}

fn write_temp(tmp: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut file = File::create(tmp)?;
    file.write_all(bytes)?;
    file.sync_all()
}

/// Écrit une partie de manière atomique : fichier temporaire du même dossier, `sync_all`, renommage. En cas d'échec, le
/// fichier temporaire est retiré et la cible reste intacte. Rien n'est écrit si [`to_bytes`] refuse.
///
/// # Errors
/// Celles de [`to_bytes`], puis `Io`.
pub fn write_save(path: &Path, file: &SaveFile) -> Result<(), SaveError> {
    let bytes = to_bytes(file)?;
    let tmp = temp_path(path)?;
    let result = write_temp(&tmp, &bytes).and_then(|()| fs::rename(&tmp, path));
    if let Err(e) = result {
        // Le fichier temporaire peut ne pas exister (création refusée) : l'échec du retrait n'est pas une erreur.
        let _ = fs::remove_file(&tmp);
        return Err(SaveError::Io(format!("{} : {e}", path.display())));
    }
    Ok(())
}
