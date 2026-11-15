//! Défauts vus à l'écran au contrôle d'U3 : ligne de pause du formulaire, bouton de pause de largeur fixe.

#[allow(dead_code)]
mod support;

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use pandora_i18n::Lang;
use pandora_ui::panels::event_form::draw::window;
use pandora_ui::panels::event_form::{Form, FormRequest, FormState};
use pandora_ui::panels::time;
use support::{Scene, catalog};

fn paused_note_shown(paused: bool) -> bool {
    let scene = Scene::reference();
    let c = catalog(Lang::En);
    let earth = scene.earth();
    let mut view = scene.view(Some(earth), scene.states.get(&earth), true);
    view.paused = paused;
    let mut state = FormState::default();
    state.open(FormRequest::Modify(earth), &view, &c);
    let mut form: Form = state.form().cloned().expect("formulaire");
    let harness = Harness::builder()
        .with_size(egui::vec2(1200.0, 900.0))
        .build_ui(|ui| {
            window(ui.ctx(), &mut form, &view, &c, None, false);
        });
    harness
        .query_by_label_contains("Time is paused while you type")
        .is_some()
}

#[test]
fn the_form_pause_note_shows_only_while_time_is_paused() {
    assert!(paused_note_shown(true));
    assert!(!paused_note_shown(false));
}

#[test]
fn the_pause_button_is_as_wide_as_the_longest_label() {
    let scene = Scene::reference();
    for (lang, widest) in [(Lang::En, "Resume"), (Lang::Fr, "Reprendre")] {
        let c = catalog(lang);
        let mut view = scene.view(None, None, true);
        for paused in [false, true] {
            view.paused = paused;
            assert_eq!(time::model(&view, &c).pause_widest_label, widest);
        }
    }
}
