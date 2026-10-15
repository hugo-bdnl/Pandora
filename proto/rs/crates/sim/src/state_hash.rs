//! D7 : SHA-256 des octets little-endian de `t_TDB_s`, puis `x, y, z, vx, vy, vz, GM` de chaque corps (f64).

use sha2::{Digest, Sha256};

use crate::scene::State;

/// Hachage d'état (spec 002 D7), corps dans l'ordre de la scène.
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
    use crate::scene::BodyState;

    #[test]
    fn hash_covers_time_and_every_field_in_order() {
        let body = BodyState {
            id: "a".into(),
            name: "a".into(),
            gm_m3_per_s2: 7.0,
            radius_m: 1.0,
            position_m: [1.0, 2.0, 3.0],
            velocity_m_per_s: [4.0, 5.0, 6.0],
        };
        let state = State {
            t_tdb_s: 0.5,
            primary_index: 0,
            bodies: vec![body],
        };
        let mut bytes = Vec::new();
        for v in [0.5_f64, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0] {
            bytes.extend(v.to_le_bytes());
        }
        assert_eq!(state_hash(&state), <[u8; 32]>::from(Sha256::digest(&bytes)));
        let mut other = state.clone();
        other.bodies[0].gm_m3_per_s2 = 7.5;
        assert_ne!(state_hash(&state), state_hash(&other));
    }
}
