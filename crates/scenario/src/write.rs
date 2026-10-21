//! Écriture atomique d'un scénario (lot P8).
#![expect(unused_variables)]

use std::path::Path;

use crate::error::ExportError;
use crate::format::Scenario;

/// Fichier temporaire puis renommage.
pub fn write_file(path: &Path, s: &Scenario) -> Result<(), ExportError> {
    unimplemented!("lot P8")
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
