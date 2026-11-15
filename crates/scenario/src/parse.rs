//! Lecture et analyse d'un scénario non fiable (lot P8a, ADR-0014 point 2, plan P8 § 2.4).

use std::fs::File;
use std::io::Read;
use std::path::Path;

use pandora_events::Registries;
use serde_json::Value;

use crate::error::ImportError;
use crate::events_check::check_events;
use crate::format::{CURRENT_VERSION, ImportLimits, ImportWarning, MAX_BYTES, Scenario};
use crate::migrate::migrate;
use crate::validate::{check_generators, check_limits, check_numbers, read_header, syntax};

/// Lit au plus `MAX_BYTES + 1` octets (`take`) : un fichier plus gros est refusé sans être lu en entier.
pub fn read_file(
    path: &Path,
    reg: &Registries,
    lim: &ImportLimits<'_>,
) -> Result<(Scenario, Vec<ImportWarning>), ImportError> {
    let io = |e: std::io::Error| ImportError::Io(format!("{} : {e}", path.display()));
    let file = File::open(path).map_err(io)?;
    let mut bytes = Vec::new();
    file.take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(io)?;
    parse(&bytes, reg, lim)
}

/// Lecture typée : directe pour la version courante, sinon par `Value` puis migrations (étape 3).
fn read_typed(bytes: &[u8], version: u32) -> Result<Scenario, ImportError> {
    if version == CURRENT_VERSION {
        return serde_json::from_slice(bytes).map_err(|e| syntax(&e));
    }
    let doc: Value = serde_json::from_slice(bytes).map_err(|e| syntax(&e))?;
    serde_json::from_value(migrate(doc, version)?).map_err(|e| syntax(&e))
}

/// `bytes.len() > MAX_BYTES` : `TooLarge`. Ordre des contrôles : plan P8 § 2.4. Appelle `EventType::validate` pour
/// chaque événement. Les événements migrés sont rendus dans le scénario, en schéma courant.
pub fn parse(
    bytes: &[u8],
    reg: &Registries,
    lim: &ImportLimits<'_>,
) -> Result<(Scenario, Vec<ImportWarning>), ImportError> {
    if bytes.len() as u64 > MAX_BYTES {
        return Err(ImportError::TooLarge);
    }
    let version = read_header(bytes)?;
    let mut scenario = read_typed(bytes, version)?;
    check_limits(&scenario)?;
    check_numbers(&scenario, lim)?;
    check_events(&mut scenario, reg, lim)?;
    let warnings = check_generators(&scenario, lim)?;
    Ok((scenario, warnings))
}
