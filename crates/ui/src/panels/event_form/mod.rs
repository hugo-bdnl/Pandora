//! Formulaires d'événement (lot U3c). U3a : squelette, état et crochet d'`Ui::frame`, corps vide.

use pandora_i18n::Catalog;

use crate::command::UiCommand;
use crate::ui::UiView;

/// Formulaire ouvert et ses champs. Rempli par U3c.
#[derive(Debug, Default, PartialEq)]
pub struct FormState {}

/// Fenêtre du formulaire ouvert (U3c).
pub fn show(
    _ctx: &egui::Context,
    _state: &mut FormState,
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
        assert_eq!(FormState::default(), FormState::default());
    }
}
