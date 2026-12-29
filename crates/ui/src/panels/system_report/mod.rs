//! Rapport de système (EF-66, lot A2b d'E2.2a) : bandeau, tableau avant / après, fenêtre du rapport à la demande.
//! Rien n'est calculé ici : les valeurs viennent du moteur (`pandora_events::SystemReport`).

pub(crate) mod banner;
pub(crate) mod draw;
mod model;
pub(crate) mod state;
mod values;
mod words;

pub use self::model::{SystemRow, SystemTable, model};

use std::sync::Arc;

use pandora_events::SystemReport;
use pandora_i18n::Catalog;
use pandora_i18n::keys::{system as tx, ui};

use self::state::SystemState;
use crate::event_index::EventIndex;
use crate::ui::UiView;

/// Position initiale des fenêtres à tableau : à droite du panneau « Rapports », points.
pub(crate) const WINDOW_POS: [f32; 2] = [396.0, 76.0];
/// Plus petite largeur de la fenêtre (titres et pied lisibles), points.
const MIN_WIDTH: f32 = 560.0;
/// Espace gardé entre la fenêtre et les bords de l'écran, cadre compris, points.
const SCREEN_MARGIN: f32 = 32.0;

/// Une fenêtre à tableau : `head` au-dessus des réglages, `above` en tête de la zone défilante. Vrai si elle se ferme.
#[allow(clippy::too_many_arguments)]
pub(crate) fn window(
    ctx: &egui::Context,
    state: &mut SystemState,
    id: &str,
    title: &str,
    report: &Arc<SystemReport>,
    view: &UiView<'_>,
    catalog: &Catalog,
    head: impl FnOnce(&mut egui::Ui),
    above: impl FnOnce(&mut egui::Ui),
) -> bool {
    let table = state.table(report, catalog, view.utc_of);
    let mut open = true;
    let mut close = false;
    egui::Window::new(title)
        .id(egui::Id::new(id))
        .default_pos(WINDOW_POS)
        // La fenêtre prend la largeur du tableau : ni vide à droite, ni colonne cachée quand l'écran suffit.
        .resizable(false)
        // Au-dessus du bandeau de notices et des panneaux de gauche.
        .order(egui::Order::Foreground)
        .open(&mut open)
        .show(ctx, |ui| {
            let most = ui.ctx().content_rect().width() - SCREEN_MARGIN;
            let wanted = draw::table_width(ui, &table, state.all_elements, catalog);
            ui.set_width(wanted.max(MIN_WIDTH).min(most));
            head(ui);
            draw::table(ui, &table, &mut state.all_elements, catalog, above);
            ui.separator();
            close = ui.button(catalog.tr(ui::REPORT_CLOSE, &[])).clicked();
        });
    !open || close
}

/// Fenêtre « Rapport du système » (à la demande, liée à aucun événement).
pub(crate) fn show_on_demand(
    ctx: &egui::Context,
    state: &mut SystemState,
    view: &UiView<'_>,
    index: &EventIndex,
    catalog: &Catalog,
) {
    let Some(report) = state.on_demand.clone() else {
        return;
    };
    if !state.still_true(&report, view, index) {
        state.on_demand = None;
        return;
    }
    let (id, title) = ("ui-system-window", catalog.tr(tx::TITLE, &[]));
    if window(
        ctx,
        state,
        id,
        &title,
        &report,
        view,
        catalog,
        |_| {},
        |_| {},
    ) {
        state.on_demand = None;
    }
}
