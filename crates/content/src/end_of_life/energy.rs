//! Énergie reçue d'une explosion (EVA § 1.7). `E` : borne haute des énergies de Sukhbold et al. 2016, ApJ 821:38,
//! doi:10.3847/0004-637X/821/1/38 ; liaison d'une sphère uniforme. Le rapport est donc une borne haute.

use pandora_sim::constants::GRAVITATIONAL_CONSTANT_M3_PER_KG_S2;

/// `2,03 × 10⁵¹` erg, J.
pub const EXPLOSION_ENERGY_J: f64 = 2.03e44;
const BINDING_UNIFORM_SPHERE: f64 = 0.6;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Received {
    pub fluence_j_per_m2: f64,
    pub energy_j: f64,
    pub binding_j: f64,
    pub ratio: f64,
}

impl Received {
    /// « Destruction possible, estimation » si et seulement si `rapport ≥ 1`.
    pub fn destruction_possible(&self) -> bool {
        self.ratio >= 1.0
    }
}

/// Astre de rayon `radius_m` et de GM `gm_m3_per_s2` à `distance_m` de l'étoile ; les trois sont > 0.
pub fn received(distance_m: f64, radius_m: f64, gm_m3_per_s2: f64) -> Received {
    let pi = std::f64::consts::PI;
    let fluence_j_per_m2 = EXPLOSION_ENERGY_J / (4.0 * pi * distance_m * distance_m);
    let energy_j = fluence_j_per_m2 * pi * radius_m * radius_m;
    let binding_j = BINDING_UNIFORM_SPHERE * gm_m3_per_s2 * gm_m3_per_s2
        / (GRAVITATIONAL_CONSTANT_M3_PER_KG_S2 * radius_m);
    Received {
        fluence_j_per_m2,
        energy_j,
        binding_j,
        ratio: energy_j / binding_j,
    }
}
