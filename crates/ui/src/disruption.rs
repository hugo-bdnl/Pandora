//! Ce que l'hôte fournit pour « Forcer la rupture » (EF-65, EF-59) : quel astre l'offre, et la prévision du moteur.
//! L'interface ne calcule rien : `app` remplit ces valeurs depuis `content::events::disruption`.

use pandora_model::ObjectId;

/// Pourquoi le moteur ne prévoit rien.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForecastError {
    /// La région de l'astre n'est pas au niveau N-corps.
    RequiresNBody,
    /// Autre refus du moteur (astre sans masse ou sans rayon, astre disparu).
    Unavailable,
}

/// Résultat d'une rupture forcée, tel que le moteur l'appliquerait à la date affichée.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ForecastView {
    /// 1 ou 2 amas.
    pub clusters: u8,
    pub off_model: bool,
}

/// Prévision pour un astre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Forecast {
    pub object: ObjectId,
    pub outcome: Result<ForecastView, ForecastError>,
}

/// Donné à `Ui` avant l'image.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DisruptionFeed {
    /// Astre sélectionné, s'il peut être rompu.
    pub offered: Option<ObjectId>,
    /// Prévision de l'astre du formulaire ouvert.
    pub forecast: Option<Forecast>,
}

/// Le moteur ignore une rupture quand la région ne peut plus porter les corps qu'elle demande, sous le motif technique
/// `sim-invalid` : son texte (`sim` : « au plus … corps massifs ») est le seul signe. Un test d'`app` le tient aligné.
pub fn is_body_limit(key: &str, args: &[(String, String)]) -> bool {
    key == pandora_i18n::keys::sim::INVALID
        && args.iter().any(|(name, value)| {
            name == "detail" && value.contains("au plus") && value.contains("corps massifs")
        })
}
