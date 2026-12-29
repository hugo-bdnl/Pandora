//! Fiche d'un visiteur absent de la partie, enregistrée avant l'ajout des visiteurs (TX-62). « Voir le passage » repart
//! du vrai ciel : par « Aller à la date » (D57), ou, quand la date est dans l'historique et qu'un retour arrière ne
//! rendrait pas le visiteur, après la confirmation demandée ici.

use pandora_i18n::Catalog;
use pandora_i18n::keys::{ui as ui_tx, visitor as tx};
use pandora_model::Selection;

use crate::ui::UiView;
use crate::visitor::{Flyby, VisitorEntry, request_flyby};

#[derive(Debug, Clone, PartialEq)]
pub struct AbsentState {
    pub entry: VisitorEntry,
    /// La confirmation est demandée.
    pub confirming: bool,
    /// Sélection à l'ouverture : une autre remplace la fiche.
    pub over: Option<Selection>,
}

/// Dessine la fiche ; rend `false` quand l'utilisateur la ferme.
pub fn show(
    ui: &mut egui::Ui,
    state: &mut AbsentState,
    view: &UiView<'_>,
    catalog: &Catalog,
) -> bool {
    ui.heading(&state.entry.name);
    ui.label(catalog.tr(tx::CATEGORY, &[]));
    ui.separator();
    ui.label(catalog.tr(tx::UNBOUND, &[]));
    ui.label(catalog.tr(tx::ABSENT, &[]));
    ui.separator();
    let flyby = Flyby {
        id: state.entry.id,
        passage_tdb_s: state.entry.passage_tdb_s,
    };
    if crate::advance::locked(ui.ctx()) {
        ui.disable();
    }
    if ui.button(catalog.tr(tx::VIEW_FLYBY, &[])).clicked() {
        if flyby.in_history(view) {
            state.confirming = true;
        } else {
            request_flyby(ui.ctx(), flyby, false);
        }
    }
    if state.confirming
        && ui
            .button(catalog.tr(ui_tx::TIME_CONFIRM_JUMP, &[]))
            .on_hover_text(catalog.tr(ui_tx::TIME_CONFIRM_JUMP_HINT, &[]))
            .clicked()
    {
        request_flyby(ui.ctx(), flyby, true);
        state.confirming = false;
    }
    !ui.button(catalog.tr(ui_tx::INSPECTOR_CLOSE, &[])).clicked()
}
