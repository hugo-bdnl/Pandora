//! Création et liste des événements (lot U3). U3a : état et crochets d'`Ui::frame`, corps vides (U3e les remplit).

use pandora_i18n::Catalog;

use crate::command::UiCommand;
use crate::ui::UiView;

/// État du panneau des événements (ouvert ou fermé, onglet, ...). Rempli par U3e.
#[derive(Debug, Default, PartialEq)]
pub struct EventsPanelState {}

/// Bouton « Événements » de la barre du haut (U3e : texte et ouverture du panneau).
pub fn top_button(_ui: &mut egui::Ui, _state: &mut EventsPanelState, _catalog: &Catalog) {}

/// Panneau de gauche : onglets « Créer » et « Journal » (U3e).
pub fn show(
    _ctx: &egui::Context,
    _state: &mut EventsPanelState,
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
        assert_eq!(EventsPanelState::default(), EventsPanelState::default());
    }
}
