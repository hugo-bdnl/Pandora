//! EF-33 : bascule de langue à chaud, état des panneaux conservé (lot U2e, e10).

mod kit;
#[allow(dead_code)]
mod support;

use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use pandora_i18n::Lang;
use pandora_ui::UiCommand;
use support::Scene;

#[test]
fn ef33_language_switch_is_hot_and_keeps_the_panels() {
    let scene = Scene::reference();
    let earth = scene.earth();
    let mut h = kit::harness(&scene, Some(earth), |_| {});
    let search = h
        .get_all_by_role(Role::TextInput)
        .next()
        .expect("recherche");
    search.focus();
    search.type_text("sat");
    h.run();
    assert_eq!(h.state().ui.search_text(), "sat");
    assert!(h.query_by_label("Credits").is_some());
    h.get_by_label("FR").click();
    h.run();
    assert!(h.state().commands.contains(&UiCommand::SetLang(Lang::Fr)));
    assert!(h.query_by_label("Crédits").is_some());
    assert!(h.query_by_label("Credits").is_none());
    assert!(h.query_by_label("Go").is_none());
    assert!(h.query_by_label("Aller").is_some());
    assert!(h.query_by_label_contains("Terre").is_some());
    assert_eq!(h.state().ui.search_text(), "sat");
    // Retour à l'anglais : l'état survit encore.
    h.get_by_label("EN").click();
    h.run();
    assert!(h.state().commands.contains(&UiCommand::SetLang(Lang::En)));
    assert!(h.query_by_label("Credits").is_some());
    assert_eq!(h.state().ui.search_text(), "sat");
}
