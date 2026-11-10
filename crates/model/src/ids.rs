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
