//! `generate(seed, region, index, version)` : SplitMix64, clé d'objet, uniformes u_j (spec 002 § 2.3).
//! Lot P1, porté du prototype (`feat/proto-departage`) ; générateur de TEST d'ENF-23, absent du rendu produit (CA-64).
//!
//! Arithmétique entière modulo 2^64 (`wrapping_*`) ; flottants limités à `+ - *`, `/` par une puissance de
//! deux et `floor` : aucune transcendante, aucun FMA (D1, D3).

use crate::hash::params_hash_len_check;
use crate::order::VisitOrder;

/// Pas de SplitMix64 (constante dorée 0x9E3779B97F4A7C15).
pub const GOLDEN_GAMMA: u64 = 0x9E37_79B9_7F4A_7C15;

/// Côté d'une cellule d'univers : 2^40 m.
pub const CELL_SIZE_M: f64 = 1_099_511_627_776.0;

/// Demi-étendue du centre de région sur x et y (m).
const REGION_HALF_XY_M: f64 = 5.0e20;
/// Demi-étendue du centre de région sur z (m).
const REGION_HALF_Z_M: f64 = 2.5e19;
/// Demi-étendue d'un objet autour du centre de sa région, par axe (m).
const OBJECT_HALF_M: f64 = 1.0e18;
/// 2^-53 : conversion d'un entier de 53 bits en [0 ; 1).
const TWO_POW_MINUS_53: f64 = 1.0 / 9_007_199_254_740_992.0;

/// Objet de la galaxie factice (cellule `i64³` de 2^40 m + décalage).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GalaxyObject {
    pub cell: [i64; 3],
    pub offset_m: [f64; 3],
    pub luminosity_rel: f64,
    pub color_u: f64,
}

/// Finaliseur SplitMix64.
pub fn mix(mut z: u64) -> u64 {
    z ^= z >> 30;
    z = z.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z ^= z >> 27;
    z = z.wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Uniforme n° `j` de la clé `key`, dans [0 ; 1).
fn uniform(key: u64, j: u64) -> f64 {
    let bits = mix(key.wrapping_add((j + 1).wrapping_mul(GOLDEN_GAMMA))) >> 11;
    // `bits` < 2^53 : conversion exacte.
    bits as f64 * TWO_POW_MINUS_53
}

/// Coordonnée absolue (m) -> (cellule, décalage), exact : `x / 2^40` et `cell * 2^40` sont exacts.
fn split_cell(x_m: f64) -> (i64, f64) {
    let cell = (x_m / CELL_SIZE_M).floor();
    (cell as i64, x_m - cell * CELL_SIZE_M)
}

/// Génère un objet (spec § 2.3).
pub fn generate(seed: u64, region: u64, index: u64, version: u32) -> GalaxyObject {
    let version = u64::from(version);
    let region_key = mix(mix(mix(seed) ^ region) ^ version);
    let centre = [
        (2.0 * uniform(region_key, 0) - 1.0) * REGION_HALF_XY_M,
        (2.0 * uniform(region_key, 1) - 1.0) * REGION_HALF_XY_M,
        (2.0 * uniform(region_key, 2) - 1.0) * REGION_HALF_Z_M,
    ];
    let key = mix(mix(mix(mix(seed) ^ region) ^ index) ^ version);
    let mut cell = [0_i64; 3];
    let mut offset_m = [0.0_f64; 3];
    for axis in 0..3 {
        let x_m = centre[axis] + (2.0 * uniform(key, axis as u64) - 1.0) * OBJECT_HALF_M;
        (cell[axis], offset_m[axis]) = split_cell(x_m);
    }
    GalaxyObject {
        cell,
        offset_m,
        luminosity_rel: uniform(key, 3),
        color_u: uniform(key, 4),
    }
}

/// Génère `regions × per_region` objets en visitant les emplacements dans l'ordre `order`, et les range
/// dans l'ordre canonique (région croissante, puis index croissant). Le résultat ne dépend pas de `order`.
///
/// # Panics
/// Si `regions × per_region` dépasse `usize::MAX`. Les appelants qui reçoivent ces valeurs de
/// l'extérieur (le CLI `procgen`) les bornent avant l'appel.
pub fn generate_table(
    seed: u64,
    regions: u64,
    per_region: u64,
    version: u32,
    order: VisitOrder,
) -> Vec<GalaxyObject> {
    let count = params_hash_len_check(regions, per_region);
    let mut table = vec![
        GalaxyObject {
            cell: [0; 3],
            offset_m: [0.0; 3],
            luminosity_rel: 0.0,
            color_u: 0.0
        };
        count
    ];
    for slot in order.indices(count as u64) {
        let (region, index) = (slot / per_region, slot % per_region);
        table[slot as usize] = generate(seed, region, index, version);
    }
    table
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cell_split_is_exact_for_negative_coordinates() {
        let (cell, offset) = split_cell(-1.0);
        assert_eq!(cell, -1);
        assert_eq!(offset, CELL_SIZE_M - 1.0);
        let (cell, offset) = split_cell(CELL_SIZE_M * 3.0 + 5.0);
        assert_eq!((cell, offset), (3, 5.0));
    }

    #[test]
    fn uniform_is_in_unit_interval() {
        for j in 0..100 {
            let u = uniform(12345, j);
            assert!((0.0..1.0).contains(&u));
        }
    }
}
