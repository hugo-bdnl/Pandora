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
    proposed_distance: String,
    proposed_longitude: String,
}

impl Default for IsolatedTexts {
    fn default() -> Self {
        Self {
            distance: String::new(),
            longitude: String::new(),
            latitude: "0".to_owned(),
            proposed_distance: String::new(),
            proposed_longitude: String::new(),
        }
    }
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
        typed(&self.longitude, &self.proposed_longitude)
    }

    /// Les champs après la réponse de l'hôte : un champ non touché suit la valeur retenue ; une distance imposée par la
    /// masse remplace aussi la saisie.
    pub(crate) fn following(&self, placed: &IsolatedPlacement) -> Self {
        let distance = input_text((placed.distance_m / AU_M).round());
        let longitude = rounded_text(placed.longitude_rad / DEG_RAD);
        let follows = |text: &str, proposed: &str| text == proposed;
        let mut next = self.clone();
        if placed.distance_fixed() || follows(&self.distance, &self.proposed_distance) {
            next.distance.clone_from(&distance);
            next.proposed_distance = distance;
        }
        if follows(&self.longitude, &self.proposed_longitude) {
            next.longitude.clone_from(&longitude);
            next.proposed_longitude = longitude;
        }
        next
    }
}
