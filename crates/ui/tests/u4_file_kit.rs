//! Lot U4d : menu « Fichier », confirmation des modifications non enregistrées (plan U4 § 4, tests d1 à d3). Le vrai
//! `Ui::frame` est piloté sans fenêtre ; le journal, les notices et `FileView` changent entre deux images.

#[allow(dead_code)]
mod support;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use pandora_events::{EventEnvelope, EventKind, EventLog, EventOrigin};
use pandora_i18n::keys::ui;
use pandora_i18n::{Catalog, Lang};
use pandora_model::{EventId, MessageKey};
use pandora_ui::panels::file_menu::{self, FileAction};
use pandora_ui::{FileView, HostNoticeView, NoticeSeverity, Ui, UiCommand};
use serde_json::json;
use support::{Scene, catalog};

fn envelope(id: u64, origin: EventOrigin) -> EventEnvelope {
    EventEnvelope {
        id: EventId(id),
        seq: id,
        epoch_tdb_s: 1_000.0 + id as f64,
        kind: EventKind("remove-body".to_owned()),
        schema_version: 1,
        origin,
        payload: json!({"object": 3}),
    }
}

fn log_of(events: Vec<EventEnvelope>) -> EventLog {
    EventLog::from_envelopes(events).expect("journal")
}

/// Ce que les tests changent entre deux images.
#[derive(Clone, Default)]
struct Shared {
    log: Rc<RefCell<EventLog>>,
    notices: Rc<RefCell<Vec<HostNoticeView>>>,
    file: Rc<Cell<FileView>>,
}

struct App {
    ui: Ui,
    commands: Vec<UiCommand>,
}

fn harness<'a>(scene: &'a Scene, lang: Lang, shared: &Shared) -> Harness<'a, App> {
    let shared = shared.clone();
    let app = App {
        ui: Ui::new(catalog(lang)),
        commands: Vec::new(),
    };
    let mut h = Harness::builder()
        .with_size(egui::vec2(1920.0, 1080.0))
        .build_ui_state(
            move |ui, app: &mut App| {
                let log = shared.log.borrow();
                let notices = shared.notices.borrow();
                let mut view = scene.view(None, None, true);
                view.event_log = &log;
                view.notices = &notices;
                view.file = shared.file.get();
                let ctx = ui.ctx().clone();
                let commands = app.ui.frame(&ctx, &view);
                app.commands.extend(commands);
            },
            app,
        );
    h.run();
    h
}

fn cat(lang: Lang) -> Catalog {
    catalog(lang)
}

fn open_menu(h: &mut Harness<'_, App>, lang: Lang) {
    h.get_by_label(&cat(lang).tr(ui::FILE_MENU, &[])).click();
    h.run();
}

fn click_entry(h: &mut Harness<'_, App>, lang: Lang, key: &str) {
    open_menu(h, lang);
    h.get_by_label(&cat(lang).tr(key, &[])).click();
    h.run();
}

fn info(key: &'static str) -> HostNoticeView {
    HostNoticeView {
        key: MessageKey::from_static(key),
        args: vec![("file".to_owned(), "a.pandora-save".to_owned())],
        severity: NoticeSeverity::Info,
        report: None,
        event: None,
    }
}

const ENTRY_KEYS: [&str; 5] = [
    ui::FILE_SAVE_GAME,
    ui::FILE_LOAD_GAME,
    ui::FILE_EXPORT_SCENARIO,
    ui::FILE_IMPORT_SCENARIO,
    ui::FILE_DEMO,
];

#[test]
fn the_file_menu_offers_five_entries() {
    for lang in [Lang::Fr, Lang::En] {
        let scene = Scene::reference();
        let shared = Shared::default();
        shared.file.set(FileView {
            busy: false,
            demo_available: true,
            ..FileView::default()
        });
        let mut h = harness(&scene, lang, &shared);
        open_menu(&mut h, lang);
        for key in ENTRY_KEYS {
            let text = cat(lang).tr(key, &[]);
            assert!(!text.contains('⟦'), "{lang:?} {key}");
            assert!(h.query_by_label(&text).is_some(), "{lang:?} {text}");
        }
    }
}

