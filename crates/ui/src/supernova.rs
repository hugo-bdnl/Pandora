//! Ce que l'hôte fournit pour « Forcer une supernova » (EF-56) : quelle étoile l'offre, et la prévision du moteur.
//! L'interface ne calcule rien : `app` remplit ces valeurs depuis `content::events::supernova`.

use pandora_model::ObjectId;

/// Ce que le formulaire demande au moteur.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Request {
    pub object: ObjectId,
    /// `None` : la graine proposée par le moteur.
    pub seed: Option<u64>,
    /// Vitesse saisie par l'utilisateur ; `None` : celle du tirage.
    pub speed_m_per_s: Option<f64>,
    /// Direction saisie (non normée, non nulle) ; `None` : celle du tirage.
    pub direction: Option<[f64; 3]>,
}

/// Nature du reste attendu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemnantNature {
    NeutronStar,
    BlackHole,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RemnantView {
    pub nature: RemnantNature,
    /// En masses solaires.
    pub mass_solar: f64,
    pub radius_m: f64,
}

/// Impulsion telle qu'elle s'appliquera.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KickView {
    pub speed_m_per_s: f64,
    pub direction: [f64; 3],
}

/// Une supernova telle que le moteur l'appliquerait à la date affichée.
#[derive(Debug, Clone, PartialEq)]
pub struct ForecastView {
    /// `None` : l'étoile est entièrement détruite.
    pub remnant: Option<RemnantView>,
    /// `None` : pas de reste, donc pas d'impulsion.
    pub kick: Option<KickView>,
    /// Clés des mentions du rapport à venir, dans l'ordre du moteur.
    pub mentions: Vec<&'static str>,
}

/// Pourquoi le moteur refuse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForecastError {
    /// La région de l'étoile n'est pas au niveau N-corps.
    RequiresNBody,
    /// L'étoile serait détruite et elle est seule de son système.
    LastMassive,
    SpeedOutOfRange,
    Unavailable,
}

/// Réponse de l'hôte à une [`Request`].
#[derive(Debug, Clone, PartialEq)]
pub struct Forecast {
    pub request: Request,
    /// Graine employée.
    pub seed: u64,
    pub outcome: Result<ForecastView, ForecastError>,
}

/// Donné à `Ui` avant l'image.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SupernovaFeed {
    /// Étoile sélectionnée, si elle peut exploser.
    pub offered: Option<ObjectId>,
    /// Réponse à la demande du formulaire ouvert.
    pub forecast: Option<Forecast>,
    /// Astre sélectionné au-delà de la limite de la caméra (PO-4) : calculé, mais pas visitable.
    pub out_of_reach: Option<ObjectId>,
}
