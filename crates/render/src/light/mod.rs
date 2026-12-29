//! Sources de lumière (lot 2 d'E2.1, ADR-0031) : ce qu'un corps émet, la source dominante de chaque astre, les sources
//! secondaires. Aucune notion de « Soleil » par le nom : un corps émet parce qu'il PORTE une émission (`BodyDraw::emission`).
//!
//! Le rendu reçoit des grandeurs déjà tirées du magasin par `app` : il ne dépend pas de `pandora-model`.
//!
//! # Photométrie (ADR-0031 point 3 et amendement 1)
//! Tout est rapporté au Soleil mesuré : luminance V du disque = `sun_disc_mean_luminance() × rho_v(T)` ([`rho_v`]), puis
//! éclairement `E = E_soleil(d) × (luminance / luminance solaire) × (R / R_soleil)²`. Pour le Soleil non modifié les deux
//! rapports valent exactement 1 en f64 : le chemin d'E1.2 est retrouvé au bit près.

mod photometry_v;
mod received;
mod tint;

use pandora_coords::UniversePos;

pub use photometry_v::{PM13_NODES, RHO_V_MAX_K, RHO_V_MIN_K, is_extrapolated, rho_v};
pub use received::{
    BodyLights, MAX_EXACT_SECONDARIES, MAX_SECONDARY_SLOTS, ReceivedLights, dominant,
};
pub use tint::{DEBRIS_CLUSTER_GREY_REFLECTANCE, Tint, TintClass};

use crate::photometry;
use crate::stars::color;

/// Clé de la source de référence sans corps ([`LightSource::sun`] : scènes de mesure du lab et tests).
pub const REFERENCE_SUN_KEY: u64 = u64::MAX;

/// Émission d'un corps, telle que le rendu la consomme.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Emission {
    /// Luminance V moyenne du disque (cd/m²).
    pub luminance_cd_m2: f64,
    /// Température effective (K) : couleur de la source ([`crate::stars::color`]).
    pub temperature_k: f64,
    /// Blanc de référence : le Soleil non modifié éclaire et se dessine en blanc neutre (image d'E1.2, EF-51 (2)). Son point
    /// lumineux (moins de 2 px) garde la teinte de 5 772 K, comme en E1.2.
    pub reference_white: bool,
}

impl Emission {
    /// Le Soleil non modifié (5 772 K, luminance mesurée).
    pub fn sun() -> Self {
        Self {
            luminance_cd_m2: photometry::sun_disc_mean_luminance(),
            temperature_k: color::SUN_TEMPERATURE_K,
            reference_white: true,
        }
    }

    /// Étoile de température effective `temperature_k` (luminance par la table de D160, couleur du corps noir).
    pub fn star(temperature_k: f64) -> Self {
        Self {
            luminance_cd_m2: photometry::sun_disc_mean_luminance() * rho_v(temperature_k),
            temperature_k,
            reference_white: false,
        }
    }

    /// Couleur linéaire de la lumière émise, de luminance 1.
    pub fn rgb(&self) -> [f32; 3] {
        if self.reference_white {
            return [1.0; 3];
        }
        color::blackbody_srgb_linear(self.temperature_k).map(|c| c as f32)
    }

    /// Couleur `unorm8` de la source ponctuelle (passe `stars`).
    pub fn point_rgb8(&self) -> [u8; 4] {
        color::star_rgb8(Some(self.temperature_k as f32))
    }
}

/// Une source de lumière de la frame (ADR-0031 point 1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LightSource {
    /// `BodyDraw::key` du corps émetteur : départage les égalités et désigne la source au temps de lumière.
    pub key: u64,
    pub position: UniversePos,
    /// Rayon réel de la sphère émettrice (m), jamais le rayon agrandi.
    pub radius_m: f64,
    /// Luminance V moyenne du disque (cd/m²).
    pub luminance_cd_m2: f64,
    /// Couleur linéaire normalisée à une luminance 1.
    pub rgb: [f32; 3],
}

impl LightSource {
    pub fn new(key: u64, position: UniversePos, radius_m: f64, emission: &Emission) -> Self {
        Self {
            key,
            position,
            radius_m,
            luminance_cd_m2: emission.luminance_cd_m2,
            rgb: emission.rgb(),
        }
    }

    /// Le Soleil non modifié placé en `position`, sans corps (scènes de mesure du lab et tests ; jamais dans le produit).
    pub fn sun(position: UniversePos) -> Self {
        Self::new(
            REFERENCE_SUN_KEY,
            position,
            photometry::SUN_RADIUS_M,
            &Emission::sun(),
        )
    }

    /// Éclairement V (lux) d'une surface face à la source à `distance_m` de son centre, sans occultation.
    pub fn illuminance_lux(&self, distance_m: f64) -> f64 {
        let luminance = self.luminance_cd_m2 / photometry::sun_disc_mean_luminance();
        let radius = self.radius_m / photometry::SUN_RADIUS_M;
        photometry::sun_illuminance_lux(distance_m) * luminance * (radius * radius)
    }
}

#[cfg(test)]
mod tests;
