//! CA-30 volet interface, EF-05 à EF-08 : pause, vitesse, saut, retour arrière, progression (lot U2e, e1 à e5, e7).

use std::cell::Cell;

mod kit;
#[allow(dead_code)]
mod support;

use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use pandora_i18n::Lang;
use pandora_i18n::keys::ui;
use pandora_ui::UiCommand;
use pandora_ui::panels::time::{self, WARP_MAX_S_PER_S, WARP_MIN_S_PER_S, WARP_PRESETS_S_PER_S};
use support::{Scene, catalog};

const YEAR_S: f64 = 31_557_600.0;

#[test]
fn ca30_pause_button_sends_pause_and_follows_the_host() {
    let scene = Scene::reference();
    let mut h = kit::harness(&scene, None, |_| {});
    h.get_by_label("Pause").click();
    h.run();
    assert!(h.state().commands.contains(&UiCommand::Pause(true)));
    let paused = kit::harness(&scene, None, |v| v.paused = true);
    assert!(paused.query_by_label("Pause").is_none());
    let mut paused = paused;
    paused.get_by_label("Resume").click();
    paused.run();
    assert!(paused.state().commands.contains(&UiCommand::Pause(false)));
}

#[test]
fn ca30_speed_presets_cover_one_second_to_one_year_per_second() {
    assert_eq!(
        WARP_PRESETS_S_PER_S,
        [1.0, 60.0, 3_600.0, 86_400.0, 604_800.0, 2_592_000.0, YEAR_S]
    );
    assert_eq!(WARP_MIN_S_PER_S, 1.0);
    assert_eq!(WARP_MAX_S_PER_S, YEAR_S);
    let scene = Scene::reference();
    let c = catalog(Lang::En);
    let mut view = scene.view(None, None, true);
    view.warp_s_per_s = 86_400.0;
    let model = time::model(&view, &c);
    assert_eq!(model.presets.len(), 7);
    let active: Vec<f64> = model
        .presets
        .iter()
        .filter(|p| p.active)
        .map(|p| p.seconds)
        .collect();
    assert_eq!(active, vec![86_400.0]);
    assert_eq!(model.presets[6].command, UiCommand::SetWarp(YEAR_S));
    assert_eq!(model.presets[6].label, "1 yr/s");
    assert_eq!(model.presets[3].label, "1 d/s");
    assert_eq!(model.presets[0].label, "1 s/s");
    // Vitesse hors des crans : aucun cran actif ; le curseur reste borné.
    view.warp_s_per_s = 5_000.0;
    assert!(time::model(&view, &c).presets.iter().all(|p| !p.active));
    assert_eq!(time::clamp_warp(0.0), 1.0);
    assert_eq!(time::clamp_warp(1e12), YEAR_S);
    assert_eq!(time::clamp_warp(f64::NAN), 1.0);
    assert_eq!(time::warp_label(11_520.0, &c), "3.2 h/s");
    assert_eq!(time::warp_label(11_520.0, &catalog(Lang::Fr)), "3,2 h/s");
}

#[test]
fn ca30_the_date_field_sends_the_typed_text() {
    let scene = Scene::reference();
    let mut h = kit::harness(&scene, None, |_| {});
    let field = h.get_by_role_and_label(Role::TextInput, "Go to date (UTC)");
    field.focus();
    field.type_text("2030-05-06 07:08:09");
    h.run();
    h.get_by_label("Go").click();
    h.run();
    assert!(
        h.state()
            .commands
            .contains(&UiCommand::JumpUtc("2030-05-06 07:08:09".to_owned())),
        "{:?}",
        h.state().commands
    );
}

#[test]
fn ef08_rewind_buttons_stay_inside_the_history() {
    let scene = Scene::reference();
    let c = catalog(Lang::En);
    let mut view = scene.view(None, None, true);
    view.t_tdb_s = 1.0e7;
    view.earliest_tdb_s = 1.0e7 - 100_000.0;
    let model = time::model(&view, &c);
    let commands: Vec<Option<UiCommand>> =
        model.rewinds.iter().map(|r| r.command.clone()).collect();
    assert_eq!(commands[0], Some(UiCommand::Rewind(1.0e7 - 3_600.0)));
    assert_eq!(commands[1], Some(UiCommand::Rewind(1.0e7 - 86_400.0)));
    // 30 j dépasse l'historique : borné à son début.
    assert_eq!(commands[2], Some(UiCommand::Rewind(1.0e7 - 100_000.0)));
    assert!(model.rewinds.iter().all(|r| r.enabled));
    // Aucun historique : tout est désactivé.
    view.earliest_tdb_s = view.t_tdb_s - 0.5;
    let model = time::model(&view, &c);
    assert!(
        model
            .rewinds
            .iter()
            .all(|r| !r.enabled && r.command.is_none())
    );
    view.earliest_tdb_s = view.t_tdb_s;
    assert!(time::model(&view, &c).rewinds.iter().all(|r| !r.enabled));
}

