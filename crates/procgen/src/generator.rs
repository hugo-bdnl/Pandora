//! `generate`, `generate_table` : SplitMix64, clé d'objet, uniformes (lot P1, porté).
#![expect(unused_variables)]

use crate::order::VisitOrder;

/// Objet de la galaxie factice (cellule `i64³` de 2^40 m + décalage).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GalaxyObject {
    pub cell: [i64; 3],
    pub offset_m: [f64; 3],
    pub luminosity_rel: f64,
    pub color_u: f64,
}

/// Génère l'objet `(region, index)` (lot P1).
pub fn generate(seed: u64, region: u64, index: u64, version: u32) -> GalaxyObject {
    unimplemented!("lot P1")
}

/// Génère la table de `regions × per_region` objets dans l'ordre canonique (lot P1).
pub fn generate_table(
    seed: u64,
    regions: u64,
    per_region: u64,
    version: u32,
    order: VisitOrder,
) -> Vec<GalaxyObject> {
    unimplemented!("lot P1")
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
