//! Lecture et analyse d'un scénario (lot P8).
#![expect(unused_variables)]

use std::path::Path;

use pandora_events::Registries;

use crate::error::ImportError;
use crate::format::{ImportLimits, ImportWarning, Scenario};

/// Lit au plus `MAX_BYTES + 1` octets (`take`).
pub fn read_file(
    path: &Path,
    reg: &Registries,
    lim: &ImportLimits<'_>,
) -> Result<(Scenario, Vec<ImportWarning>), ImportError> {
    unimplemented!("lot P8")
}

/// `bytes.len() > MAX_BYTES` : `TooLarge`. Appelle `EventType::validate` pour chaque événement.
pub fn parse(
    bytes: &[u8],
    reg: &Registries,
    lim: &ImportLimits<'_>,
) -> Result<(Scenario, Vec<ImportWarning>), ImportError> {
    unimplemented!("lot P8")
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
