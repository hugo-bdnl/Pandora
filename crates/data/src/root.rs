//! Racine des données, ensemble chargé et validé (lot P2). Règle de résolution : § 5 de `workspace-e1.1.md`.
#![expect(unused_variables)]

use std::path::{Path, PathBuf};

use pandora_model::{FileDigest, SourceTable};

use crate::bodies::BodyRecord;
use crate::error::DataError;
use crate::stars::StarCatalog;

/// Dossier contenant `data/` et `assets/`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataRoot {
    dir: PathBuf,
}

pub fn locate_root(explicit: Option<&Path>, exe_dir: &Path) -> Result<DataRoot, DataError> {
    unimplemented!("lot P2")
}

pub struct DataSet {
    pub sources: SourceTable,
    pub bodies: Vec<BodyRecord>,
    pub stars: StarCatalog,
    pub digests: Vec<FileDigest>,
}

/// Validé, sources non vides (ENF-12).
pub fn load(root: &DataRoot) -> Result<DataSet, DataError> {
    unimplemented!("lot P2")
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
