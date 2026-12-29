//! Rapports d'événement (lot U3f, plan U3 § 2.6, EF-19, EF-26 à EF-30, Q4).
//!
//! `ReportsState` garde les rapports reçus (256 au plus) et les rend visibles seulement quand la date affichée atteint
//! l'époque de leur événement : le monde calcule jusqu'à 32 jours d'avance, le bilan d'un impact ne doit pas précéder
//! l'impact à l'écran. Un rapport réémis (rejeu) remplace l'ancien ; celui d'un événement qui a quitté le journal est
//! retiré. Aucune fenêtre ne s'ouvre seule : le bandeau (« Voir le rapport ») et le journal y mènent. `pause_at_impact` met le
//! temps en pause à l'impact d'un corps créé avec la case cochée (Q4).

pub mod model;

use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeMap, BTreeSet};
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use pandora_events::{Report, SystemReport};
use pandora_i18n::Catalog;
use pandora_i18n::keys::{events as event_keys, supernova as supernova_keys, ui};
use pandora_model::EventId;

pub(crate) use self::model::parties;
pub use self::model::{ReportModel, ReportRow, model};
use crate::command::UiCommand;
use crate::event_index::EventIndex;
use crate::panels::event_form::ImpactWatch;
use crate::panels::supernova_report;
use crate::panels::system_report::{self, state::SystemState};
use crate::panels::{events, inspector};
use crate::ui::UiView;

/// Nombre maximal de rapports gardés.
const MAX_REPORTS: usize = 256;
/// Largeur initiale de la fenêtre, points.
const WINDOW_WIDTH: f32 = 520.0;
/// Position initiale, points : à droite du panneau « Événements » (largeur, marges et espace), un cran plus bas et plus
/// à droite que le formulaire. La fenêtre reste déplaçable. Sans cela, egui la pose en haut à gauche, sous le panneau
/// « Événements » qui cache son titre et ses premières lignes (constat de la revue à l'écran d'U3g).
const WINDOW_POS: [f32; 2] = [events::PANEL_WIDTH + 56.0, 76.0];

/// Rapports retenus, rapport affiché, et pauses à l'impact déjà émises.
#[derive(Debug, Default, PartialEq)]
pub struct ReportsState {
    held: BTreeMap<EventId, Report>,
    /// Événements vus au moins une fois dans le journal : l'un d'eux absent ensuite a quitté le journal.
    known: BTreeSet<EventId>,
    open: Option<EventId>,
    /// Corps créés (événement `spawn-body`) dont la pause à l'impact a été émise depuis la dernière approche.
    pause_fired: BTreeSet<EventId>,
    /// Événements dont le journal attend un rapport de système (`content::system_report::expected_cause`).
    expected: Arc<BTreeSet<EventId>>,
    /// Tableaux avant / après et rapport à la demande.
    system: SystemState,
}

/// Vrai quand la date affichée a atteint l'époque de l'événement, ou quand cette époque est inconnue, et que l'hôte ne
/// l'ignore pas.
fn is_released(view: &UiView<'_>, index: &EventIndex, id: EventId) -> bool {
    !view.event_statuses.skipped.contains_key(&id)
        && index.get(id).is_none_or(|e| e.epoch_tdb_s <= view.t_tdb_s)
}

impl ReportsState {
    /// À appeler à chaque image, avant le dessin : range les rapports des notices, retire ceux dont l'événement a
    /// quitté le journal, ferme la fenêtre d'un rapport qui n'est plus visible.
    pub fn update(&mut self, view: &UiView<'_>, index: &EventIndex) {
        self.ingest(index, view);
        self.drop_gone(index);
        if self.open.is_some_and(|id| !self.is_shown(view, index, id)) {
            self.open = None;
        }
    }

