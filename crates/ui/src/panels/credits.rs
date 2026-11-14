//! Écran de crédits depuis `assets/LICENSES.md` (lot U2e, EF-34, plan U2 § 2.7). Le texte passé au rendu est la
//! chaîne de `UiView::credits_markdown` sans transformation ; il est en anglais (donnée, pas chaîne d'interface).

use egui_commonmark::{CommonMarkCache, CommonMarkViewer};
use pandora_i18n::Catalog;
use pandora_i18n::keys::ui;

/// Ce que la fenêtre affiche.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CreditsBody<'a> {
    /// Le Markdown tel quel.
    Markdown(&'a str),
    /// Fichier absent ou vide : message traduit.
    Missing(String),
}

/// Contenu de l'écran : le Markdown inchangé, ou `ui-credits-missing` s'il est vide.
pub fn body<'a>(markdown: &'a str, catalog: &Catalog) -> CreditsBody<'a> {
    if markdown.trim().is_empty() {
        CreditsBody::Missing(catalog.tr(ui::CREDITS_MISSING, &[]))
    } else {
        CreditsBody::Markdown(markdown)
    }
}

/// Fenêtre des crédits ; `open` passe à `false` quand l'utilisateur la ferme.
pub fn show(
    ctx: &egui::Context,
    open: &mut bool,
    markdown: &str,
    cache: &mut CommonMarkCache,
    catalog: &Catalog,
) {
    let title = catalog.tr(ui::CREDITS_TITLE, &[]);
    let mut still_open = *open;
    egui::Window::new(title)
        .id(egui::Id::new("ui-credits-window"))
        .open(&mut still_open)
        .collapsible(false)
        .default_size([640.0, 480.0])
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            let close = ui.button(catalog.tr(ui::CREDITS_CLOSE, &[])).clicked();
            ui.separator();
            egui::ScrollArea::vertical().show(ui, |ui| match body(markdown, catalog) {
                CreditsBody::Markdown(text) => {
                    CommonMarkViewer::new().show(ui, cache, text);
                }
                CreditsBody::Missing(message) => {
                    ui.label(message);
                }
            });
            if close {
                *open = false;
            }
        });
    if !still_open {
        *open = false;
    }
}
