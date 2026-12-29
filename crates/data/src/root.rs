//! Racine des données, ensemble chargé et validé (lot P2). Règle de résolution : § 5 de `workspace-e1.1.md`.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use pandora_model::{FileDigest, SourceTable};
use serde::de::DeserializeOwned;
use sha2::{Digest, Sha256};

use crate::bodies::{self, BodyRecord};
use crate::error::DataError;
use crate::solar_bodies::{self, SystemBarycentre};
use crate::sources;
use crate::stars::StarCatalog;
use crate::subsystem_bodies::{self, SubsystemBodies};
use crate::visitors::{self, VisitorSet};

/// Fichier dont la présence désigne une racine de données (même marqueur que `app::paths::ROOT_MARKER`).
pub const ROOT_MARKER: &str = "data/sources.json";
/// Plafond de taille d'un fichier de `data/` lu en mémoire. Les plus gros fichiers légitimes : `index.json` du jeu complet
/// (10 000 objets, ≈ 5 Mo) et un `.bin` annuel (≈ 1,2 Mo en moyenne, 3 Mo au plus avec fenêtres et bords) ; 32 Mio laissent
/// une marge de plus d'un ordre de grandeur sans permettre une allocation arbitraire.
pub const MAX_FILE_BYTES: u64 = 32 << 20;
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
    /// Refuse (`Io`) un fichier de plus de `MAX_FILE_BYTES` : la taille est lue avant le fichier.
    pub(crate) fn read(&self, rel: &str) -> Result<(Vec<u8>, FileDigest), DataError> {
        self.read_limited(rel, MAX_FILE_BYTES)
    }

    pub(crate) fn read_limited(
        &self,
        rel: &str,
        max_bytes: u64,
    ) -> Result<(Vec<u8>, FileDigest), DataError> {
        let io = |message: String| DataError::Io {
            path: rel.to_owned(),
            message,
        };
        let path = self.dir.join(rel);
        let len = std::fs::metadata(&path)
            .map_err(|e| io(e.to_string()))?
            .len();
        if len > max_bytes {
            return Err(io(format!(
                "{len} octets, plus que le plafond de {max_bytes} octets (fichier de données anormal)"
            )));
        }
        let bytes = std::fs::read(&path).map_err(|e| io(e.to_string()))?;
        let sha256: [u8; 32] = Sha256::digest(&bytes).into();
        let digest = FileDigest {
            path: rel.to_owned(),
            sha256,
        };
        Ok((bytes, digest))
    }
}

impl DataRoot {
    /// `Ok(true)` si le chemin existe, `Ok(false)` s'il est absent ; toute autre erreur d'accès (droits…) est une `Io`
    /// (ADR-0019 point 4 : seule l'absence déclenche le repli sur l'échantillon).
    pub(crate) fn exists(&self, rel: &str) -> Result<bool, DataError> {
        match std::fs::metadata(self.dir.join(rel)) {
            Ok(_) => Ok(true),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(DataError::Io {
                path: rel.to_owned(),
                message: e.to_string(),
            }),
        }
    }
}

/// JSON typé ; toute erreur de syntaxe ou de schéma est une `DataError::Schema` qui nomme le fichier.
pub(crate) fn parse_json<T: DeserializeOwned>(rel: &str, bytes: &[u8]) -> Result<T, DataError> {
    serde_json::from_slice(bytes).map_err(|e| DataError::schema(rel, e.to_string()))
}

pub struct DataSet {
    pub sources: SourceTable,
    /// Les 26 corps massifs d'E1.2, par `ObjectId` croissant (`bodies[0]` : le Soleil) : voir [`crate::solar_bodies`].
    /// Dans la scène d'E1.1 ([`load_e11_scene`]) : les 14 enregistrements de `bodies.json`.
    pub bodies: Vec<BodyRecord>,
    /// Les 6 barycentres de système (corps du global sans objet), dans l'ordre des planètes (Mars, Jupiter ... Pluton).
    /// Vide dans la scène d'E1.1.
    pub systems: Vec<SystemBarycentre>,
    /// `data/bodies/subsystems.json` complet : zonaux, formes, pôles, lunes repliées (lots 1b à 1d). `None` dans la scène
    /// d'E1.1, qui ne lit pas ce fichier.
    pub subsystems: Option<SubsystemBodies>,
    pub stars: StarCatalog,
    /// Visiteurs interstellaires réels ; `None` : absents du vrai ciel de ce jeu (voir [`DataSet::with_visitors`]).
    pub visitors: Option<Arc<VisitorSet>>,
    pub digests: Vec<FileDigest>,
}

