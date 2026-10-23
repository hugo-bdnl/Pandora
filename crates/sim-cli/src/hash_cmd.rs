//! Sous-commande `hash` (lot P1) : hachage D7 de l'état initial d'une scène (`pandora-hash/1`), ou contrôle du
//! hachage enregistré dans l'état final d'un fichier `pandora-state/1` (sortie de `run`).
//!
//! Le hachage D7 couvre `t_TDB_s` puis `x, y, z, vx, vy, vz, GM` de chaque corps (les GM viennent de la scène :
//! les fichiers d'états ne les portent pas). Il permet de comparer des états entre implémentations ou entre
//! exécutions sans relire les positions (CA-23 : hachage identique pour 1, 2, 3, 6 fils).

use std::path::PathBuf;
use std::process::ExitCode;

use pandora_sim::{BodyState, State, state_hash, to_hex};
use serde_json::{Value, json};

use crate::report::write_json;
use crate::scene_file::{self, SceneFile};

#[derive(Debug, clap::Args)]
pub struct Args {
    /// Scène JSON (identité et GM des corps).
    #[arg(long)]
    pub scene: PathBuf,
    /// Fichier `pandora-state/1` dont l'état final est contrôlé. Absent : hachage de l'état initial de la scène.
    #[arg(long)]
    pub state: Option<PathBuf>,
    /// Écrit le rapport dans ce fichier au lieu de la sortie standard.
    #[arg(long)]
    pub out: Option<PathBuf>,
}

/// Point d'entrée : code 0, ou 1 (erreur d'exécution, ou hachage enregistré différent du hachage recalculé).
pub fn run(args: Args) -> ExitCode {
    match execute(&args) {
        Ok((report, consistent)) => {
            let written = match &args.out {
                Some(path) => write_json(path, &report),
                None => {
                    println!("{report}");
                    Ok(())
                }
            };
            match written {
                Ok(()) if consistent => ExitCode::SUCCESS,
                Ok(()) => {
                    eprintln!("erreur : le hachage enregistré diffère du hachage recalculé");
                    ExitCode::from(1)
                }
                Err(message) => {
                    eprintln!("erreur : {message}");
                    ExitCode::from(1)
                }
            }
        }
        Err(message) => {
            eprintln!("erreur : {message}");
            ExitCode::from(1)
        }
    }
}

fn execute(args: &Args) -> Result<(Value, bool), String> {
    let scene = scene_file::load(&args.scene)?;
    match &args.state {
        None => Ok((initial_report(&scene), true)),
        Some(path) => {
            let text = std::fs::read_to_string(path)
                .map_err(|e| format!("lecture de `{}` : {e}", path.display()))?;
            let doc: Value = serde_json::from_str(&text).map_err(|e| format!("JSON : {e}"))?;
            let (report, consistent) = check_report(&scene, &doc)?;
            Ok((report, consistent))
        }
    }
}

fn initial_report(scene: &SceneFile) -> Value {
    json!({
        "schema": "pandora-hash/1",
        "scene": scene.name,
        "tTdbS": scene.state.t_tdb_s,
        "bodies": scene.state.bodies.len(),
        "stateSha256": to_hex(state_hash(&scene.state)),
    })
}

fn triplet(value: &Value, what: &str) -> Result<[f64; 3], String> {
    match value.as_array().map(Vec::as_slice) {
        Some([x, y, z]) => match (x.as_f64(), y.as_f64(), z.as_f64()) {
            (Some(x), Some(y), Some(z)) => Ok([x, y, z]),
            _ => Err(format!("{what} : nombres attendus")),
        },
        _ => Err(format!("{what} : triplet attendu")),
    }
}

/// État de `doc["final"]` avec les GM de la scène ; les identifiants doivent correspondre, dans l'ordre.
fn final_state(scene: &SceneFile, doc: &Value) -> Result<State, String> {
    let fin = doc.get("final").ok_or("champ `final` absent")?;
    let t_tdb_s = fin
        .get("tTdbS")
        .and_then(Value::as_f64)
        .ok_or("final.tTdbS : nombre attendu")?;
    let bodies = fin
        .get("bodies")
        .and_then(Value::as_array)
        .ok_or("final.bodies : tableau attendu")?;
    if bodies.len() != scene.ids.len() {
        return Err(format!(
            "{} corps dans l'état, {} dans la scène",
            bodies.len(),
            scene.ids.len()
        ));
    }
    let mut out = Vec::with_capacity(bodies.len());
    for ((b, id), reference) in bodies.iter().zip(&scene.ids).zip(&scene.state.bodies) {
        if b.get("id").and_then(Value::as_str) != Some(id.as_str()) {
            return Err(format!("corps `{id}` absent ou dans un autre ordre"));
        }
        out.push(BodyState {
            position_m: triplet(b.get("positionM").ok_or("positionM absent")?, "positionM")?,
            velocity_m_per_s: triplet(
                b.get("velocityMPerS").ok_or("velocityMPerS absent")?,
                "velocityMPerS",
            )?,
            gm_m3_per_s2: reference.gm_m3_per_s2,
            radius_m: reference.radius_m,
        });
    }
    Ok(State {
        t_tdb_s,
        bodies: out,
    })
}