#[test]
fn progress_shows_a_bar_and_the_clamp_shows_a_label() {
    let scene = Scene::reference();
    let c = catalog(Lang::En);
    let mut view = scene.view(None, None, true);
    assert!(time::model(&view, &c).progress.is_none());
    assert!(time::model(&view, &c).clamped.is_none());
    view.replay_fraction = Some(0.5);
    view.clamped = true;
    let model = time::model(&view, &c);
    let bar = model.progress.expect("barre");
    assert_eq!(bar.fraction, 0.5);
    assert!(bar.label.contains("50"), "{}", bar.label);
    assert_eq!(
        model.clamped.as_deref(),
        Some(c.tr(ui::TIME_CLAMPED, &[]).as_str())
    );
    view.replay_fraction = Some(f64::NAN);
    assert_eq!(
        time::model(&view, &c).progress.map(|p| p.fraction),
        Some(0.0)
    );
}

#[test]
fn the_shown_date_is_the_utc_date_of_the_presented_instant() {
    let scene = Scene::reference();
    let c = catalog(Lang::En);
    let view = scene.view(None, None, true);
    let model = time::model(&view, &c);
    assert_eq!(model.date, "2000-01-01 12:00:00 UTC");
}

/// Une indication qui apparaît ou disparaît (retard, fin de plage) ne déplace aucun bouton, dès la première image : sinon
/// la vitesse visée glisse sous la souris.
#[test]
fn an_indication_that_appears_moves_no_button_of_the_bar() {
    let c = catalog(Lang::En);
    let scene = Scene::reference();
    let model = time::model(&scene.view(None, None, true), &c);
    let mut labels: Vec<String> = model.presets.iter().map(|p| p.label.clone()).collect();
    labels.extend(model.rewinds.iter().map(|r| r.label.clone()));
    labels.extend(["Pause".to_owned(), c.tr(ui::TIME_GO, &[])]);
    let late = Cell::new(false);
    let mut h = kit::harness(&scene, None, |v| v.clamped = late.get());
    let positions = |h: &egui_kittest::Harness<'_, kit::App>| -> Vec<egui::Rect> {
        // Le curseur porte aussi la vitesse courante : le cran est le premier.
        labels
            .iter()
            .map(|l| h.get_all_by_label(l).next().expect("bouton").rect())
            .collect()
    };
    let quiet = positions(&h);
    for shown in [true, false, true] {
        late.set(shown);
        for image in 0..4 {
            h.step();
            assert_eq!(quiet, positions(&h), "indication {shown}, image {image}");
        }
        let label = c.tr(ui::TIME_CLAMPED, &[]);
        assert_eq!(h.query_by_label(&label).is_some(), shown);
    }
}

/// Un clic commencé avant l'apparition de l'indication aboutit, et un glisser du curseur continue.
#[test]
fn an_indication_that_appears_loses_neither_a_click_nor_a_drag() {
    let c = catalog(Lang::En);
    let scene = Scene::reference();
    let late = Cell::new(false);
    let mut h = kit::harness(&scene, None, |v| v.clamped = late.get());
    let press = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    let year = time::warp_label(WARP_MAX_S_PER_S, &c);
    let target = h.get_by_label(&year).rect().center();
    h.event(egui::Event::PointerMoved(target));
    h.event(press(target, true));
    h.step();
    late.set(true);
    h.step();
    h.event(press(target, false));
    h.step();
    assert!(
        h.state()
            .commands
            .contains(&UiCommand::SetWarp(WARP_MAX_S_PER_S))
    );

    late.set(false);
    h.run();
    let slider = h.get_by_role(Role::Slider).rect();
    let start = slider.left_center() + egui::vec2(8.0, 0.0);
    h.event(egui::Event::PointerMoved(start));
    h.event(press(start, true));
    h.step();
    late.set(true);
    h.step();
    h.state_mut().commands.clear();
    h.event(egui::Event::PointerMoved(slider.center()));
    h.step();
    assert!(
        h.state()
            .commands
            .iter()
            .any(|c| matches!(c, UiCommand::SetWarp(_)))
    );
}
