//! CA-138 volet interface : à la fin de la plage des éphémérides, le message de fin de plage s'affiche (FR et EN) et
//! « Simulation en retard » n'apparaît pas ; le bouton montre l'état de l'hôte.

mod kit;
#[allow(dead_code)]
mod support;

use egui_kittest::kittest::Queryable;
use pandora_i18n::Lang;
use pandora_i18n::keys::ui;
use pandora_ui::panels::time;
use support::{Scene, catalog};

#[test]
fn e12_3d_range_end_shows_the_end_message_and_not_the_late_one() {
    let scene = Scene::reference();
    for (lang, expected) in [
        (Lang::Fr, "limite de la simulation"),
        (Lang::En, "simulation limit"),
    ] {
        let c = catalog(lang);
        let mut view = scene.view(None, None, true);
        assert!(time::model(&view, &c).range_end.is_none());
        view.range_end = true;
        let model = time::model(&view, &c);
        let label = model.range_end.expect("message de fin de plage");
        assert_eq!(label, c.tr(ui::SIM_LIMIT, &[]));
        assert!(label.to_lowercase().contains(expected), "{label}");
        assert!(model.clamped.is_none(), "pas de « en retard » à la borne");
    }
}

#[test]
fn e12_3d_range_end_is_drawn_and_the_late_label_is_not() {
    let scene = Scene::reference();
    let c = catalog(Lang::En);
    let h = kit::harness(&scene, None, |v| {
        v.range_end = true;
        v.paused = true;
    });
    assert!(
        h.query_by_label(c.tr(ui::SIM_LIMIT, &[]).as_str())
            .is_some()
    );
    assert!(h.query_by_label("Simulation running late").is_none());
    assert!(h.query_by_label("Resume").is_some());
}
