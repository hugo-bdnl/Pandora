//! Catégorie `star` (lot P5a : corps massif du système solaire, GM obligatoire).

/// Identifiant de la catégorie `star` : les relations stellaires (EF-18) s'appliquent à ses objets.
pub const STAR_ID: &str = "star";

super::massive_category!(Star, "star", "category-star");
