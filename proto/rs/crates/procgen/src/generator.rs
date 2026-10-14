//! `generate(seed, region, index, version)` : SplitMix64, clé d'objet, uniformes u_j.

/// Objet de la galaxie factice (cellule `i64³` de 2^40 m + décalage).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GalaxyObject {
    pub cell: [i64; 3],
    pub offset_m: [f64; 3],
    pub luminosity_rel: f64,
    pub color_u: f64,
}

/// Génère un objet (spec § 2.3). À implémenter en P1.
pub fn generate(_seed: u64, _region: u64, _index: u64, _version: u32) -> GalaxyObject {
    todo!("P1")
}

#[cfg(test)]
mod tests {
    /// Test vide : le module est déclaré et compile (squelette L0).
    #[test]
    fn module_is_declared() {}
}