impl DataSet {
    /// Le même jeu avec les visiteurs interstellaires réels (EF-38) : le produit les demande, les scènes d'avant
    /// E2.2a restent celles d'avant, au bit près. L'empreinte du fichier n'entre pas dans `digests` : une partie
    /// d'avant ce lot se charge sans avertissement ; un monde construit avec eux l'ajoute à ses propres empreintes.
    ///
    /// # Errors
    /// Fichier des visiteurs absent ou invalide.
    pub fn with_visitors(self, root: &DataRoot) -> Result<Self, DataError> {
        let visitors = Some(visitors::load_visitors(root, &self.sources)?);
        Ok(Self { visitors, ..self })
    }
}

/// Charge et valide la table des sources, les 14 corps d'E1.1 (`bodies.json`) et les données d'E1.2 (`subsystems.json`),
/// puis les fusionne en 26 corps et 6 barycentres de système (ENF-12 : sources non vides, chaque grandeur cite une source
/// de la table). Le catalogue d'étoiles est celui du lot R3 (vide tant qu'il n'est pas livré). Les éphémérides sont
/// chargées à la demande par `initial_conditions`.
pub fn load(root: &DataRoot) -> Result<DataSet, DataError> {
    let (sources, sources_digest) = sources::load_sources(root)?;
    let (legacy, bodies_digest) = bodies::load_bodies(root, &sources)?;
    let subsystems = subsystem_bodies::load_subsystem_bodies(root, &sources)?;
    let (bodies, systems) = solar_bodies::merge(legacy, &subsystems)?;
    let subsystems_digest = subsystems.digest.clone();
    Ok(DataSet {
        sources,
        bodies,
        systems,
        subsystems: Some(subsystems),
        stars: StarCatalog::default(),
        visitors: None,
        digests: vec![sources_digest, bodies_digest, subsystems_digest],
    })
}

/// **La scène d'E1.1** : les 14 enregistrements de `bodies.json` tels quels, les 6 systèmes au barycentre (`horizons_id` 4 à
/// 9, GM de DE440), sans planète au corps ni lune ; `initial_conditions` ne lit alors que `data/ephemeris/`. Cette scène
/// n'est pas celle du produit (E1.2, [`load`]) : elle garde les bancs de non-régression et les modèles de référence
/// d'E1.1 (REBOUND à 27 corps, empreintes figées, tables de `dt_max`) sur leurs données d'origine, sans les recalculer.
pub fn load_e11_scene(root: &DataRoot) -> Result<DataSet, DataError> {
    let (sources, sources_digest) = sources::load_sources(root)?;
    let (bodies, bodies_digest) = bodies::load_bodies(root, &sources)?;
    Ok(DataSet {
        sources,
        bodies,
        systems: Vec::new(),
        subsystems: None,
        stars: StarCatalog::default(),
        visitors: None,
        digests: vec![sources_digest, bodies_digest],
    })
}

#[cfg(test)]
pub(crate) mod test_support {
    use super::*;

    /// Racine temporaire contenant les fichiers donnés (chemin relatif, texte) ; `data/sources.json` est le marqueur.
    pub fn root_with(name: &str, files: &[(&str, &str)]) -> DataRoot {
        let bytes: Vec<(&str, &[u8])> = files.iter().map(|(r, t)| (*r, t.as_bytes())).collect();
        root_with_bytes(name, &bytes)
    }

    /// Comme `root_with`, pour des fichiers binaires.
    pub fn root_with_bytes(name: &str, files: &[(&str, &[u8])]) -> DataRoot {
        let dir = std::env::temp_dir().join(format!("pandora-data-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("data")).expect("dossier temporaire");
        for (rel, content) in files {
            let path = dir.join(rel);
            std::fs::create_dir_all(path.parent().expect("parent")).expect("sous-dossier");
            std::fs::write(path, content).expect("fichier");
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
    fn exists_tells_absent_from_present_without_reading() {
        let root = root_with("loc-d", &[(ROOT_MARKER, "[]")]);
        assert_eq!(root.exists(ROOT_MARKER), Ok(true));
        assert_eq!(root.exists("data/absent.json"), Ok(false));
        assert_eq!(root.exists("data"), Ok(true));
    }

    #[test]
    fn a_file_above_the_ceiling_is_refused_before_being_read() {
        let root = root_with(
            "loc-e",
            &[(ROOT_MARKER, "[]"), ("data/big.bin", "0123456789")],
        );
        assert!(root.read_limited("data/big.bin", 10).is_ok());
        match root.read_limited("data/big.bin", 9) {
            Err(DataError::Io { path, message }) => {
                assert_eq!(path, "data/big.bin");
                assert!(message.contains("plafond"), "{message}");
            }
            other => panic!("{other:?}"),
        }
        const { assert!(MAX_FILE_BYTES >= 8 << 20 && MAX_FILE_BYTES <= 64 << 20) };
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
