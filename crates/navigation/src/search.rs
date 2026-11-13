//! Recherche de corps par nom (lot U1d ; signatures posées par U1a, corps `unimplemented!`).

use pandora_model::ObjectId;

/// Longueur maximale d'une requête, en caractères (entrée utilisateur validée à la frontière).
pub const MAX_QUERY_CHARS: usize = 64;
/// Nombre maximal de résultats.
pub const MAX_HITS: usize = 8;

/// Un objet cherchable et ses noms (ex. `["Saturn", "Saturne"]`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchEntry {
    pub id: ObjectId,
    pub names: Vec<String>,
}

/// Qualité de correspondance, dans l'ordre de classement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MatchKind {
    Exact,
    Prefix,
    WordPrefix,
    Substring,
}

/// Un résultat de recherche.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchHit {
    pub id: ObjectId,
    pub matched_name: String,
    pub kind: MatchKind,
}

/// Index de noms normalisés, précalculés.
#[derive(Debug, Clone)]
pub struct SearchIndex {
    _private: (),
}

impl SearchIndex {
    pub fn new(_entries: Vec<SearchEntry>) -> Self {
        unimplemented!("U1d")
    }

    /// Au plus `MAX_HITS`, un résultat par objet (meilleur nom), ordre total : type, longueur du nom, `ObjectId`.
    pub fn query(&self, _text: &str) -> Vec<SearchHit> {
        unimplemented!("U1d")
    }
}

/// Minuscules, lettres latines accentuées ramenées à leur base, ponctuation en espace, espaces réduits.
pub fn fold(_text: &str) -> String {
    unimplemented!("U1d")
}