    fn ingest(&mut self, index: &EventIndex, view: &UiView<'_>) {
        let mut latest: BTreeMap<EventId, &Report> = BTreeMap::new();
        for notice in view.notices {
            // Vu au journal une fois, puis absent : l'événement a été annulé, sa ligne s'en va (rapport ou non).
            if let Some(id) = notice.event.filter(|id| index.contains(*id)) {
                self.known.insert(id);
            }
            if let (Some(report), Some(id)) = (&notice.report, notice.event) {
                latest.insert(id, report);
            }
        }
        for (id, report) in latest {
            if index.contains(id) {
                self.known.insert(id);
            } else if self.known.contains(&id) {
                continue;
            }
            if self.held.get(&id) != Some(report) {
                self.held.insert(id, report.clone());
            }
        }
        // Un rapport rangé à sa réception (`hold`) est lui aussi vu au journal.
        let logged = self.held.keys().copied().filter(|id| index.contains(*id));
        self.known.extend(logged);
        while self.held.len() > MAX_REPORTS {
            self.evict_one(index);
        }
    }

    /// Range un rapport dès sa réception : sa notice peut quitter la file du bandeau avant l'image suivante.
    pub fn hold(&mut self, event: EventId, report: &Report) {
        self.held.insert(event, report.clone());
    }

    /// L'événement, vu au journal, l'a quitté (annulation, rejeu).
    pub(crate) fn is_gone(&self, event: EventId, index: &EventIndex) -> bool {
        self.known.contains(&event) && !index.contains(event)
    }

    /// Retire un rapport, le plus ancien de la première classe non vide : impact d'un corps du catalogue (ils arrivent
    /// par centaines), marée, autre rapport sans tableau, impact (revue U3, mineur 6), et les tableaux de système en
    /// dernier.
    fn evict_one(&mut self, index: &EventIndex) {
        let class = |id: &EventId, r: &Report| {
            if r.system.is_some() {
                4
            } else if index.get(*id).is_some_and(|e| e.catalog_projectile) {
                0
            } else if r.title.0 == event_keys::REPORT_TIDAL {
                1
            } else if r.title.0 != event_keys::REPORT_IMPACT {
                2
            } else {
                3
            }
        };
        let gone = self.held.iter().min_by_key(|(id, r)| class(id, r));
        if let Some(id) = gone.map(|(id, _)| *id) {
            self.held.remove(&id);
        }
    }

    fn drop_gone(&mut self, index: &EventIndex) {
        let gone: Vec<EventId> = self
            .held
            .keys()
            .copied()
            .filter(|id| !index.contains(*id) && self.known.contains(id))
            .collect();
        for id in gone {
            self.held.remove(&id);
        }
    }

    /// Ouvre le dernier rapport d'impact visible daté de `since_tdb_s` ou après, hors corps du catalogue : la mise en
    /// scène de la démonstration (EF-30). Aucun rapport ne s'ouvre seul.
    pub fn open_impact_since(&mut self, view: &UiView<'_>, index: &EventIndex, since_tdb_s: f64) {
        let found = self.held.iter().rev().find(|(id, report)| {
            report.title.0 == event_keys::REPORT_IMPACT
                && is_released(view, index, **id)
                && index
                    .get(**id)
                    .is_some_and(|e| !e.catalog_projectile && e.epoch_tdb_s >= since_tdb_s)
        });
        if let Some((id, _)) = found {
            self.open = Some(*id);
        }
    }

    fn is_shown(&self, view: &UiView<'_>, index: &EventIndex, id: EventId) -> bool {
        self.held.contains_key(&id) && is_released(view, index, id)
    }

    /// Oublie tout : le monde a été remplacé, et ses numéros d'événement peuvent resservir.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Événements dont un rapport de système est attendu : perdu, il est dit « non disponible » (EF-62 (4)).
    pub fn set_expected(&mut self, expected: Arc<BTreeSet<EventId>>) {
        self.expected = expected;
    }

    pub(crate) fn expects(&self, id: EventId) -> bool {
        self.expected.contains(&id)
    }

