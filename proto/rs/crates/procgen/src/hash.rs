//! `params_hash(objects)` : SHA-256 des octets little-endian dans l'ordre canonique.

use crate::generator::GalaxyObject;

/// Hachage des paramètres (§ 2.3). À implémenter en P1.
pub fn params_hash(_objects: &[GalaxyObject]) -> [u8; 32] {
    todo!("P1")
}

#[cfg(test)]
mod tests {
    /// Test vide : le module est déclaré et compile (squelette L0).
    #[test]
    fn module_is_declared() {}
}