fn check_report(scene: &SceneFile, doc: &Value) -> Result<(Value, bool), String> {
    let state = final_state(scene, doc)?;
    let recomputed = to_hex(state_hash(&state));
    let recorded = doc
        .get("final")
        .and_then(|f| f.get("stateSha256"))
        .and_then(Value::as_str)
        .ok_or("final.stateSha256 : chaîne attendue")?
        .to_string();
    let matches = recomputed == recorded;
    Ok((
        json!({
            "schema": "pandora-hash/1",
            "scene": scene.name,
            "tTdbS": state.t_tdb_s,
            "bodies": state.bodies.len(),
            "stateSha256": recomputed,
            "recordedSha256": recorded,
            "matches": matches,
        }),
        matches,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCENE: &str = r#"{"formatVersion":1,"name":"mini","epochTdbS":5,"primaryIndex":0,"bodies":[
        {"id":"a","name":"A","gmM3PerS2":10,"radiusM":1,"positionM":[1,2,3],"velocityMPerS":[4,5,6]},
        {"id":"b","name":"B","gmM3PerS2":20,"radiusM":2,"positionM":[7,8,9],"velocityMPerS":[1,1,1]}]}"#;

    fn scene() -> SceneFile {
        scene_file::parse(SCENE).expect("scène")
    }

    #[test]
    fn initial_hash_is_the_d7_hash_of_the_scene_state() {
        let r = initial_report(&scene());
        assert_eq!(r["schema"], "pandora-hash/1");
        assert_eq!(r["bodies"], 2);
        let mut bytes = Vec::new();
        for v in [
            5.0_f64, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 10.0, 7.0, 8.0, 9.0, 1.0, 1.0, 1.0, 20.0,
        ] {
            bytes.extend(v.to_le_bytes());
        }
        use sha2::{Digest, Sha256};
        let expected: String = Sha256::digest(&bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(r["stateSha256"], expected);
    }

    fn state_doc(sha: &str, x: f64) -> Value {
        json!({"final": {"tTdbS": 5.0, "stateSha256": sha, "bodies": [
            {"id": "a", "positionM": [1.0, 2.0, 3.0], "velocityMPerS": [4.0, 5.0, 6.0]},
            {"id": "b", "positionM": [x, 8.0, 9.0], "velocityMPerS": [1.0, 1.0, 1.0]}]}})
    }

    #[test]
    fn a_state_file_is_checked_against_its_recorded_hash() {
        let initial = initial_report(&scene());
        let sha = initial["stateSha256"].as_str().expect("sha");
        let (ok, consistent) = check_report(&scene(), &state_doc(sha, 7.0)).expect("rapport");
        assert!(consistent);
        assert_eq!(ok["matches"], true);
        // Une position modifiée, le hachage enregistré inchangé : incohérence détectée.
        let (bad, consistent) = check_report(&scene(), &state_doc(sha, 7.5)).expect("rapport");
        assert!(!consistent);
        assert_eq!(bad["matches"], false);
        assert_ne!(bad["stateSha256"], bad["recordedSha256"]);
    }

    #[test]
    fn malformed_or_mismatched_state_files_are_errors() {
        let sha = "0".repeat(64);
        assert!(check_report(&scene(), &json!({})).is_err(), "final absent");
        let mut wrong_order = state_doc(&sha, 7.0);
        wrong_order["final"]["bodies"][0]["id"] = json!("zzz");
        assert!(check_report(&scene(), &wrong_order).is_err(), "identifiant");
        let mut short = state_doc(&sha, 7.0);
        short["final"]["bodies"] = json!([]);
        assert!(check_report(&scene(), &short).is_err(), "nombre de corps");
        let mut bad_number = state_doc(&sha, 7.0);
        bad_number["final"]["bodies"][1]["positionM"] = json!([1.0, "x", 3.0]);
        assert!(check_report(&scene(), &bad_number).is_err(), "nombre");
    }
}