    /// Ouvre le rapport à la demande, à la place du rapport d'un événement.
    pub fn show_on_demand(&mut self, report: Arc<SystemReport>) {
        self.open = None;
        self.system.open_on_demand(report);
    }

    /// Rapport à la demande affiché.
    pub fn on_demand(&self) -> Option<&Arc<SystemReport>> {
        self.system.on_demand.as_ref()
    }

    /// Nombre de mises en forme d'un tableau depuis la création (test de coût).
    pub fn table_builds(&self) -> u32 {
        self.system.builds()
    }

    /// Condensé des rapports gardés (événement et titre) : change quand un rapport arrive ou part.
    pub(crate) fn fingerprint(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        for (id, report) in &self.held {
            (id.0, report.title.0.as_ref()).hash(&mut hasher);
        }
        // L'adresse suffit : l'ensemble est remplacé, jamais modifié.
        Arc::as_ptr(&self.expected).hash(&mut hasher);
        hasher.finish()
    }

    /// Rapport retenu pour `id`, visible ou non.
    pub fn report(&self, id: EventId) -> Option<&Report> {
        self.held.get(&id)
    }

    pub fn is_held(&self, id: EventId) -> bool {
        self.held.contains_key(&id)
    }

    pub fn held_count(&self) -> usize {
        self.held.len()
    }

    /// Événements dont le rapport est visible : à publier pour les boutons « Voir le rapport ».
    pub fn released_ids(&self, view: &UiView<'_>, index: &EventIndex) -> BTreeSet<EventId> {
        self.held
            .keys()
            .copied()
            .filter(|id| is_released(view, index, *id))
            .collect()
    }

    /// Événement dont la fenêtre est ouverte.
    pub fn open_event(&self) -> Option<EventId> {
        self.open
    }

    pub fn close(&mut self) {
        self.open = None;
    }

    /// Lit la demande « Voir le rapport » (journal ou bandeau) et ouvre la fenêtre si le rapport est visible.
    pub fn take_request(&mut self, ctx: &egui::Context, view: &UiView<'_>, index: &EventIndex) {
        if let Some(id) = events::take_report_request(ctx)
            && self.is_shown(view, index, id)
        {
            self.open = Some(id);
            self.system.on_demand = None;
        }
    }

    /// Q4 : `Pause(true)` une seule fois quand la date affichée atteint l'impact d'un corps créé avec la case cochée.
    /// Un retour arrière avant l'impact réarme la pause ; une pause déjà en cours n'en émet pas d'autre. Seule une
    /// surveillance reliée à son événement `spawn-body` (accepté par l'hôte, M2) peut mettre en pause.
    pub fn pause_at_impact(
        &mut self,
        watches: &[ImpactWatch],
        view: &UiView<'_>,
    ) -> Vec<UiCommand> {
        let mut pause = false;
        for watch in watches {
            let (Some(epoch), Some(event)) = (watch.impact_epoch_tdb_s, watch.event) else {
                continue;
            };
            if view.t_tdb_s < epoch {
                self.pause_fired.remove(&event);
            } else if self.pause_fired.insert(event) && !view.paused {
                pause = true;
            }
        }
        if pause {
            vec![UiCommand::Pause(true)]
        } else {
            Vec::new()
        }
    }
}

fn draw(ui: &mut egui::Ui, m: &ReportModel, catalog: &Catalog) -> bool {
    heading(ui, m);
    if m.rows.is_empty() {
        ui.label(catalog.tr(ui::REPORT_NO_ITEMS, &[]));
    }
    quantities(ui, m, catalog);
    ui.separator();
    ui.button(catalog.tr(ui::REPORT_CLOSE, &[])).clicked()
}

pub(crate) fn heading(ui: &mut egui::Ui, m: &ReportModel) {
    if let Some(parties) = &m.parties {
        ui.strong(parties);
    }
    ui.label(egui::RichText::new(&m.heading).weak());
}

