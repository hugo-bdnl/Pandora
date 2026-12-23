//! Identifiants, `Selection`, `MessageKey`, `FileDigest` (lot P7).

use std::borrow::Cow;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ObjectId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct RegionId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct EventId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SourceId(pub u32);

/// Indice dans `data::StarCatalog`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct StarId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Selection {
    Object(ObjectId),
    Star(StarId),
}

/// Ex. `"planet"` ; sérialisé tel quel.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct CategoryId(pub String);

/// Ex. `"mass"`, `"radius"`, `"gm"`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct PropertyKey(pub String);

/// Modèle de calcul, ex. `"ias15-nbody"`, `"radius-constant-density"`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ModelId(pub String);

/// Clé i18n ; une clé lue d'un fichier est validée contre `i18n::keys::ALL` (scenario).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MessageKey(pub Cow<'static, str>);

impl CategoryId {
    /// Identifiant de catégorie depuis un texte.
    pub fn new(id: &str) -> Self {
        Self(id.to_owned())
    }
}

impl PropertyKey {
    /// Clé de grandeur depuis un texte.
    pub fn new(key: &str) -> Self {
        Self(key.to_owned())
    }
}

impl MessageKey {
    /// Clé constante du code (pas d'allocation).
    pub const fn from_static(key: &'static str) -> Self {
        Self(Cow::Borrowed(key))
    }
}

/// Clés usuelles des grandeurs (ADR-0011 : constantes de `model`, pour éviter les fautes de frappe). Les catégories
/// peuvent en déclarer d'autres ; ces trois-là sont lues par `world` (rayon publié, GM du primaire).
pub mod keys {
    /// Masse (`Unit::Kg`).
    pub const MASS: &str = "mass";
    /// Rayon moyen (`Unit::M`).
    pub const RADIUS: &str = "radius";
    /// Paramètre gravitationnel GM (`Unit::M3PerS2`).
    pub const GM: &str = "gm";
    /// Luminosité bolométrique d'une étoile (`Unit::W`), dérivée de la masse (EF-18, lot P5c).
    pub const LUMINOSITY: &str = "luminosity";
    /// Température effective d'une étoile (`Unit::K`), dérivée de la masse (EF-18, lot P5c).
    pub const EFFECTIVE_TEMPERATURE: &str = "effective_temperature";
    // Liste fermée d'ADR-0032 point 1 (E2.1) : toutes facultatives au magasin (bornes : `content::bounds`).
    /// Albédo de Bond (`Unit::Dimensionless`).
    pub const BOND_ALBEDO: &str = "bond_albedo";
    /// Surface générée d'une planète créée (ADR-0032 point 5) : provenance `Generated` (générateur, version, graine) ;
    /// valeur = température d'équilibre figée à la création (`Unit::K`, 0 sans étoile). Jamais les pixels.
    pub const SURFACE: &str = "surface";
    /// Fraction de glace en masse (`Unit::Dimensionless`). `create-body` écrit TOUJOURS les deux fractions, zéros compris.
    /// Somme glace + gaz : `Composition::check_object`.
    pub const ICE_FRACTION: &str = "ice_fraction";
    /// Fraction de gaz H/He en masse (`Unit::Dimensionless`) ; le reste après glace et gaz est de la roche.
    pub const GAS_FRACTION: &str = "gas_fraction";
    /// Période de rotation sidérale (`Unit::S`), au moins 1 s (`content::bounds::ROTATION_PERIOD_MIN_S`) ; rotation rétrograde : inclinaison > π/2.
    pub const ROTATION_PERIOD: &str = "rotation_period";
    /// Inclinaison de l'axe à la création sur le plan de l'orbite ou, sans orbite, de référence (`Unit::Rad`). Le magasin
    /// ne garde ni le centre ni le plan : `modify-body` les porte dans sa charge utile quand l'inclinaison change (CRA § 5
    /// étape 5).
    pub const OBLIQUITY: &str = "obliquity";
    /// Ascension droite ICRF du pôle de rotation (`Unit::Rad`), dans [0 ; 2π[ : ramener le résultat d'`atan2` (`]-π ; π]`)
    /// par `pandora_sim::kepler::wrap_two_pi` avant de l'écrire.
    pub const POLE_RIGHT_ASCENSION: &str = "pole_right_ascension";
    /// Déclinaison ICRF du pôle de rotation (`Unit::Rad`).
    pub const POLE_DECLINATION: &str = "pole_declination";
    /// `W₀` : angle du méridien origine à J2000 TDB (`Unit::Rad`), CRA § 5 étape 4, dans [0 ; 2π[ : ramené par
    /// `pandora_sim::kepler::wrap_two_pi` avant d'être écrit.
    pub const PRIME_MERIDIAN_J2000: &str = "prime_meridian_j2000";
    /// Clé réservée désignant l'état dynamique d'un objet dans les rapports de provenance (`state_provenance`).
    pub const STATE: &str = "state";
}

/// Empreinte d'un fichier de `data/` (data, scenario).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileDigest {
    pub path: String,
    pub sha256: [u8; 32],
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructors_wrap_their_text() {
        assert_eq!(CategoryId::new("x").0, "x");
        assert_eq!(PropertyKey::new(keys::GM).0, "gm");
        assert_eq!(MessageKey::from_static("k").0, "k");
    }
}
