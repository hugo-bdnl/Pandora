//! Dessin du tableau : six colonnes, une ligne par astre ; les lignes défilent sous les en-têtes, qui restent, comme la
//! mention et le pied.

use pandora_i18n::Catalog;
use pandora_i18n::keys::system as tx;

use super::model::{SystemRow, SystemTable};

const COLUMNS: usize = 6;
/// Espace entre deux colonnes et deux lignes, points.
const CELL_SPACING: [f32; 2] = [16.0, 8.0];
/// Hauteur gardée autour de la zone défilante (position de la fenêtre, titre, pied, barre du temps), points.
const WINDOW_RESERVE: f32 = 440.0;
const MIN_TABLE_HEIGHT: f32 = 160.0;
/// Place de la barre de défilement verticale, points.
const SCROLL_BAR: f32 = 16.0;

fn headers(catalog: &Catalog) -> [String; COLUMNS] {
    [
        tx::COL_BODY,
        tx::COL_VERDICT,
        tx::COL_HOST,
        tx::COL_DISTANCE,
        tx::COL_ORBIT,
        tx::COL_TEMPERATURE,
    ]
    .map(|key| catalog.tr(key, &[]))
}

fn cells(row: &SystemRow, all_elements: bool) -> [&str; COLUMNS] {
    let orbit = if all_elements {
        &row.orbit_full
    } else {
        &row.orbit
    };
    [
        &row.name,
        &row.verdict,
        &row.host,
        &row.distance,
        orbit,
        &row.temperature,
    ]
}

/// Largeur de chaque colonne : son texte le plus large, en-tête compris.
fn widths(
    ui: &egui::Ui,
    table: &SystemTable,
    all_elements: bool,
    catalog: &Catalog,
) -> [f32; COLUMNS] {
    let font = egui::TextStyle::Body.resolve(ui.style());
    let measure = |text: &str| {
        let color = ui.visuals().text_color();
        let galley = ui
            .painter()
            .layout_no_wrap(text.to_owned(), font.clone(), color);
        galley.size().x.ceil()
    };
    let mut widths = headers(catalog).map(|h| measure(&h));
    for row in &table.rows {
        for (width, text) in widths.iter_mut().zip(cells(row, all_elements)) {
            *width = width.max(measure(text));
        }
    }
    widths
}

/// Largeur que le tableau entier demande, barre de défilement comprise, points.
pub(crate) fn table_width(
    ui: &egui::Ui,
    table: &SystemTable,
    all_elements: bool,
    catalog: &Catalog,
) -> f32 {
    let columns: f32 = widths(ui, table, all_elements, catalog).iter().sum();
    columns + CELL_SPACING[0] * (COLUMNS - 1) as f32 + SCROLL_BAR
}

fn line(ui: &mut egui::Ui, widths: &[f32; COLUMNS], texts: [egui::RichText; COLUMNS]) {
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = CELL_SPACING[0];
        for (width, text) in widths.iter().zip(texts) {
            ui.vertical(|ui| {
                ui.set_width(*width);
                ui.add(egui::Label::new(text).extend());
            });
        }
    });
}

fn rows(ui: &mut egui::Ui, table: &SystemTable, all: bool, widths: &[f32; COLUMNS]) {
    ui.spacing_mut().item_spacing.y = 0.0;
    for (at, r) in table.rows.iter().enumerate() {
        let fill = if at % 2 == 1 {
            ui.visuals().faint_bg_color
        } else {
            egui::Color32::TRANSPARENT
        };
        let margin = egui::Margin::symmetric(0, (CELL_SPACING[1] / 2.0) as i8);
        egui::Frame::new()
            .fill(fill)
            .inner_margin(margin)
            .show(ui, |ui| {
                let mut texts = cells(r, all).map(egui::RichText::new);
                texts[0] = texts[0].clone().strong();
                line(ui, widths, texts);
            });
    }
}

/// `above` : ce que la fenêtre montre avant le tableau (grandeurs de l'événement).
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
    let before = ui.cursor().top();
    above(ui);
    let used = ui.cursor().top() - before;
    let screen = ui.ctx().content_rect().height();
    let height = (screen - WINDOW_RESERVE - used).max(MIN_TABLE_HEIGHT);
    let widths = widths(ui, table, *all_elements, catalog);
    let all = *all_elements;
    // De côté, en-têtes et lignes défilent ensemble ; de haut en bas, les lignes seules.
    egui::ScrollArea::horizontal()
        .id_salt("ui-system-scroll-x")
        .show(ui, |ui| {
            let strong = headers(catalog).map(|h| egui::RichText::new(h).strong());
            line(ui, &widths, strong);
            ui.separator();
            egui::ScrollArea::vertical()
                .id_salt("ui-system-scroll")
                .max_height(height)
                .min_scrolled_height(height)
                .show(ui, |ui| {
                    rows(ui, table, all, &widths);
                    if let Some(counted) = &table.counted {
                        ui.add_space(CELL_SPACING[1]);
                        ui.label(counted);
                    }
                });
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
