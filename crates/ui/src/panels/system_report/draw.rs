//! Dessin du tableau : six colonnes, une ligne par astre ; la zone défile, la mention et le pied restent visibles.

use pandora_i18n::Catalog;
use pandora_i18n::keys::system as tx;

use super::model::{SystemRow, SystemTable};

/// Espace entre deux colonnes et deux lignes, points.
const CELL_SPACING: [f32; 2] = [16.0, 8.0];
/// Hauteur gardée autour de la zone défilante (position de la fenêtre, titre, pied, barre du temps), points.
const WINDOW_RESERVE: f32 = 420.0;
const MIN_TABLE_HEIGHT: f32 = 160.0;

fn cell(ui: &mut egui::Ui, text: &str) {
    ui.add(egui::Label::new(text).extend());
}

fn row(ui: &mut egui::Ui, r: &SystemRow, all_elements: bool) {
    ui.add(egui::Label::new(egui::RichText::new(&r.name).strong()).extend());
    cell(ui, &r.verdict);
    cell(ui, &r.host);
    cell(ui, &r.distance);
    cell(
        ui,
        if all_elements {
            &r.orbit_full
        } else {
            &r.orbit
        },
    );
    cell(ui, &r.temperature);
    ui.end_row();
}

fn grid(ui: &mut egui::Ui, table: &SystemTable, all_elements: bool, catalog: &Catalog) {
    egui::Grid::new("ui-system-grid")
        .num_columns(6)
        .spacing(CELL_SPACING)
        .striped(true)
        .show(ui, |ui| {
            for key in [
                tx::COL_BODY,
                tx::COL_VERDICT,
                tx::COL_HOST,
                tx::COL_DISTANCE,
                tx::COL_ORBIT,
                tx::COL_TEMPERATURE,
            ] {
                ui.strong(catalog.tr(key, &[]));
            }
            ui.end_row();
            for r in &table.rows {
                row(ui, r, all_elements);
            }
        });
}

/// `above` : ce que la zone défilante montre avant le tableau (grandeurs de l'événement).
pub(crate) fn table(
    ui: &mut egui::Ui,
    table: &SystemTable,
    all_elements: &mut bool,
    catalog: &Catalog,
    above: impl FnOnce(&mut egui::Ui),
) {
    if let Some(heading) = &table.heading {
        ui.label(egui::RichText::new(heading).weak());
    }
    ui.checkbox(all_elements, catalog.tr(tx::ALL_ELEMENTS, &[]));
    let height = (ui.ctx().content_rect().height() - WINDOW_RESERVE).max(MIN_TABLE_HEIGHT);
    egui::ScrollArea::both()
        .id_salt("ui-system-scroll")
        .max_height(height)
        .min_scrolled_height(height)
        .show(ui, |ui| {
            above(ui);
            grid(ui, table, *all_elements, catalog);
            if let Some(counted) = &table.counted {
                ui.label(counted);
            }
        });
    ui.separator();
    ui.label(
        egui::RichText::new(catalog.tr(tx::LEGEND, &[]))
            .weak()
            .small(),
    );
    for note in &table.notes {
        ui.label(note);
    }
    ui.label(&table.footer);
}
