//! Racine des données, ensemble chargé et validé (lot P2). Règle de résolution : § 5 de `workspace-e1.1.md`.

use std::path::{Path, PathBuf};

use pandora_model::{FileDigest, SourceTable};
use serde::de::DeserializeOwned;
use sha2::{Digest, Sha256};

use crate::bodies::{self, BodyRecord};
use crate::error::DataError;
use crate::sources;
use crate::stars::StarCatalog;

/// Fichier dont la présence désigne une racine de données (même marqueur que `app::paths::ROOT_MARKER`).
pub const ROOT_MARKER: &str = "data/sources.json";
/// Nombre maximal d'ancêtres examinés au-dessus du dossier de l'exécutable.
pub const MAX_ANCESTORS: usize = 4;

/// Dossier contenant `data/` et `assets/`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataRoot {
    dir: PathBuf,
}

fn is_root(dir: &Path) -> bool {
    dir.join(ROOT_MARKER).is_file()
}

/// Règle du § 5 : `explicit` (`--root`) s'il contient `data/sources.json` ; sinon le dossier de l'exécutable puis ses
/// ancêtres (4 niveaux au plus). Aucune écriture, aucun réseau.
pub fn locate_root(explicit: Option<&Path>, exe_dir: &Path) -> Result<DataRoot, DataError> {
    let found = match explicit {
        Some(dir) => is_root(dir).then(|| dir.to_path_buf()),
        None => exe_dir
            .ancestors()
            .take(MAX_ANCESTORS + 1)
            .find(|dir| is_root(dir))
            .map(Path::to_path_buf),
    };
    found
        .map(|dir| DataRoot { dir })
        .ok_or(DataError::RootNotFound)
}

impl DataRoot {
    /// Dossier racine.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Lit un fichier de `data/` (chemin relatif à la racine, séparateur `/`) et calcule son empreinte SHA-256.
    pub(crate) fn read(&self, rel: &str) -> Result<(Vec<u8>, FileDigest), DataError> {
        let bytes = std::fs::read(self.dir.join(rel)).map_err(|e| DataError::Io {
            path: rel.to_owned(),
            message: e.to_string(),
        })?;
        let sha256: [u8; 32] = Sha256::digest(&bytes).into();
        let digest = FileDigest {
            path: rel.to_owned(),
            sha256,
        };
        Ok((bytes, digest))
    }
}

/// JSON typé ; toute erreur de syntaxe ou de schéma est une `DataError::Schema` qui nomme le fichier.
pub(crate) fn parse_json<T: DeserializeOwned>(rel: &str, bytes: &[u8]) -> Result<T, DataError> {
    serde_json::from_slice(bytes).map_err(|e| DataError::schema(rel, e.to_string()))
}

pub struct DataSet {
    pub sources: SourceTable,
    pub bodies: Vec<BodyRecord>,
    pub stars: StarCatalog,
    pub digests: Vec<FileDigest>,
}

/// Charge et valide la table des sources et les 14 corps (ENF-12 : sources non vides, chaque grandeur cite une source
/// de la table). Le catalogue d'étoiles est celui du lot R3 (vide tant qu'il n'est pas livré). Les éphémérides sont
/// chargées à la demande par `initial_conditions`.
pub fn load(root: &DataRoot) -> Result<DataSet, DataError> {
    let (sources, sources_digest) = sources::load_sources(root)?;
    let (bodies, bodies_digest) = bodies::load_bodies(root, &sources)?;
    Ok(DataSet {
        sources,
        bodies,
        stars: StarCatalog::default(),
        digests: vec![sources_digest, bodies_digest],
    })
}

#[cfg(test)]
pub(crate) mod test_support {
    use super::*;

    /// Racine temporaire contenant les fichiers donnés (chemin relatif, texte) ; `data/sources.json` est le marqueur.
    pub fn root_with(name: &str, files: &[(&str, &str)]) -> DataRoot {
        let dir = std::env::temp_dir().join(format!("pandora-data-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("data")).expect("dossier temporaire");
        for (rel, text) in files {
            let path = dir.join(rel);
            std::fs::create_dir_all(path.parent().expect("parent")).expect("sous-dossier");
            std::fs::write(path, text).expect("fichier");
        }
        DataRoot { dir }
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::root_with;
    use super::*;

    #[test]
    fn explicit_root_must_hold_the_marker() {
        let root = root_with("loc-a", &[(ROOT_MARKER, "[]")]);
        assert_eq!(
            locate_root(Some(root.dir()), Path::new("nowhere")).unwrap(),
            root
        );
        let bare = std::env::temp_dir().join(format!("pandora-data-bare-{}", std::process::id()));
        std::fs::create_dir_all(&bare).unwrap();
        assert_eq!(
            locate_root(Some(&bare), root.dir()),
            Err(DataError::RootNotFound)
        );
    }

    #[test]
    fn exe_dir_and_four_ancestors_are_searched_not_five() {
        let root = root_with("loc-b", &[(ROOT_MARKER, "[]")]);
        let deep4 = root.dir().join("a/b/c/d");
        let deep5 = root.dir().join("a/b/c/d/e");
        assert_eq!(locate_root(None, root.dir()).unwrap(), root);
        assert_eq!(locate_root(None, &deep4).unwrap(), root);
        assert_eq!(locate_root(None, &deep5), Err(DataError::RootNotFound));
    }

    #[test]
    fn a_missing_file_is_an_io_error_naming_it() {
        let root = root_with("loc-c", &[(ROOT_MARKER, "[]")]);
        match root.read("data/absent.json") {
            Err(DataError::Io { path, .. }) => assert_eq!(path, "data/absent.json"),
            other => panic!("{other:?}"),
        }
    }
}
