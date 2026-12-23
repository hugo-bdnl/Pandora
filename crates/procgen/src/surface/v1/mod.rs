//! Version 1 des surfaces générées. **Gelée à la livraison** : toute retouche d'aspect est une version 2.
//!
//! Aucune eau, aucun nuage, aucune végétation ni ville : le modèle ne les calcule pas (TX-16).

mod craters;
mod gas;
mod ice;
mod noise;
mod rock;

use super::{SurfaceClass, SurfaceParams};

/// Réflectance relative linéaire (la moyenne est normalisée après coup) et hauteur en rayons.
#[derive(Debug, Clone, Copy, Default)]
pub struct Texel {
    pub colour: [f64; 3],
    pub height: f64,
}

/// Traits tirés une fois pour la planète.
pub enum Planet {
    Rock(rock::Rock),
    Ice(ice::Ice),
    Gas(gas::Gas),
}

impl Planet {
    pub fn new(params: &SurfaceParams, face_size: u32) -> Self {
        // Pas d'un texel au centre d'une face, et fréquence la plus haute que la carte peut porter.
        let detail = Detail {
            texel: 2.0 / f64::from(face_size),
            max_frequency: f64::from(face_size) / 4.0,
        };
        match params.class {
            SurfaceClass::Rock => Self::Rock(rock::Rock::new(params, detail)),
            SurfaceClass::Ice => Self::Ice(ice::Ice::new(params, detail)),
            SurfaceClass::Gas => Self::Gas(gas::Gas::new(params, detail)),
        }
    }

    pub fn has_relief(&self) -> bool {
        !matches!(self, Self::Gas(_))
    }

    pub fn sample(&self, dir: [f64; 3]) -> Texel {
        match self {
            Self::Rock(p) => p.sample(dir),
            Self::Ice(p) => p.sample(dir),
            Self::Gas(p) => p.sample(dir),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Detail {
    pub texel: f64,
    pub max_frequency: f64,
}

pub fn mix3(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

pub fn scale3(a: [f64; 3], k: f64) -> [f64; 3] {
    a.map(|c| c * k)
}

/// `dir` déplacée par trois bruits : bords irréguliers des unités de terrain.
pub fn warp(
    dir: [f64; 3],
    frequency: f64,
    amplitude: f64,
    octaves: u32,
    limit: f64,
    salt: u64,
) -> [f64; 3] {
    std::array::from_fn(|k| {
        dir[k]
            + amplitude
                * noise::fbm(
                    dir,
                    frequency,
                    octaves,
                    limit,
                    salt.wrapping_add(31 * k as u64 + 7),
                )
    })
}
