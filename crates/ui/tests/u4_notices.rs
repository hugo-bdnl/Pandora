//! Lot U4d : notices de refus et d'avertissement des fichiers (plan U4 § 4, tests d4 et d5 ; A-36).

#[allow(dead_code)]
mod support;

use egui_kittest::Harness;
use pandora_i18n::keys::{self, ui};
use pandora_i18n::{Catalog, Lang};
use pandora_model::MessageKey;
use pandora_ui::panels::notices::{DETAIL_MAX_CHARS, rows};
use pandora_ui::{HostNoticeView, NoticeSeverity, Ui};
use support::{Scene, catalog};

/// Noms d'arguments que les refus de fichier portent ; chacun reçoit une valeur hostile.
const ARG_NAMES: [&str; 22] = [
    "detail",
    "what",
    "max_bytes",
    "version",
    "current",
    "object",
    "event",
    "file",
    "id",
    "key",
    "field",
    "generator",
    "saved",
    "path",
    "cause",
    "max",
    "bytes",
    "t_tdb_s",
    "target_tdb_s",
    "t0_tdb_s",
    "region",
    "reason",
];

fn hostile_value(name: &str) -> String {
    let noise = "ligne\n\r\t\u{0}\u{7}\u{202e}{ $detail } -- ";
    match name {
        "what" => "../etc/\u{1b}[31mx".to_owned(),
        "t_tdb_s" | "target_tdb_s" | "t0_tdb_s" => "NaN".to_owned(),
        _ => noise.repeat(400),
    }
}

fn rejection_keys() -> Vec<&'static str> {
    let prefixes = ["scenario-", "save-", "world-scenario-", "world-save-"];
    keys::ALL
        .iter()
        .copied()
        .filter(|k| prefixes.iter().any(|p| k.starts_with(p)))
        .collect()
}

fn hostile_notice(key: &'static str) -> HostNoticeView {
    HostNoticeView {
        key: MessageKey::from_static(key),
        args: ARG_NAMES
            .iter()
            .map(|n| ((*n).to_owned(), hostile_value(n)))
            .collect(),
        severity: NoticeSeverity::Warning,
        report: None,
        event: None,
    }
}

fn has_control(text: &str) -> bool {
    text.chars().any(char::is_control)
}

#[test]
fn every_rejection_renders_without_panic_or_raw_key() {
    let all = rejection_keys();
    assert!(all.len() > 30, "famille trouvée : {}", all.len());
    for lang in [Lang::Fr, Lang::En] {
        let c: Catalog = catalog(lang);
        for key in &all {
            let notices = vec![hostile_notice(key)];
            let mut scene = Scene::reference();
            scene.t_tdb_s = 0.0;
            let mut view = scene.view(None, None, true);
            view.notices = &notices;
            let model = rows(&view, &[], &c);
            assert_eq!(model.len(), 1, "{lang:?} {key}");
            let row = &model[0];
            assert!(!row.text.contains('⟦'), "{lang:?} {key}: {}", row.text);
            assert!(!row.text.trim().is_empty(), "{lang:?} {key}");
            assert!(!has_control(&row.text), "{lang:?} {key}: contrôle");
            assert!(
                row.text.chars().count() < 1_200,
                "{lang:?} {key}: trop long"
            );
            if let Some(detail) = &row.detail {
                assert!(!has_control(detail), "{lang:?} {key}: contrôle");
                assert!(!detail.contains('⟦'), "{lang:?} {key}");
                assert!(detail.chars().count() <= DETAIL_MAX_CHARS + 8, "{key}");
            }
        }
    }
}

#[test]
fn the_banner_height_stays_bounded_with_every_rejection_at_once() {
    let notices: Vec<HostNoticeView> = rejection_keys().into_iter().map(hostile_notice).collect();
    let scene = Scene::reference();
    let mut h = Harness::builder()
        .with_size(egui::vec2(1920.0, 1080.0))
        .build_ui_state(
            |ui, app: &mut Ui| {
                let mut view = scene.view(None, None, true);
                view.notices = &notices;
                let ctx = ui.ctx().clone();
                let _ = app.frame(&ctx, &view);
            },
            Ui::new(catalog(Lang::Fr)),
        );
    h.run();
    let rect = h
        .ctx
        .memory(|m| m.area_rect(egui::Id::new("ui-notices")))
        .expect("bandeau");
    assert!(
        rect.height() <= 1080.0 * 0.4 + 80.0,
        "hauteur {}",
        rect.height()
    );
}

#[test]
fn the_what_argument_is_translated() {
    let notices = vec![HostNoticeView {
        key: MessageKey::from_static(keys::world::SAVE_MISMATCH),
        args: vec![("what".to_owned(), "counters".to_owned())],
        severity: NoticeSeverity::Warning,
        report: None,
        event: None,
    }];
    let scene = Scene::reference();
    let mut view = scene.view(None, None, true);
    view.notices = &notices;
    for lang in [Lang::Fr, Lang::En] {
        let c = catalog(lang);
        let label = c.tr(ui::WHAT_COUNTERS, &[]);
        let text = &rows(&view, &[], &c)[0].text;
        assert!(text.contains(&label), "{lang:?}: {text}");
        assert!(!text.contains("counters") || label.contains("counters"));
    }
    let fr = &rows(&view, &[], &catalog(Lang::Fr))[0].text;
    assert!(fr.contains("compteurs"), "{fr}");
}

#[test]
fn the_raw_detail_goes_on_its_own_line_and_is_cleaned() {
    let notices = vec![HostNoticeView {
        key: MessageKey::from_static(keys::save::IO),
        args: vec![(
            "detail".to_owned(),
            format!("boum\nligne\u{0}{}", "x".repeat(500)),
        )],
        severity: NoticeSeverity::Warning,
        report: None,
        event: None,
    }];
    let scene = Scene::reference();
    let mut view = scene.view(None, None, true);
    view.notices = &notices;
    let row = &rows(&view, &[], &catalog(Lang::En))[0];
    assert!(
        !row.text.contains("boum"),
        "pas dans la phrase : {}",
        row.text
    );
    let detail = row.detail.as_deref().expect("ligne de détail");
    assert!(detail.starts_with("boum"));
    assert!(!has_control(detail));
    assert!(detail.chars().count() <= DETAIL_MAX_CHARS);
    assert!(detail.ends_with('…'));
}

#[test]
fn a_notice_without_detail_has_no_second_line() {
    let notices = vec![HostNoticeView {
        key: MessageKey::from_static(ui::NOTICE_GAME_LOADED),
        args: vec![("file".to_owned(), "a.pandora-save".to_owned())],
        severity: NoticeSeverity::Info,
        report: None,
        event: None,
    }];
    let scene = Scene::reference();
    let mut view = scene.view(None, None, true);
    view.notices = &notices;
    assert!(rows(&view, &[], &catalog(Lang::En))[0].detail.is_none());
}
