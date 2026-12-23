//! Contrat de l'aperçu d'orbite du créateur entre l'interface et le rendu (EF-49). Types seuls ici : la version de
//! l'interface, qui les remplit, remplace ce fichier à la réunion des branches.

use std::sync::Arc;

use pandora_model::ObjectId;

/// Centre de l'orbite, lu à chaque image dans la scène affichée.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PreviewCentre {
    Body(ObjectId),
    /// Barycentre des deux corps, pondéré par leurs GM.
    Pair(ObjectId, ObjectId),
    Fixed([f64; 3]),
}

#[derive(Debug, Clone, PartialEq)]
pub struct OrbitPreview {
    /// Change à chaque nouvelle géométrie.
    pub revision: u64,
    pub centre: PreviewCentre,
    /// Ligne fermée, repère du monde ; vide sans orbite.
    pub points_from_centre_m: Arc<[[f64; 3]]>,
    pub body_from_centre_m: [f64; 3],
    pub body_radius_m: f64,
}
