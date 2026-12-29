//! Impulsion d'un reste (EVA § 1.4), tirée par graine : loi de Disberg et Mandel 2025, ApJL,
//! doi:10.3847/2041-8213/adf286 ([DM25]), `ln v = 5,60 + 0,68 z` (v en km/s), `|z| ≤ 3` (convention), direction
//! isotrope (supposée). Ordre fixe des tirages : `z` et ses retirages, `u1`, `u2`.
//!
//! La suite pseudo-aléatoire (SplitMix64) et la méthode de Box-Muller sont des choix de Pandora : les changer changerait
//! le tirage d'une graine, jamais un événement déjà créé, qui porte ses valeurs.

use pandora_sim::det_math;

const LN_MEDIAN: f64 = 5.60;
const LN_SIGMA: f64 = 0.68;
const Z_MAX: f64 = 3.0;
const M_PER_KM: f64 = 1000.0;
/// Pas de SplitMix64.
const GOLDEN: u64 = 0x9E37_79B9_7F4A_7C15;
/// `2^-53`.
const UNIT: f64 = 1.0 / 9_007_199_254_740_992.0;

/// Le tirage d'une graine.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Draw {
    pub z: f64,
    /// Unitaire, ICRF.
    pub direction: [f64; 3],
}

struct Stream(u64);

impl Stream {
    /// Uniforme sur `[0, 1[`.
    fn uniform(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(GOLDEN);
        let mut x = self.0;
        x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        (x >> 11) as f64 * UNIT
    }

    fn normal(&mut self) -> f64 {
        // `1 − u` est dans `]0, 1]` : le logarithme est fini.
        let radius = (-2.0 * det_math::ln(1.0 - self.uniform())).sqrt();
        radius * det_math::cos(std::f64::consts::TAU * self.uniform())
    }
}

pub fn draw(seed: u64) -> Draw {
    let mut stream = Stream(seed);
    let mut z = stream.normal();
    while z.abs() > Z_MAX {
        z = stream.normal();
    }
    let cos_theta = 1.0 - 2.0 * stream.uniform();
    let phi = std::f64::consts::TAU * stream.uniform();
    let sin_theta = (1.0 - cos_theta * cos_theta).max(0.0).sqrt();
    Draw {
        z,
        direction: [
            sin_theta * det_math::cos(phi),
            sin_theta * det_math::sin(phi),
            cos_theta,
        ],
    }
}

/// `v_k = v × f`, m/s : la seule vitesse montrée et enregistrée.
pub fn speed_m_per_s(z: f64, reduction: f64) -> f64 {
    det_math::exp(LN_MEDIAN + LN_SIGMA * z) * reduction * M_PER_KM
}
