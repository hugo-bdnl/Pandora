//! Bruit de gradient sur treillis et tirages : PARTIE DE LA VERSION 1, gelée.

use crate::generator::{GOLDEN_GAMMA, mix};

const TWO_POW_MINUS_53: f64 = 1.0 / 9_007_199_254_740_992.0;

/// Tirages uniformes successifs dans [0 ; 1) d'une clé.
pub struct Draws {
    state: u64,
}

impl Draws {
    pub fn new(seed: u64, stream: u64) -> Self {
        Self {
            state: mix(mix(seed) ^ stream),
        }
    }

    pub fn unit(&mut self) -> f64 {
        self.state = self.state.wrapping_add(GOLDEN_GAMMA);
        (mix(self.state) >> 11) as f64 * TWO_POW_MINUS_53
    }

    pub fn range(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.unit()
    }

    /// Direction uniforme sur la sphère (rejet dans le cube).
    pub fn direction(&mut self) -> [f64; 3] {
        loop {
            let v = [
                self.range(-1.0, 1.0),
                self.range(-1.0, 1.0),
                self.range(-1.0, 1.0),
            ];
            let s = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
            if s > 1.0e-4 && s <= 1.0 {
                let length = s.sqrt();
                return v.map(|c| c / length);
            }
        }
    }
}

/// Empreinte d'une cellule du treillis.
pub fn cell_hash(cell: [i64; 3], salt: u64) -> u64 {
    let k = (cell[0] as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (cell[1] as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
        ^ (cell[2] as u64).wrapping_mul(0x1656_67B1_9E37_79F9);
    mix(k ^ salt)
}

/// Uniforme de 16 bits n° `i` (0 à 3) d'une empreinte.
pub fn bits(hash: u64, i: u32) -> f64 {
    f64::from((hash >> (16 * i)) as u16) / 65_536.0
}

/// Les douze directions d'arêtes de Perlin, complétées à seize : un produit scalaire, sans branchement.
const GRADIENTS: [[f64; 3]; 16] = [
    [1.0, 1.0, 0.0],
    [-1.0, 1.0, 0.0],
    [1.0, -1.0, 0.0],
    [-1.0, -1.0, 0.0],
    [1.0, 0.0, 1.0],
    [-1.0, 0.0, 1.0],
    [1.0, 0.0, -1.0],
    [-1.0, 0.0, -1.0],
    [0.0, 1.0, 1.0],
    [0.0, -1.0, 1.0],
    [0.0, 1.0, -1.0],
    [0.0, -1.0, -1.0],
    [1.0, 1.0, 0.0],
    [-1.0, 1.0, 0.0],
    [0.0, -1.0, 1.0],
    [0.0, -1.0, -1.0],
];

fn fade(t: f64) -> f64 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// Bruit de gradient, de l'ordre de [-1 ; 1].
pub fn noise(p: [f64; 3], salt: u64) -> f64 {
    let floor = p.map(f64::floor);
    let [x, y, z] = [p[0] - floor[0], p[1] - floor[1], p[2] - floor[2]];
    // Une multiplication par axe, partagée entre les huit coins, puis une seule pour les mêler.
    let kx = (floor[0] as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let ky = (floor[1] as i64 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    let kz = (floor[2] as i64 as u64).wrapping_mul(0x1656_67B1_9E37_79F9);
    let xs = [kx, kx.wrapping_add(0x9E37_79B9_7F4A_7C15)];
    let ys = [ky, ky.wrapping_add(0xC2B2_AE3D_27D4_EB4F)];
    let zs = [kz ^ salt, kz.wrapping_add(0x1656_67B1_9E37_79F9) ^ salt];
    let corner = |i: usize, j: usize, k: usize| {
        let mut h = xs[i] ^ ys[j] ^ zs[k];
        h = (h ^ (h >> 32)).wrapping_mul(0xD6E8_FEB8_6659_FD93);
        let g = GRADIENTS[(h >> 60) as usize];
        g[0] * (x - i as f64) + g[1] * (y - j as f64) + g[2] * (z - k as f64)
    };
    let (u, v, w) = (fade(x), fade(y), fade(z));
    let low = lerp(
        lerp(corner(0, 0, 0), corner(1, 0, 0), u),
        lerp(corner(0, 1, 0), corner(1, 1, 0), u),
        v,
    );
    let high = lerp(
        lerp(corner(0, 0, 1), corner(1, 0, 1), u),
        lerp(corner(0, 1, 1), corner(1, 1, 1), u),
        v,
    );
    lerp(low, high, w)
}

/// Somme d'octaves de fréquence `frequency x 2^i`, gain 0,5, bornée à la fréquence `limit` (bande passante de la carte).
pub fn fbm(p: [f64; 3], frequency: f64, octaves: u32, limit: f64, salt: u64) -> f64 {
    let (mut sum, mut amplitude, mut f) = (0.0, 0.5, frequency);
    for octave in 0..octaves {
        if f > limit {
            break;
        }
        let q = p.map(|c| c * f + 17.31 * f64::from(octave));
        sum += amplitude * noise(q, salt.wrapping_add(u64::from(octave)));
        amplitude *= 0.5;
        f *= 2.03;
    }
    sum
}

pub fn smoothstep(low: f64, high: f64, x: f64) -> f64 {
    let t = ((x - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
