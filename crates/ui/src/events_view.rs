//! Types de vue des événements transmis par `app` (A-21, lot U3a) : journal, statuts, limites, préréglages, date.
//! `ui` ne dépend ni de `world`, ni de `content`, ni de `sim` : `app` remplit ces valeurs depuis ces crates.

use std::collections::BTreeMap;

use pandora_events::EventKey;
use pandora_model::{EventId, MessageKey};

/// Curseur du journal et événements ignorés ; le motif est une clé traduite par l'UI.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EventStatusesView {
    /// Clé du dernier événement traité ; `None` : aucun. Clé <= curseur : traité.
    pub applied: Option<EventKey>,
    /// A-44, EF-31b : clé du dernier événement antérieur à la partie chargée ; clé <= ce repère : historique, non
    /// annulable. `None` : aucune partie chargée (ou aucun événement historique).
    pub history_until: Option<EventKey>,
    pub skipped: BTreeMap<EventId, SkipView>,
}

/// Motif d'un événement ignoré (`SkipReason` côté `world`).
#[derive(Debug, Clone, PartialEq)]
pub struct SkipView {
    pub key: MessageKey,
    pub args: Vec<(String, String)>,
}

/// Bornes des formulaires, remplies par `app` depuis `content::bounds`, `spawn::MASSIVE_THRESHOLD_KG`, `sim::aim` et
/// `content::stellar` (test d'égalité d2, lot U3d). `Default` : valeurs provisoires d'U3a, toutes nulles (aucun
/// formulaire n'existe encore) ; `app` les remplace en U3d.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct EventLimits {
    pub mass_max_kg: f64,
    pub massive_mass_min_kg: f64,
    pub radius_max_m: f64,
    pub position_max_m: f64,
    pub speed_max_m_per_s: f64,
    pub massive_threshold_kg: f64,
    pub impact_parameter_max: f64,
    pub aim_span_max_s: f64,
    /// Domaine de validité de la relation masse-rayon stellaire, en masses solaires.
    pub star_domain_solar: (f64, f64),
    pub solar_mass_kg: f64,
    pub name_max_chars: usize,
}

/// Type de corps créé (EF-21).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpawnKindView {
    Meteor,
    Asteroid,
    Planet,
    Star,
}

/// Préréglage d'un type de corps (§ 2.4 du plan U3).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpawnPreset {
    pub kind: SpawnKindView,
    pub mass_kg: f64,
    pub radius_m: f64,
}

/// Résultat de la lecture d'une date UTC saisie (mêmes règles que `JumpUtc`).
#[derive(Debug, Clone, PartialEq)]
pub enum DateInput {
    Tdb(f64),
    /// Texte mal formé.
    Format,
    /// Hors de la plage des éphémérides ; bornes en UTC, prêtes à afficher.
    OutOfRange {
        min: String,
        max: String,
    },
    /// Après la borne de simulation (TX-33).
    BeyondLimit,
    /// Date inexistante (30 février, ...).
    Invalid,
}

impl EventStatusesView {
    /// L'événement de cette clé précède-t-il la partie chargée ?
    pub fn is_historical(&self, key: EventKey) -> bool {
        self.history_until.is_some_and(|until| key <= until)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_statuses_are_empty() {
        let statuses = EventStatusesView::default();
        assert!(statuses.applied.is_none() && statuses.skipped.is_empty());
    }
}
