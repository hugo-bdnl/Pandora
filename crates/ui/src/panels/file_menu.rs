//! Menu « Fichier » (EF-30, EF-31, EF-31b, EF-32). Squelette de U4a : le crochet de `Ui::top_bar` existe, le menu ne
//! dessine rien. Les entrées, la confirmation et leurs textes viennent de U4d.

use pandora_i18n::Catalog;

use crate::command::UiCommand;
use crate::ui::UiView;

/// Dessine le menu dans la barre du haut et rend les commandes de l'utilisateur.
pub fn show(_ui: &mut egui::Ui, _view: &UiView<'_>, _catalog: &Catalog) -> Vec<UiCommand> {
    Vec::new()
}
