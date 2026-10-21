//! D7 : SHA-256 des octets little-endian de l'état (lot P1, porté).
#![expect(unused_variables)]

use crate::state::State;

/// Hachage d'état (D7).
pub fn state_hash(state: &State) -> [u8; 32] {
    unimplemented!("lot P1")
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
