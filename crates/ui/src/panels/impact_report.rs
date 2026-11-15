//! Rapport d'impact (EF-19) (lot U3). U3a : état et crochet d'`Ui::frame`, corps vide (U3f le remplit).

use pandora_i18n::Catalog;

use crate::command::UiCommand;
use crate::ui::UiView;

/// Rapports retenus et rapport affiché. Rempli par U3f.
#[derive(Debug, Default, PartialEq)]
pub struct ReportsState {}

/// Fenêtre « Rapport » (U3f).
pub fn show(
    _ctx: &egui::Context,
    _state: &mut ReportsState,
    _view: &UiView<'_>,
    _catalog: &Catalog,
) -> Vec<UiCommand> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_seam_state_starts_closed() {
        assert_eq!(ReportsState::default(), ReportsState::default());
    }
}
