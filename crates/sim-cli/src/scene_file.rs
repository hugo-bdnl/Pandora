//! Lecture et validation d'une scène JSON (format `r1-massive.json`, spec 002 § 2.2) pour les sous-commandes.
//!
//! `sim` ne lit aucun fichier (la lecture appartient à `data`, ADR-0004) : le CLI valide ici sa propre entrée, à la
//! frontière du système. Une scène est une entrée externe, tout est vérifié. Convention de `sim` : le corps 0 est
//! l'étoile primaire (porteuse du terme 1PN) ; une scène dont `primaryIndex` n'est pas 0 est refusée plutôt que
//! silencieusement réordonnée (le hachage D7 dépend de l'ordre des corps).

use std::collections::BTreeSet;
use std::path::Path;

use pandora_sim::{BodyState, State};
use serde_json::Value;

/// Version de format acceptée.
const SUPPORTED_FORMAT_VERSION: u64 = 1;

/// Scène chargée : l'état initial et l'identité des corps (que `State` ne porte pas).
#[derive(Debug, Clone, PartialEq)]
pub struct SceneFile {
    pub name: String,
    pub ids: Vec<String>,
    pub state: State,
}

impl SceneFile {
    /// Le terme 1PN solaire est porté par le corps 0 : il exige un GM strictement positif (sinon NaN).
    ///
    /// # Errors
    /// Corps 0 sans GM > 0 (message pour l'utilisateur, à traiter comme une entrée invalide).
    pub fn require_massive_primary(&self) -> Result<(), String> {
        if self.state.bodies[0].gm_m3_per_s2 > 0.0 {
            Ok(())
        } else {
            Err(format!(
                "le corps 0 (`{}`) n'a pas de GM > 0 : le 1PN solaire est impossible (utiliser --pn off)",
                self.ids[0]
            ))
        }
    }
}

/// Charge une scène depuis un fichier.
///
/// # Errors
/// Fichier illisible ou contenu invalide (message pour l'utilisateur).
pub fn load(path: &Path) -> Result<SceneFile, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("lecture de `{}` : {e}", path.display()))?;
    parse(&text)
}

fn field<'a>(object: &'a Value, key: &str) -> Result<&'a Value, String> {
    object
        .get(key)
        .ok_or_else(|| format!("champ `{key}` absent"))
}

fn number(value: &Value, what: &str) -> Result<f64, String> {
    let n = value
        .as_f64()
        .ok_or_else(|| format!("{what} : nombre attendu"))?;
    if n.is_finite() {
        Ok(n)
    } else {
        Err(format!("{what} : valeur non finie"))
    }
}

fn vector3(value: &Value, what: &str) -> Result<[f64; 3], String> {
    match value.as_array().map(Vec::as_slice) {
        Some([x, y, z]) => Ok([number(x, what)?, number(y, what)?, number(z, what)?]),
        _ => Err(format!("{what} : triplet attendu")),
    }
}