#[test]
fn each_entry_emits_its_command() {
    let expected = [
        (ui::FILE_SAVE_GAME, UiCommand::SaveGame),
        (ui::FILE_EXPORT_SCENARIO, UiCommand::ExportScenario),
        (ui::FILE_LOAD_GAME, UiCommand::LoadGame),
        (ui::FILE_IMPORT_SCENARIO, UiCommand::ImportScenario),
        (ui::FILE_DEMO, UiCommand::PlayDemo),
    ];
    for (key, command) in expected {
        let scene = Scene::reference();
        let shared = Shared::default();
        shared.file.set(FileView {
            busy: false,
            demo_available: true,
            ..FileView::default()
        });
        let mut h = harness(&scene, Lang::En, &shared);
        click_entry(&mut h, Lang::En, key);
        assert_eq!(h.state().commands, vec![command], "{key}");
    }
}

#[test]
fn the_demo_is_disabled_when_its_file_is_missing() {
    let scene = Scene::reference();
    let shared = Shared::default();
    let mut h = harness(&scene, Lang::En, &shared);
    click_entry(&mut h, Lang::En, ui::FILE_DEMO);
    assert!(h.state().commands.is_empty());
    assert!(!file_menu::entries(FileView::default())[4].enabled);
    assert_eq!(
        file_menu::entries(FileView::default())[4].disabled_key,
        Some(ui::FILE_DEMO_MISSING)
    );
}

#[test]
fn load_import_and_demo_ask_confirmation_when_user_events_are_unsaved() {
    for key in [ui::FILE_LOAD_GAME, ui::FILE_IMPORT_SCENARIO, ui::FILE_DEMO] {
        let scene = Scene::reference();
        let shared = Shared::default();
        shared.file.set(FileView {
            busy: false,
            demo_available: true,
            ..FileView::default()
        });
        let mut h = harness(&scene, Lang::En, &shared);
        // Un événement de l'utilisateur arrive après le premier état connu.
        *shared.log.borrow_mut() = log_of(vec![envelope(1, EventOrigin::User)]);
        h.run();
        click_entry(&mut h, Lang::En, key);
        assert!(
            h.state().commands.is_empty(),
            "{key}: pas de commande avant"
        );
        let discard = cat(Lang::En).tr(ui::FILE_CONFIRM_DISCARD, &[]);
        assert!(h.query_by_label(&discard).is_some(), "{key}: confirmation");
        h.get_by_label(&cat(Lang::En).tr(ui::FILE_CONFIRM_CONTINUE, &[]))
            .click();
        h.run();
        assert_eq!(h.state().commands.len(), 1, "{key}");
        assert!(h.query_by_label(&discard).is_none(), "{key}: fermée");
    }
}

#[test]
fn cancelling_the_confirmation_emits_nothing() {
    let scene = Scene::reference();
    let shared = Shared::default();
    let mut h = harness(&scene, Lang::En, &shared);
    *shared.log.borrow_mut() = log_of(vec![envelope(1, EventOrigin::User)]);
    h.run();
    click_entry(&mut h, Lang::En, ui::FILE_LOAD_GAME);
    h.get_by_label(&cat(Lang::En).tr(ui::FILE_CONFIRM_CANCEL, &[]))
        .click();
    h.run();
    assert!(h.state().commands.is_empty());
    assert!(
        h.query_by_label(&cat(Lang::En).tr(ui::FILE_CONFIRM_DISCARD, &[]))
            .is_none()
    );
}

#[test]
fn without_unsaved_user_events_the_command_goes_straight_out() {
    // Journal vide, puis un événement de la simulation seul : rien à perdre.
    let scene = Scene::reference();
    let shared = Shared::default();
    let mut h = harness(&scene, Lang::En, &shared);
    *shared.log.borrow_mut() = log_of(vec![envelope(1, EventOrigin::Simulation)]);
    h.run();
    click_entry(&mut h, Lang::En, ui::FILE_LOAD_GAME);
    assert_eq!(h.state().commands, vec![UiCommand::LoadGame]);
}

/// L'hôte conclut une opération de fichier : le compteur de `app` avance, avec ou sans notice au bandeau.
fn complete_one(shared: &Shared) {
    let file = shared.file.get();
    shared.file.set(FileView {
        completed_ops: file.completed_ops + 1,
        ..file
    });
}

