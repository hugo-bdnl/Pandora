//! Clés de texture des corps réels, par numéro Horizons (ADR-0032 point 4) : le nom d'un astre ne choisit jamais son
//! aspect. Les clés sont celles des textures et des définitions d'atmosphère et d'anneaux du rendu.

/// `(numéro Horizons, clé)`. Les numéros `4` à `9` sont ceux des corps de la scène d'E1.1 (GM de système,
/// `data/bodies/bodies.json`), remplacés par les planètes `499` à `999` avec les sous-systèmes.
const TEXTURE_KEYS: [(&str, &str); 32] = [
    ("10", "sun"),
    ("199", "mercury"),
    ("299", "venus"),
    ("399", "earth"),
    ("301", "moon"),
    ("4", "mars"),
    ("499", "mars"),
    ("5", "jupiter"),
    ("599", "jupiter"),
    ("6", "saturn"),
    ("699", "saturn"),
    ("7", "uranus"),
    ("799", "uranus"),
    ("8", "neptune"),
    ("899", "neptune"),
    ("9", "pluto"),
    ("999", "pluto"),
    ("1;", "ceres"),
    ("2;", "pallas"),
    ("4;", "vesta"),
    ("501", "io"),
    ("502", "europa"),
    ("503", "ganymede"),
    ("504", "callisto"),
    ("606", "titan"),
    ("705", "miranda"),
    ("701", "ariel"),
    ("702", "umbriel"),
    ("703", "titania"),
    ("704", "oberon"),
    ("801", "triton"),
    ("901", "charon"),
];

/// Clé de texture du corps réel de numéro Horizons `horizons_id` ; `None` : numéro inconnu.
pub fn texture_key(horizons_id: &str) -> Option<&'static str> {
    TEXTURE_KEYS
        .iter()
        .find(|(id, _)| *id == horizons_id)
        .map(|(_, key)| *key)
}

/// `true` si `key` désigne la texture d'un corps réel.
pub fn is_texture_key(key: &str) -> bool {
    TEXTURE_KEYS.iter().any(|(_, k)| *k == key)
}
