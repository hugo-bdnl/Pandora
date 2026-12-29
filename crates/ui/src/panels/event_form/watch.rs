//! Surveillance des impacts visés (Q4), reliée à son événement du journal.

use std::collections::BTreeSet;

use pandora_model::EventId;

use crate::event_index::EventIndex;
use crate::ui::UiView;

/// Q4 : un tir visé créé avec la case « Mettre en pause à l'impact » cochée. Lu par le lot U3f, qui met le temps en
/// pause quand la date affichée atteint l'impact.
///
/// Revue U3, M2 : la surveillance naît « en attente » ; elle est reliée à l'événement `spawn-body` du journal (retrouvé
/// par son nom et sa date) quand l'hôte l'a accepté, et retirée si l'événement est refusé (jamais au journal),
/// ignoré, annulé ou perdu par un saut, ou si l'hôte répond `Rejected` (A-37). Seule une surveillance reliée met le
/// temps en pause.
#[derive(Debug, Clone, PartialEq)]
pub struct ImpactWatch {
    /// Nom saisi du corps créé.
    pub name: String,
    /// Date d'impact d'un tir visé ; `None` si elle est inconnue.
    pub impact_epoch_tdb_s: Option<f64>,
    /// Date de l'événement `spawn-body` (la date affichée pour « maintenant »).
    pub spawn_epoch_tdb_s: f64,
    /// Événement `spawn-body` relié ; `None` tant que l'hôte n'a pas rendu la main.
    pub event: Option<EventId>,
    /// Événements `spawn-body` de même nom déjà au journal à la création : jamais reliés.
    existing: BTreeSet<EventId>,
}

/// Écart maximal, en secondes, entre la date demandée et l'époque de l'événement retrouvé (« maintenant » se joue à
/// l'instant du monde, qui peut avoir avancé de quelques images).
const LINK_TOLERANCE_S: f64 = 86_400.0;

impl ImpactWatch {
    /// Surveillance en attente d'un événement.
    pub fn new(name: &str, spawn_epoch_tdb_s: f64, impact_epoch_tdb_s: Option<f64>) -> Self {
        Self {
            name: name.to_owned(),
            impact_epoch_tdb_s,
            spawn_epoch_tdb_s,
            event: None,
            existing: BTreeSet::new(),
        }
    }

    /// Surveillance déjà reliée à l'événement `event`.
    pub fn linked(self, event: EventId) -> Self {
        Self {
            event: Some(event),
            ..self
        }
    }

    pub(super) fn excluding(self, existing: BTreeSet<EventId>) -> Self {
        Self { existing, ..self }
    }

    /// L'événement du journal qui est ce tir : même nom, utilisateur, le plus proche de la date, pas déjà relié.
    fn find_event(&self, index: &EventIndex, claimed: &BTreeSet<EventId>) -> Option<EventId> {
        let distance = |epoch: f64| (epoch - self.spawn_epoch_tdb_s).abs();
        // Un tir refusé puis renvoyé vite sous le même nom a une autre date d'impact : comparée au bit près quand
        // l'événement la porte (une charge utile sans date d'impact n'écarte rien).
        let same_impact = |id: &EventId| match (
            self.impact_epoch_tdb_s,
            index.get(*id).and_then(|f| f.impact_epoch_tdb_s),
        ) {
            (Some(wanted), Some(found)) => wanted.to_bits() == found.to_bits(),
            _ => true,
        };
        index
            .user_spawns(&self.name)
            .iter()
            .filter(|(epoch, id)| {
                !self.existing.contains(id)
                    && !claimed.contains(id)
                    && distance(*epoch) <= LINK_TOLERANCE_S
                    && same_impact(id)
            })
            .min_by(|a, b| distance(a.0).total_cmp(&distance(b.0)))
            .map(|(_, id)| *id)
    }

    /// Surveillance mise à jour pour cette image, ou `None` si elle doit être retirée.
    pub(super) fn tracked(
        self,
        view: &UiView<'_>,
        index: &EventIndex,
        claimed: &mut BTreeSet<EventId>,
    ) -> Option<Self> {
        let alive =
            |id: EventId| index.contains(id) && !view.event_statuses.skipped.contains_key(&id);
        match self.event {
            Some(id) => alive(id).then_some(self),
            None => match self.find_event(index, claimed) {
                Some(id) => {
                    claimed.insert(id);
                    alive(id).then(|| self.linked(id))
                }
                // A-37 : une surveillance en attente le reste (un rejeu de plusieurs secondes précède parfois
                // l'événement) ; seuls un `Rejected`, `Imported` ou `GameLoaded` la retirent.
                None => Some(self),
            },
        }
    }
}