#[test]
fn a_completed_file_operation_resets_the_unsaved_state() {
    let scene = Scene::reference();
    let shared = Shared::default();
    let mut h = harness(&scene, Lang::En, &shared);
    *shared.log.borrow_mut() = log_of(vec![envelope(1, EventOrigin::User)]);
    h.run();
    // L'hôte confirme un enregistrement : les événements actuels sont enregistrés.
    complete_one(&shared);
    shared
        .notices
        .borrow_mut()
        .push(info(ui::NOTICE_GAME_SAVED));
    h.run();
    click_entry(&mut h, Lang::En, ui::FILE_LOAD_GAME);
    assert_eq!(h.state().commands, vec![UiCommand::LoadGame]);
    // Un nouvel événement de l'utilisateur rend à nouveau l'état non enregistré.
    *shared.log.borrow_mut() = log_of(vec![
        envelope(1, EventOrigin::User),
        envelope(2, EventOrigin::User),
    ]);
    h.run();
    click_entry(&mut h, Lang::En, ui::FILE_LOAD_GAME);
    assert!(
        h.query_by_label(&cat(Lang::En).tr(ui::FILE_CONFIRM_DISCARD, &[]))
            .is_some()
    );
}

#[test]
fn the_confirmation_survives_the_save_notice_leaving_the_bounded_bandeau() {
    let scene = Scene::reference();
    let shared = Shared::default();
    let mut h = harness(&scene, Lang::En, &shared);
    *shared.log.borrow_mut() = log_of(vec![envelope(1, EventOrigin::User)]);
    h.run();
    complete_one(&shared);
    shared
        .notices
        .borrow_mut()
        .push(info(ui::NOTICE_GAME_SAVED));
    h.run();
    *shared.log.borrow_mut() = log_of(vec![
        envelope(1, EventOrigin::User),
        envelope(2, EventOrigin::User),
    ]);
    h.run();
    // Le bandeau est borné (64) : plus de 64 notices plus tard, la notice d'enregistrement en est sortie.
    for _ in 0..70 {
        let mut notices = shared.notices.borrow_mut();
        notices.push(info("world-notice-other"));
        if notices.len() > 64 {
            notices.remove(0);
        }
        drop(notices);
        h.step();
    }
    assert!(
        !shared
            .notices
            .borrow()
            .iter()
            .any(|n| n.key.0 == ui::NOTICE_GAME_SAVED)
    );
    // Le bandeau reste animé (repeinture continue) : images comptées à la main, sans `run`.
    h.get_by_label(&cat(Lang::En).tr(ui::FILE_MENU, &[]))
        .click();
    h.run_steps(3);
    h.get_by_label(&cat(Lang::En).tr(ui::FILE_LOAD_GAME, &[]))
        .click();
    h.run_steps(3);
    assert!(h.state().commands.is_empty(), "confirmation attendue");
    assert!(
        h.query_by_label(&cat(Lang::En).tr(ui::FILE_CONFIRM_DISCARD, &[]))
            .is_some()
    );
}

#[test]
fn the_menu_is_disabled_while_busy() {
    let scene = Scene::reference();
    let shared = Shared::default();
    shared.file.set(FileView {
        busy: true,
        demo_available: true,
        ..FileView::default()
    });
    let mut h = harness(&scene, Lang::En, &shared);
    for key in ENTRY_KEYS {
        click_entry(&mut h, Lang::En, key);
    }
    assert!(h.state().commands.is_empty());
    assert!(
        file_menu::entries(FileView {
            busy: true,
            demo_available: true,
            ..FileView::default()
        })
        .iter()
        .all(|e| !e.enabled && e.disabled_key == Some(ui::FILE_BUSY))
    );
}

#[test]
fn the_pure_decision_matches_the_plan() {
    use file_menu::{Decision, decide};
    for action in [
        FileAction::LoadGame,
        FileAction::ImportScenario,
        FileAction::PlayDemo,
    ] {
        assert_eq!(decide(action, true), Decision::Confirm(action));
        assert_eq!(decide(action, false), Decision::Emit(action.command()));
    }
    for action in [FileAction::SaveGame, FileAction::ExportScenario] {
        assert_eq!(decide(action, true), Decision::Emit(action.command()));
    }
}
