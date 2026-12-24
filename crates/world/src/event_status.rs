//! Statut des événements du journal et raison d'un événement ignoré (ADR-0021 règle 6, lot P5a).

use crate::error::WorldError;

/// Pourquoi un événement a été ignoré : clé i18n et arguments, tels que `message_key` / `message_args` de l'erreur
/// d'origine (`EventError`, `WorldError`) ou de la clé propre `world-event-massive-unsupported`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkipReason {
    pub key: &'static str,
    pub args: Vec<(String, String)>,
}

impl SkipReason {
    pub(crate) fn of(e: &WorldError) -> Self {
        Self {
            key: e.message_key(),
            args: e.message_args(),
        }
    }

    pub(crate) fn massive_unsupported(event: u64) -> Self {
        Self {
            key: MASSIVE_UNSUPPORTED_KEY,
            args: vec![("event".to_owned(), event.to_string())],
        }
    }
}

/// Clé du motif « événement sur un corps massif, pas encore supporté » (lot P5b).
pub const MASSIVE_UNSUPPORTED_KEY: &str = "world-event-massive-unsupported";

/// Statut d'un événement du journal, tenu par le monde (pas dans les snapshots : le préfixe restauré est inchangé,
/// ceux de clé > curseur sont effacés).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EventStatus {
    /// Pas encore atteint par le curseur.
    Pending,
    /// Appliqué à son instant.
    Applied,
    /// Devenu inapplicable : reste au journal, l'état est celui d'avant lui, le curseur est passé.
    Skipped(SkipReason),
}

/// Ce que le rappel d'un rejeu rend après chaque tranche (ADR-0021 règles 9 et 10) : `compute_s` est la durée murale
/// mesurée par l'appelant (l'hôte est le seul à lire l'heure, exemption D5), `stop` demande l'arrêt entre deux tranches.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ReplaySlice {
    pub compute_s: f64,
    pub stop: bool,
}

/// Ce qu'un saut de date perdrait (D57) : de quoi nommer la perte dans la notice de confirmation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct JumpLoss {
    /// Événements du journal déjà traités (appliqués ou ignorés).
    pub applied_events: usize,
    /// Événements du journal pas encore atteints (planifiés).
    pub pending_events: usize,
    /// Objets ajoutés à l'exécution (identifiant >= `FIRST_RUNTIME_OBJECT_ID`).
    pub runtime_objects: usize,
    /// Régions créées à l'exécution (ADR-0030 point 4).
    pub created_regions: usize,
}

impl JumpLoss {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}
