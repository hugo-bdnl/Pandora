//! Ce qu'une entrée sous la limite de marée devient (EF-65, `docs/physics/evenements-astres.md` § 2.1). La décision
//! dépend des catégories : elle est livrée par `content` et enregistrée dans l'`EventRegistry`, le noyau du monde n'en
//! nomme aucune (ENF-25).

use pandora_model::{ObjectId, ObjectStore};

use crate::envelope::EventKind;

/// Grandeur (1) portée par tout amas de débris : plus aucune rupture ni avertissement, `J_n = 0`.
pub const DEBRIS_PROPERTY: &str = "debris";
/// Grandeur (1) portée par un amas né d'un événement « hors modèle » (EF-59).
pub const OFF_MODEL_PROPERTY: &str = "off_model";
/// Marque d'une explosion que le modèle prévoit, mais plus tard (« avancée par vous », EF-59), sur le reste.
pub const ADVANCED_PROPERTY: &str = "advanced_by_user";
/// Marque d'un reste de supernova : le noyau, qui ne nomme aucune catégorie, n'y applique pas les avertissements des
/// corps ordinaires.
pub const REMNANT_PROPERTY: &str = "remnant";

#[derive(Debug, Clone, PartialEq)]
pub enum TidalAction {
    /// Avertissement seulement (`tidal-warning`).
    Warn,
    /// Ni rupture ni avertissement.
    Ignore,
    /// Événement de simulation à la place de l'avertissement ; sa charge utile nomme l'astre par `object`.
    Replace {
        kind: EventKind,
        payload: serde_json::Value,
    },
}

pub trait TidalPolicy: Send + Sync {
    /// Fonction pure : `secondary` est passé sous la limite de `primary`.
    fn on_entry(
        &self,
        objects: &ObjectStore,
        primary: ObjectId,
        secondary: ObjectId,
    ) -> TidalAction;
}
