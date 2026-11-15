//! D7 : SHA-256 des octets little-endian de `t_TDB_s`, puis `x, y, z, vx, vy, vz, GM` de chaque corps (f64).
//! Lot P1, porté. Le rayon n'est pas haché (il ne change pas la dynamique) ; l'ordre des corps est celui de l'état.

use sha2::{Digest, Sha256};

use crate::state::State;

/// Hachage d'état (D7), corps dans l'ordre de l'état.
pub fn state_hash(state: &State) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(state.t_tdb_s.to_le_bytes());
    for b in &state.bodies {
        for v in b
            .position_m
            .into_iter()
            .chain(b.velocity_m_per_s)
            .chain([b.gm_m3_per_s2])
        {
            hasher.update(v.to_le_bytes());
        }
    }
    hasher.finalize().into()
}

/// Représentation hexadécimale minuscule d'un hachage.
pub fn to_hex(digest: [u8; 32]) -> String {
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::BodyState;

    fn one_body_state() -> State {
        State {
            t_tdb_s: 0.5,
            bodies: vec![BodyState {
                gm_m3_per_s2: 7.0,
                radius_m: 1.0,
                position_m: [1.0, 2.0, 3.0],
                velocity_m_per_s: [4.0, 5.0, 6.0],
            }],
        }
    }

    #[test]
    fn hash_covers_time_and_every_field_in_order() {
        let state = one_body_state();
        let mut bytes = Vec::new();
        for v in [0.5_f64, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0] {
            bytes.extend(v.to_le_bytes());
        }
        assert_eq!(state_hash(&state), <[u8; 32]>::from(Sha256::digest(&bytes)));
        let mut other = state.clone();
        other.bodies[0].gm_m3_per_s2 = 7.5;
        assert_ne!(state_hash(&state), state_hash(&other));
    }

    #[test]
    fn radius_does_not_enter_the_hash_but_time_does() {
        let state = one_body_state();
        let mut wider = state.clone();
        wider.bodies[0].radius_m = 99.0;
        assert_eq!(state_hash(&state), state_hash(&wider));
        let mut later = state.clone();
        later.t_tdb_s = 0.75;
        assert_ne!(state_hash(&state), state_hash(&later));
    }

    #[test]
    fn hex_is_lowercase_and_64_characters() {
        let hex = to_hex(state_hash(&one_body_state()));
        assert_eq!(hex.len(), 64);
        assert!(
            hex.bytes()
                .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
        );
        assert_eq!(to_hex([0xAB; 32]), "ab".repeat(32));
    }
}