/// Grandeurs de l'événement, leurs sources et ses mentions.
fn quantities(ui: &mut egui::Ui, m: &ReportModel, catalog: &Catalog) {
    values(ui, m, catalog);
    if !m.warnings.is_empty() {
        ui.separator();
        warnings(ui, m, catalog);
    }
}

/// Grandeurs de l'événement et leurs sources.
pub(crate) fn values(ui: &mut egui::Ui, m: &ReportModel, catalog: &Catalog) {
    if !m.rows.is_empty() {
        egui::Grid::new(("ui-report-grid", m.event.0))
            .num_columns(3)
            .striped(true)
            .show(ui, |ui| {
                for key in [
                    ui::REPORT_COL_QUANTITY,
                    ui::REPORT_COL_VALUE,
                    ui::REPORT_COL_SOURCE,
                ] {
                    ui.strong(catalog.tr(key, &[]));
                }
                ui.end_row();
                for row in &m.rows {
                    ui.label(&row.label);
                    ui.label(egui::RichText::new(&row.value).strong());
                    ui.label(
                        egui::RichText::new(&row.badge).color(inspector::badge_color(row.kind)),
                    );
                    ui.end_row();
                }
            });
        egui::CollapsingHeader::new(catalog.tr(ui::REPORT_SOURCES, &[]))
            .id_salt(("ui-report-sources", m.event.0))
            .show(ui, |ui| {
                for row in &m.rows {
                    ui.label(format!("{} : {}", row.label, row.detail));
                }
            });
    }
}

pub(crate) fn warnings(ui: &mut egui::Ui, m: &ReportModel, catalog: &Catalog) {
    ui.strong(catalog.tr(ui::REPORT_WARNINGS, &[]));
    for warning in &m.warnings {
        ui.label(format!("• {warning}"));
    }
}

/// Fenêtre « Rapport » : ouvre une demande en attente, dessine le rapport ouvert, se ferme au clic.
pub fn show(
    ctx: &egui::Context,
    state: &mut ReportsState,
    view: &UiView<'_>,
    index: &EventIndex,
    catalog: &Catalog,
) -> Vec<UiCommand> {
    state.take_request(ctx, view, index);
    system_report::show_on_demand(ctx, &mut state.system, view, index, catalog);
    let Some(id) = state.open else {
        return Vec::new();
    };
    let Some(report) = state.held.get(&id) else {
        return Vec::new();
    };
    let m = model(id, report, view, catalog);
    let mut open = true;
    let mut close = false;
    if report.title.0 == supernova_keys::REPORT {
        let system = report.system.as_ref();
        if supernova_report::window(ctx, &mut state.system, &m, system, view, catalog) {
            state.close();
        }
        return Vec::new();
    }
    if let Some(report) = &report.system {
        let above = |ui: &mut egui::Ui| quantities(ui, &m, catalog);
        let frame = |ui: &mut egui::Ui| heading(ui, &m);
        let system = &mut state.system;
        let id = "ui-report-system-window";
        if system_report::window(
            ctx, system, id, &m.title, report, view, catalog, frame, above,
        ) {
            state.close();
        }
        return Vec::new();
    }
    egui::Window::new(&m.title)
        .id(egui::Id::new("ui-report-window"))
        .default_pos(WINDOW_POS)
        // Au-dessus du bandeau de notices et du panneau « Événements » (premier plan), créée après eux.
        .order(egui::Order::Foreground)
        .open(&mut open)
        .default_width(WINDOW_WIDTH)
        .show(ctx, |ui| close = draw(ui, &m, catalog));
    if !open || close {
        state.close();
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_state_starts_with_nothing_held_or_open() {
        let state = ReportsState::default();
        assert_eq!(state.held_count(), 0);
        assert_eq!(state.open_event(), None);
    }
}
