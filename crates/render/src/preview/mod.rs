//! Aperçu d'orbite du créateur d'astres (EF-49, D155) : ligne pointillée le long de l'orbite de l'astre saisi et
//! emplacement où il sera posé. Dessiné par la passe `overlay` dans la couche de glyphes (valeurs d'affichage, composée
//! APRÈS l'exposition) : sans effet sur l'exposition automatique ni sur le bloom ; la profondeur des corps opaques est
//! testée, jamais écrite. Sans aperçu : ni primitive, ni écriture de tampon, ni passe.
//!
//! La géométrie est entièrement calculée en f64 dans le repère de la caméra (`curve`) puis envoyée au GPU en pixels :
//! la précision ne dépend ni de la distance à l'origine ni de l'échelle de l'orbite.

pub mod curve;
pub(crate) mod renderer;

use std::sync::Arc;

use pandora_coords::UniversePos;

/// Aperçu à dessiner, centre déjà résolu dans la scène affichée.
#[derive(Debug, Clone, PartialEq)]
pub struct PreviewDraw {
    /// Change à chaque nouvelle géométrie (`points_from_centre_m`).
    pub revision: u64,
    pub centre: UniversePos,
    /// Vrai : la ligne est une boucle (orbite) ; faux : elle s'arrête à ses extrémités (visiteur).
    pub closed: bool,
    /// Ligne en repère du monde, relative au centre ; vide sans orbite. Les points doivent échantillonner la
    /// courbe de façon régulière (par exemple en anomalie excentrique) : le rendu l'interpole entre eux.
    pub points_from_centre_m: Arc<[[f64; 3]]>,
    pub body_from_centre_m: [f64; 3],
    pub body_radius_m: f64,
}
