//! Scène et état : `load_scene(path)`, format `r1-massive.json` (spec 002 § 2.2).

use std::collections::HashSet;
use std::fmt;
use std::path::Path;

use serde::Deserialize;

/// Erreur de la bibliothèque de simulation.
#[derive(Debug)]
pub enum SimError {
    /// Fichier illisible.
    Io(String),
    /// Contenu invalide.
    Invalid(String),
    /// Échec numérique de l'intégration (état non fini, pas rejeté trop souvent).
    Integration(String),
}

impl fmt::Display for SimError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(m) => write!(f, "erreur d'E/S : {m}"),
            Self::Invalid(m) => write!(f, "scène invalide : {m}"),
            Self::Integration(m) => write!(f, "échec de l'intégration : {m}"),
        }
    }
}

impl std::error::Error for SimError {}

/// Corps de la scène (unités SI).
#[derive(Debug, Clone, PartialEq)]
pub struct BodyState {
    pub id: String,
    pub name: String,
    pub gm_m3_per_s2: f64,
    pub radius_m: f64,
    pub position_m: [f64; 3],
    pub velocity_m_per_s: [f64; 3],
}

/// Scène chargée depuis un fichier JSON.
#[derive(Debug, Clone, PartialEq)]
pub struct Scene {
    pub format_version: u32,
    pub name: String,
    pub epoch_tdb_s: f64,
    pub primary_index: usize,
    pub bodies: Vec<BodyState>,
}

/// État complet à un instant TDB.
///
/// Écart à la spec § 4.1 (signalé) : `primary_index` (corps portant le terme 1PN) fait partie de l'état fourni à
/// `Ias15::reset`, sans quoi `reset(initial)` ne pourrait pas le connaître.
#[derive(Debug, Clone, PartialEq)]
pub struct State {
    pub t_tdb_s: f64,
    pub primary_index: usize,
    pub bodies: Vec<BodyState>,
}

impl Scene {
    /// État initial de la scène (à `epoch_tdb_s`).
    pub fn initial_state(&self) -> State {
        State {
            t_tdb_s: self.epoch_tdb_s,
            primary_index: self.primary_index,
            bodies: self.bodies.clone(),
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FileBody {
    id: String,
    name: String,
    gm_m3_per_s2: f64,
    radius_m: f64,
    position_m: [f64; 3],
    velocity_m_per_s: [f64; 3],
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FileScene {
    format_version: u32,
    name: String,
    epoch_tdb_s: f64,
    primary_index: usize,
    bodies: Vec<FileBody>,
}

/// Version de format acceptée.
const SUPPORTED_FORMAT_VERSION: u32 = 1;

/// Charge et valide une scène (entrée externe : tout est vérifié).
///
/// # Errors
/// Fichier illisible, JSON invalide, version inconnue, aucun corps, indice du primaire hors plage, identifiants
/// dupliqués, valeur non finie, GM négatif.
pub fn load_scene(path: &Path) -> Result<Scene, SimError> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| SimError::Io(format!("lecture de `{}` : {e}", path.display())))?;
    parse_scene(&text)
}

/// Analyse et valide une scène depuis son texte JSON.
pub fn parse_scene(text: &str) -> Result<Scene, SimError> {
    let file: FileScene =
        serde_json::from_str(text).map_err(|e| SimError::Invalid(format!("JSON : {e}")))?;
    if file.format_version != SUPPORTED_FORMAT_VERSION {
        return Err(SimError::Invalid(format!(
            "formatVersion {} non supporté (attendu {SUPPORTED_FORMAT_VERSION})",
            file.format_version
        )));
    }
    if file.bodies.is_empty() {
        return Err(SimError::Invalid("aucun corps".into()));
    }
    if file.primary_index >= file.bodies.len() {
        return Err(SimError::Invalid(format!(
            "primaryIndex {} hors plage (0..{})",
            file.primary_index,
            file.bodies.len()
        )));
    }
    if !file.epoch_tdb_s.is_finite() {
        return Err(SimError::Invalid("epochTdbS non fini".into()));
    }
    let mut ids = HashSet::new();
    let mut bodies = Vec::with_capacity(file.bodies.len());
    for b in file.bodies {
        let finite = b
            .position_m
            .iter()
            .chain(&b.velocity_m_per_s)
            .all(|v| v.is_finite());
        if !finite || !b.radius_m.is_finite() || !b.gm_m3_per_s2.is_finite() {
            return Err(SimError::Invalid(format!(
                "corps `{}` : valeur non finie",
                b.id
            )));
        }
        if b.gm_m3_per_s2 < 0.0 {
            return Err(SimError::Invalid(format!("corps `{}` : GM négatif", b.id)));
        }
        if !ids.insert(b.id.clone()) {
            return Err(SimError::Invalid(format!(
                "identifiant `{}` dupliqué",
                b.id
            )));
        }
        bodies.push(BodyState {
            id: b.id,
            name: b.name,
            gm_m3_per_s2: b.gm_m3_per_s2,
            radius_m: b.radius_m,
            position_m: b.position_m,
            velocity_m_per_s: b.velocity_m_per_s,
        });
    }
    Ok(Scene {
        format_version: file.format_version,
        name: file.name,
        epoch_tdb_s: file.epoch_tdb_s,
        primary_index: file.primary_index,
        bodies,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(id: &str, gm: &str) -> String {
        format!(
            r#"{{"id":"{id}","name":"{id}","gmM3PerS2":{gm},"radiusM":1.0,"positionM":[1,2,3],"velocityMPerS":[0,0,1.5]}}"#
        )
    }

    fn scene_text(version: u32, primary: usize, bodies: &[String]) -> String {
        format!(
            r#"{{"formatVersion":{version},"name":"t","epochTdbS":100.5,"primaryIndex":{primary},"seed":7,"bodies":[{}]}}"#,
            bodies.join(",")
        )
    }

    #[test]
    fn valid_scene_is_parsed_and_unknown_fields_ignored() {
        let text = scene_text(1, 1, &[body("a", "132712440041279470000"), body("b", "0")]);
        let scene = parse_scene(&text).expect("scène valide");
        assert_eq!(scene.bodies.len(), 2);
        assert_eq!(scene.bodies[0].gm_m3_per_s2, 132_712_440_041_279_470_000.0);
        assert_eq!(scene.primary_index, 1);
        assert_eq!(scene.initial_state().t_tdb_s, 100.5);
    }

    #[test]
    fn invalid_scenes_are_refused() {
        let ok = [body("a", "1"), body("b", "2")];
        assert!(parse_scene(&scene_text(2, 0, &ok)).is_err(), "version");
        assert!(parse_scene(&scene_text(1, 2, &ok)).is_err(), "primaire");
        assert!(parse_scene(&scene_text(1, 0, &[])).is_err(), "vide");
        assert!(
            parse_scene(&scene_text(1, 0, &[body("a", "-1")])).is_err(),
            "GM négatif"
        );
        assert!(
            parse_scene(&scene_text(1, 0, &[body("a", "1"), body("a", "2")])).is_err(),
            "doublon"
        );
        assert!(parse_scene("{").is_err(), "JSON");
        assert!(
            parse_scene(&scene_text(1, 0, &[body("a", "1e999")])).is_err(),
            "inf"
        );
    }

    #[test]
    fn missing_file_is_an_io_error() {
        let err = load_scene(Path::new("/chemin/inexistant/scene.json")).expect_err("absent");
        assert!(matches!(err, SimError::Io(_)));
    }
}