/// Analyse et valide une scène depuis son texte JSON.
///
/// # Errors
/// JSON invalide, version inconnue, aucun corps, primaire différent du corps 0, valeur non finie, GM ou rayon
/// négatif, identifiants dupliqués.
pub fn parse(text: &str) -> Result<SceneFile, String> {
    let root: Value = serde_json::from_str(text).map_err(|e| format!("JSON : {e}"))?;
    let version = field(&root, "formatVersion")?
        .as_u64()
        .ok_or("formatVersion : entier attendu")?;
    if version != SUPPORTED_FORMAT_VERSION {
        return Err(format!(
            "formatVersion {version} non supporté (attendu {SUPPORTED_FORMAT_VERSION})"
        ));
    }
    let primary = field(&root, "primaryIndex")?
        .as_u64()
        .ok_or("primaryIndex : entier attendu")?;
    if primary != 0 {
        return Err(format!(
            "primaryIndex {primary} : sim place l'étoile primaire en tête (indice 0)"
        ));
    }
    let epoch = number(field(&root, "epochTdbS")?, "epochTdbS")?;
    let name = field(&root, "name")?
        .as_str()
        .ok_or("name : chaîne attendue")?
        .to_string();
    let raw = field(&root, "bodies")?
        .as_array()
        .ok_or("bodies : tableau attendu")?;
    if raw.is_empty() {
        return Err("aucun corps".into());
    }
    let (mut seen, mut ids, mut bodies) = (BTreeSet::new(), Vec::new(), Vec::new());
    for (i, b) in raw.iter().enumerate() {
        let id = field(b, "id")?
            .as_str()
            .ok_or_else(|| format!("corps {i} : id attendu"))?
            .to_string();
        let what = |k: &str| format!("corps `{id}` : {k}");
        let gm_m3_per_s2 = number(field(b, "gmM3PerS2")?, &what("gmM3PerS2"))?;
        let radius_m = number(field(b, "radiusM")?, &what("radiusM"))?;
        if gm_m3_per_s2 < 0.0 {
            return Err(format!("corps `{id}` : GM négatif"));
        }
        if radius_m < 0.0 {
            return Err(format!("corps `{id}` : rayon négatif"));
        }
        let body = BodyState {
            position_m: vector3(field(b, "positionM")?, &what("positionM"))?,
            velocity_m_per_s: vector3(field(b, "velocityMPerS")?, &what("velocityMPerS"))?,
            gm_m3_per_s2,
            radius_m,
        };
        if !seen.insert(id.clone()) {
            return Err(format!("identifiant `{id}` dupliqué"));
        }
        ids.push(id);
        bodies.push(body);
    }
    Ok(SceneFile {
        name,
        ids,
        state: State {
            t_tdb_s: epoch,
            bodies,
        },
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
        let text = scene_text(1, 0, &[body("a", "132712440041279470000"), body("b", "0")]);
        let scene = parse(&text).expect("scène valide");
        assert_eq!(scene.name, "t");
        assert_eq!(scene.ids, ["a", "b"]);
        assert_eq!(scene.state.bodies.len(), 2);
        assert_eq!(
            scene.state.bodies[0].gm_m3_per_s2,
            132_712_440_041_279_470_000.0
        );
        assert_eq!(scene.state.t_tdb_s, 100.5);
        assert_eq!(scene.state.bodies[1].velocity_m_per_s, [0.0, 0.0, 1.5]);
    }

    #[test]
    fn invalid_scenes_are_refused() {
        let ok = [body("a", "1"), body("b", "2")];
        assert!(parse(&scene_text(2, 0, &ok)).is_err(), "version");
        assert!(
            parse(&scene_text(1, 1, &ok)).is_err(),
            "primaire hors indice 0"
        );
        assert!(
            parse(&scene_text(1, 2, &ok)).is_err(),
            "primaire hors plage"
        );
        assert!(parse(&scene_text(1, 0, &[])).is_err(), "vide");
        assert!(
            parse(&scene_text(1, 0, &[body("a", "-1")])).is_err(),
            "GM négatif"
        );
        assert!(
            parse(&scene_text(1, 0, &[body("a", "1"), body("a", "2")])).is_err(),
            "doublon"
        );
        assert!(parse("{").is_err(), "JSON");
        assert!(
            parse(&scene_text(1, 0, &[body("a", "1e999")])).is_err(),
            "inf"
        );
        assert!(
            parse(&scene_text(1, 0, &[body("a", "\"x\"")])).is_err(),
            "type"
        );
        let short = scene_text(1, 0, &[body("a", "1")]).replace("[1,2,3]", "[1,2]");
        assert!(parse(&short).is_err(), "triplet incomplet");
    }

    #[test]
    fn a_primary_without_mass_is_refused_for_the_1pn() {
        let massless = parse(&scene_text(1, 0, &[body("a", "0"), body("b", "2")])).expect("scène");
        let err = massless.require_massive_primary().expect_err("GM nul");
        assert!(err.contains("`a`") && err.contains("--pn off"), "{err}");
        let ok = parse(&scene_text(1, 0, &[body("a", "1"), body("b", "0")])).expect("scène");
        assert!(ok.require_massive_primary().is_ok());
    }

    #[test]
    fn missing_file_is_an_error_naming_the_path() {
        let err = load(Path::new("/chemin/inexistant/scene.json")).expect_err("absent");
        assert!(err.contains("inexistant"));
    }
}
