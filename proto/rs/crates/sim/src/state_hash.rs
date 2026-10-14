//! D7 : SHA-256 des octets little-endian de `t_TDB_s`, puis `x, y, z, vx, vy, vz, GM` de chaque corps.

use crate::scene::State;

/// Hachage d'état (D7). À implémenter en P2.
pub fn state_hash(_state: &State) -> [u8; 32] {
    todo!("P2 : SHA-256 de l'état selon D7")
}

#[cfg(test)]
mod tests {
    /// Test vide : le module est déclaré et compile (squelette L0).
    #[test]
    fn module_is_declared() {}
}
