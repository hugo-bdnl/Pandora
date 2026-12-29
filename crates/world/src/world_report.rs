//! Rapport de système côté monde (EF-66, lot A2a d'E2.2a) : prend les instantanés juste avant et juste après un
//! événement, et au départ de la partie (ou au dernier chargement) pour le rapport à la demande. Le calcul est celui que
//! l'`EventRegistry` porte (`content`) : le noyau ne nomme aucune catégorie (ENF-25).
//!
//! Lecture seule : états lus dans les polynômes, aucun pas coupé, ni état ni hachage modifiés. Rien n'entre dans la
//! partie enregistrée : après rechargement, les rapports d'avant sont absents.

use std::collections::BTreeSet;
use std::sync::Arc;

use pandora_events::{
    BodyFate, Change, Report, SYSTEM_REPORT_TITLE, SystemCause, SystemComparison, SystemMarks,
    SystemReport, SystemReporter, SystemSnapshot,
};
use pandora_model::{EventId, MessageKey, ObjectId, PropertyKey};

use crate::event_status::EventStatus;
use crate::world::World;
use crate::world_events::Processed;

/// Ce que l'événement en cours d'application demande au rapport.
pub(crate) struct Watch {
    cause: Option<SystemCause>,
    fates: Vec<(ObjectId, BodyFate)>,
    /// `Some` si et seulement si `cause` l'est.
    before: Option<SystemSnapshot>,
}

impl World {
    pub(crate) fn is_suspended(&self) -> bool {
        self.suspension.is_some()
    }

    /// Indices, dans l'état massif de la région `rank`, des objets qui portent la grandeur `key`.
    pub(crate) fn marked_indices(&self, rank: usize, key: &str) -> BTreeSet<usize> {
        let key = PropertyKey::new(key);
        self.store
            .iter()
            .filter(|o| o.properties.contains_key(&key))
            .filter_map(|o| {
                let &(r, local) = self.index.get(&o.id)?;
                (r == rank)
                    .then(|| self.engines[r].propagator.massive_index(local))
                    .flatten()
            })
            .collect()
    }

    fn system_reporter(&self) -> Option<Arc<dyn SystemReporter>> {
        self.registries.as_ref()?.events.system_reporter().cloned()
    }

    fn system_snapshot(&self, t_tdb_s: f64) -> SystemSnapshot {
        SystemSnapshot {
            t_tdb_s,
            objects: self.store.clone(),
            states: self
                .store
                .iter()
                .filter_map(|o| Some((o.id, self.local_state_of(o.id, t_tdb_s)?)))
                .collect(),
        }
    }

    /// Garde le départ de la partie (ou le dernier chargement) avant le premier événement : le monde est encore à son
    /// ancre.
    pub(crate) fn ensure_system_baseline(&mut self) {
        if self.system_baseline.is_none()
            && self.time_tdb_s == self.anchor_tdb_s()
            && self.system_reporter().is_some()
        {
            self.system_baseline = Some(Arc::new(self.system_snapshot(self.time_tdb_s)));
        }
    }

    /// À appeler avant d'appliquer les `changes` d'un événement à `t_e`, le monde y étant.
    pub(crate) fn watch_system(&self, changes: &[Change], marks: SystemMarks, t_e: f64) -> Watch {
        let cause = self
            .system_reporter()
            .and_then(|r| r.cause(changes, &marks, &self.store));
        Watch {
            cause,
            fates: marks.fates,
            before: cause.map(|_| self.system_snapshot(t_e)),
        }
    }

    /// Joint le tableau au rapport de l'événement appliqué (un événement, un rapport) et retient ses effets pour le
    /// rapport à la demande.
    pub(crate) fn conclude_system(
        &mut self,
        event: EventId,
        watch: Watch,
        processed: Processed,
    ) -> Processed {
        let Processed::Applied(report) = processed else {
            return processed;
        };
        let table = match (watch.cause, &watch.before, self.system_reporter()) {
            (Some(cause), Some(before), Some(reporter)) => {
                Some(Arc::new(reporter.report(&SystemComparison {
                    cause,
                    fates: &watch.fates,
                    before,
                    after: &self.system_snapshot(before.t_tdb_s),
                    categories: &self.categories,
                })))
            }
            _ => None,
        };
        if !watch.fates.is_empty() {
            self.system_fates.insert(event, watch.fates);
        }
        let Some(table) = table else {
            return Processed::Applied(report);
        };
        let mut report = report.unwrap_or_else(|| Report {
            title: MessageKey::from_static(SYSTEM_REPORT_TITLE),
            items: Vec::new(),
            warnings: Vec::new(),
            system: None,
        });
        report.system = Some(table);
        Processed::Applied(Some(report))
    }

    /// Rapport à la demande : du départ de la partie (ou du dernier chargement) à l'instant affiché `t_tdb_s`. Si un
    /// événement d'après cet instant est déjà appliqué (le monde est en avance sur l'affichage), le rapport va jusqu'à
    /// lui : `to_tdb_s` le dit. `None` : monde sans calcul de rapport, ou avance longue en cours (les astéroïdes mis de
    /// côté n'ont pas d'état : aucun verdict ne s'en déduit).
    pub fn system_report(&self, t_tdb_s: f64) -> Option<SystemReport> {
        if self.is_suspended() {
            return None;
        }
        let reporter = self.system_reporter()?;
        // Jamais avancé : le départ est l'instant du monde.
        let before = self.system_baseline.clone().or_else(|| {
            (self.time_tdb_s == self.anchor_tdb_s())
                .then(|| Arc::new(self.system_snapshot(self.time_tdb_s)))
        })?;
        let applied = |id: &EventId| self.statuses.get(id) == Some(&EventStatus::Applied);
        let last_applied = self
            .log
            .iter()
            .filter(|e| applied(&e.id) && e.epoch_tdb_s <= self.time_tdb_s)
            .map(|e| e.epoch_tdb_s)
            .fold(before.t_tdb_s, f64::max);
        let to_tdb_s = t_tdb_s
            .max(last_applied)
            .max(self.earliest_readable_tdb_s().unwrap_or(before.t_tdb_s))
            .min(self.time_tdb_s);
        let fates: Vec<(ObjectId, BodyFate)> = self
            .log
            .iter()
            .filter(|e| applied(&e.id) && e.epoch_tdb_s <= to_tdb_s)
            .filter_map(|e| self.system_fates.get(&e.id))
            .flatten()
            .copied()
            .collect();
        Some(reporter.report(&SystemComparison {
            cause: SystemCause::OnDemand,
            fates: &fates,
            before: &before,
            after: &self.system_snapshot(to_tdb_s),
            categories: &self.categories,
        }))
    }
}

/// Ajoute les avertissements au rapport de l'événement (en crée un s'il n'y en a pas).
pub(crate) fn merge_warnings(
    report: Option<Report>,
    warnings: Vec<&'static str>,
) -> Option<Report> {
    if warnings.is_empty() {
        return report;
    }
    let mut report = report.unwrap_or_else(|| Report {
        title: MessageKey::from_static("event-report-massive"),
        items: Vec::new(),
        warnings: Vec::new(),
        system: None,
    });
    // La fusion avec un reste a pu dire « 1PN hors domaine » : pas de doublon.
    report
        .warnings
        .retain(|k| !warnings.iter().any(|w| k.0 == *w));
    report
        .warnings
        .extend(warnings.into_iter().map(MessageKey::from_static));
    Some(report)
}
