//! Panneau « Événements » (lot U3, U3e) : onglet « Créer » (types d'événement, `event_form::chooser`) et onglet
//! « Journal » (`journal`). Le panneau n'applique rien : il rend des `UiCommand`.
//!
//! Contrat avec le rapport d'impact (U3f) : `publish_report_ids` annonce chaque image les événements dont l'interface
//! garde un rapport (le bouton « Voir le rapport » n'apparaît que pour eux) ; un clic dépose une demande que
//! `take_report_request` rend une fois.

pub mod journal;

use std::collections::BTreeSet;

use pandora_i18n::Catalog;
use pandora_i18n::keys::ui as keys;
use pandora_model::EventId;

use crate::command::UiCommand;
use crate::panels::event_form;
use crate::ui::UiView;

use self::journal::{JournalIndex, Pair};

/// Largeur du panneau, points.
pub(crate) const PANEL_WIDTH: f32 = 560.0;
/// Décalage sous la barre de recherche, points.
pub(crate) const TOP_OFFSET: f32 = 52.0;
/// Marge au bord de la fenêtre, points.
pub(crate) const MARGIN: f32 = 8.0;
/// Hauteur laissée libre sous le panneau (barre du temps et vue), points.
pub(crate) const BOTTOM_RESERVE: f32 = 190.0;
/// Hauteur minimale de la zone défilante du journal, points.
const MIN_LIST_HEIGHT: f32 = 120.0;

/// Onglet affiché.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Create,
    Journal,
}

/// État du panneau des événements : ouvert ou fermé, onglet, index du journal, groupes dépliés.
#[derive(Debug, Default, PartialEq)]
pub struct EventsPanelState {
    open: bool,
    tab: Tab,
    index: JournalIndex,
    expanded: BTreeSet<Pair>,
}

impl EventsPanelState {
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Un autre panneau prend la place de celui-ci.
    pub(crate) fn close(&mut self) {
        self.open = false;
    }

    pub fn tab(&self) -> Tab {
        self.tab
    }
}

fn report_ids_id() -> egui::Id {
    egui::Id::new("pandora-ui-report-ids")
}

fn report_request_id() -> egui::Id {
    egui::Id::new("pandora-ui-report-request")
}

/// U3f : événements dont un rapport est gardé ; à appeler à chaque image, avant `events::show`.
pub fn publish_report_ids(ctx: &egui::Context, ids: BTreeSet<EventId>) {
    ctx.data_mut(|data| data.insert_temp(report_ids_id(), ids));
}

fn report_ids(ctx: &egui::Context) -> BTreeSet<EventId> {
    ctx.data(|data| data.get_temp(report_ids_id()))
        .unwrap_or_default()
}

/// Demande l'ouverture du rapport d'un événement (clic sur « Voir le rapport »).
pub fn request_report(ctx: &egui::Context, id: EventId) {
    ctx.data_mut(|data| data.insert_temp(report_request_id(), Some(id)));
}

/// U3f : lit et efface la demande d'ouverture d'un rapport.
pub fn take_report_request(ctx: &egui::Context) -> Option<EventId> {
    ctx.data_mut(|data| {
        let request: Option<EventId> = data.get_temp(report_request_id()).flatten();
        if request.is_some() {
            data.insert_temp(report_request_id(), None::<EventId>);
        }
        request
    })
}

/// Bouton « Événements » de la barre du haut : ouvre ou ferme le panneau.
pub fn top_button(ui: &mut egui::Ui, state: &mut EventsPanelState, catalog: &Catalog) {
    let button = ui
        .selectable_label(state.open, catalog.tr(keys::EVENTS_BUTTON, &[]))
        .on_hover_text(catalog.tr(keys::EVENTS_BUTTON_HINT, &[]));
    if button.clicked() {
        state.open = !state.open;
    }
}

fn tabs(ui: &mut egui::Ui, state: &mut EventsPanelState, catalog: &Catalog) -> bool {
    let mut close = false;
    ui.horizontal(|ui| {
        ui.heading(catalog.tr(keys::EVENTS_TITLE, &[]));
        for (tab, key) in [
            (Tab::Create, keys::EVENTS_TAB_CREATE),
            (Tab::Journal, keys::EVENTS_TAB_JOURNAL),
        ] {
            if ui
                .selectable_label(state.tab == tab, catalog.tr(key, &[]))
                .clicked()
            {
                state.tab = tab;
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            close = ui.button(catalog.tr(keys::EVENTS_CLOSE, &[])).clicked();
        });
    });
    close
}

/// Panneau de gauche : onglets « Créer » et « Journal ».
pub fn show(
    ctx: &egui::Context,
    state: &mut EventsPanelState,
    view: &UiView<'_>,
    catalog: &Catalog,
) -> Vec<UiCommand> {
    if !state.open {
        return Vec::new();
    }
    state.index = std::mem::take(&mut state.index).refreshed(view, catalog);
    let reports = report_ids(ctx);
    let max_height = (ctx.content_rect().height() - TOP_OFFSET - BOTTOM_RESERVE - 2.0 * MARGIN)
        .max(MIN_LIST_HEIGHT);
    egui::Area::new(egui::Id::new("ui-events"))
        .anchor(egui::Align2::LEFT_TOP, [MARGIN, TOP_OFFSET])
        .movable(false)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            egui::Frame::window(ui.style())
                .show(ui, |ui| {
                    ui.set_width(PANEL_WIDTH);
                    if tabs(ui, state, catalog) {
                        state.open = false;
                    }
                    ui.separator();
                    match state.tab {
                        Tab::Create => {
                            if crate::advance::locked(ui.ctx()) {
                                ui.disable();
                            }
                            ui.label(catalog.tr(keys::EVENTS_CREATE_PICK, &[]));
                            event_form::chooser(ui, catalog);
                            Vec::new()
                        }
                        Tab::Journal => journal::show(
                            ui,
                            &state.index,
                            &mut state.expanded,
                            &reports,
                            view,
                            catalog,
                            max_height,
                        ),
                    }
                })
                .inner
        })
        .inner
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_panel_starts_closed_on_the_create_tab() {
        let state = EventsPanelState::default();
        assert!(!state.is_open());
        assert_eq!(state.tab(), Tab::Create);
    }

    #[test]
    fn a_report_request_is_read_once() {
        let ctx = egui::Context::default();
        assert_eq!(take_report_request(&ctx), None);
        request_report(&ctx, EventId(4));
        assert_eq!(take_report_request(&ctx), Some(EventId(4)));
        assert_eq!(take_report_request(&ctx), None);
    }

    #[test]
    fn published_report_ids_are_read_back() {
        let ctx = egui::Context::default();
        assert!(report_ids(&ctx).is_empty());
        publish_report_ids(&ctx, BTreeSet::from([EventId(2)]));
        assert_eq!(report_ids(&ctx), BTreeSet::from([EventId(2)]));
    }
}
