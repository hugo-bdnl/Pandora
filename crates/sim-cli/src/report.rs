//! Éléments communs des sorties JSON (`pandora-state/1`, `pandora-bench/1`, `pandora-hash/1`).

use pandora_sim::{State, state_hash, to_hex};
use serde_json::{Value, json};

/// Commit Git du build (voir `build.rs`) ; indicatif.
pub const GIT_COMMIT: &str = env!("PANDORA_GIT_COMMIT");

/// `"debug"` ou `"release"` : le profil du binaire (les mesures de performance n'ont de sens qu'en release).
pub fn build_profile() -> &'static str {
    if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    }
}

/// État au format `pandora-state/1` : instant, pas cumulés, hachage D7, positions et vitesses par corps.
pub fn state_value(ids: &[String], state: &State, steps_so_far: u64) -> Value {
    json!({
        "tTdbS": state.t_tdb_s,
        "stepsSoFar": steps_so_far,
        "stateSha256": to_hex(state_hash(state)),
        "bodies": ids.iter().zip(&state.bodies).map(|(id, b)| json!({
            "id": id,
            "positionM": b.position_m,
            "velocityMPerS": b.velocity_m_per_s,
        })).collect::<Vec<_>>(),
    })
}

/// Écrit un document JSON dans `path` (un seul passage, fin de ligne finale).
///
/// # Errors
/// Sérialisation ou écriture impossible (message pour l'utilisateur).
pub fn write_json(path: &std::path::Path, value: &Value) -> Result<(), String> {
    let mut text = serde_json::to_string(value).map_err(|e| format!("sérialisation : {e}"))?;
    text.push('\n');
    std::fs::write(path, text).map_err(|e| format!("écriture de `{}` : {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use pandora_sim::BodyState;

    #[test]
    fn state_value_has_the_pandora_state_fields_and_the_d7_hash() {
        let state = State {
            t_tdb_s: 2.5,
            bodies: vec![BodyState {
                position_m: [1.0, 2.0, 3.0],
                velocity_m_per_s: [4.0, 5.0, 6.0],
                gm_m3_per_s2: 7.0,
                radius_m: 8.0,
            }],
        };
        let v = state_value(&["sun".to_string()], &state, 3);
        assert_eq!(v["tTdbS"], 2.5);
        assert_eq!(v["stepsSoFar"], 3);
        assert_eq!(v["stateSha256"], to_hex(state_hash(&state)));
        assert_eq!(v["bodies"][0]["id"], "sun");
        assert_eq!(v["bodies"][0]["positionM"], json!([1.0, 2.0, 3.0]));
        assert_eq!(v["bodies"][0]["velocityMPerS"], json!([4.0, 5.0, 6.0]));
    }

    #[test]
    fn build_profile_is_one_of_the_two_labels() {
        assert!(matches!(build_profile(), "debug" | "release"));
        assert!(!GIT_COMMIT.is_empty());
    }
}
