//! Saisie d'un système isolé (spec 005 P5) : distance et direction. Un champ laissé tel que l'hôte l'a proposé n'est pas
//! envoyé : la distance minimale et la direction libre restent celles de l'événement.

use crate::creator::IsolatedPlacement;
use crate::creator::units::{AU_M, DEG_RAD};

use super::{input_text, rounded_text};

/// Textes des champs, et les valeurs proposées qu'ils suivent.
#[derive(Debug, Clone, PartialEq)]
pub struct IsolatedTexts {
    /// au.
    pub distance: String,
    /// Longitude écliptique J2000, °.
    pub longitude: String,
    /// Latitude écliptique J2000, °.
    pub latitude: String,
    /// Dernière proposition pour la masse saisie, même quand le champ est touché.
    proposed_distance: String,
    /// `None` : rien n'a encore été proposé ; vide : la longitude est saisie.
    proposed_longitude: Option<String>,
}

impl Default for IsolatedTexts {
    fn default() -> Self {
        Self {
            distance: String::new(),
            longitude: String::new(),
            latitude: "0".to_owned(),
            proposed_distance: String::new(),
            proposed_longitude: None,
        }
    }
}

/// Une distance à proposer ou à dire comme minimum, au : arrondie vers le haut, la retaper passe. La marge absorbe
/// l'arrondi de la conversion depuis les mètres.
pub(crate) fn au_ceil(metres: f64) -> f64 {
    (metres / AU_M - 1.0e-6).ceil()
}

/// Le texte saisi, s'il diffère de la proposition ; un champ vidé revient à la proposition.
fn typed<'a>(text: &'a str, proposed: &str) -> Option<&'a str> {
    (text != proposed && !text.trim().is_empty()).then_some(text)
}

impl IsolatedTexts {
    pub(crate) fn typed_distance(&self) -> Option<&str> {
        typed(&self.distance, &self.proposed_distance)
    }

    pub(crate) fn typed_longitude(&self) -> Option<&str> {
        typed(
            &self.longitude,
            self.proposed_longitude.as_deref().unwrap_or_default(),
        )
    }

    /// La direction que l'hôte retient quand le champ est vidé.
    pub(crate) fn retained_longitude(&self) -> Option<&str> {
        self.proposed_longitude
            .as_deref()
            .filter(|p| self.longitude.trim().is_empty() && !p.is_empty())
    }

    /// La distance proposée pour la masse saisie est `metres` : un champ non touché la suit, une saisie reste.
    pub(crate) fn proposing_distance(&self, metres: f64) -> Self {
        let proposal = input_text(au_ceil(metres));
        let mut next = self.clone();
        if self.distance == self.proposed_distance {
            next.distance.clone_from(&proposal);
        }
        next.proposed_distance = proposal;
        next
    }

    /// Les champs après la réponse de l'hôte : une distance imposée par la masse remplace aussi la saisie.
    pub(crate) fn following(&self, placed: &IsolatedPlacement) -> Self {
        let proposed_m = placed.minimum_distance_m.min(placed.maximum_distance_m);
        let mut next = self.proposing_distance(proposed_m);
        if placed.distance_fixed() {
            next.distance.clone_from(&next.proposed_distance);
        }
        let longitude = rounded_text(placed.longitude_rad / DEG_RAD);
        let untouched = match &self.proposed_longitude {
            None => self.longitude.is_empty(),
            Some(proposed) => !self.longitude.is_empty() && self.longitude == *proposed,
        };
        if untouched {
            next.longitude.clone_from(&longitude);
            next.proposed_longitude = Some(longitude);
        } else if self.longitude.trim().is_empty() {
            next.proposed_longitude = Some(longitude);
        } else {
            next.proposed_longitude = Some(String::new());
        }
        next
    }
}
