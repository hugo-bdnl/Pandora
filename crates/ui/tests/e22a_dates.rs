//! CA-216 volet interface : TX-37 après 2076, TX-22 sous « Aller à la date », année à cinq chiffres non tronquée.

mod kit;
#[allow(dead_code)]
mod support;

use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use pandora_i18n::Lang;
use pandora_i18n::keys::ui;
use pandora_ui::UiCommand;
use pandora_ui::panels::time;
use support::{Scene, catalog, fake_utc};

/// Instant de 12077-03-15 environ (conversion factice de `support`).
const FAR_TDB_S: f64 = 318_005_000_000.0;
/// Instant de 2076-12 et de 2077-01 environ.
const LATE_2076_TDB_S: f64 = 2_428_000_000.0;
const EARLY_2077_TDB_S: f64 = 2_431_000_000.0;

#[test]
fn ca216_tx37_marks_the_dates_after_2076_only() {
    let scene = Scene::reference();
    let year = |t| fake_utc(t).expect("date").year;
    assert_eq!(
        (year(LATE_2076_TDB_S), year(EARLY_2077_TDB_S)),
        (2076, 2077)
    );
    for lang in [Lang::Fr, Lang::En] {
        let c = catalog(lang);
        let mut view = scene.view(None, None, true);
        view.t_tdb_s = LATE_2076_TDB_S;
        let model = time::model(&view, &c);
        assert!(model.extended.is_none() && !model.has_status());
        view.t_tdb_s = EARLY_2077_TDB_S;
        let model = time::model(&view, &c);
        assert_eq!(model.extended, Some(c.tr(ui::DATE_EXTENDED, &[])));
        assert!(model.has_status());
    }
}

#[test]
fn ca216_the_texts_are_drawn_and_a_five_digit_date_is_shown_whole() {
    let scene = Scene::reference();
    let c = catalog(Lang::En);
    let h = kit::harness(&scene, None, |v| v.t_tdb_s = FAR_TDB_S);
    assert!(
        h.query_by_label(&c.tr(ui::DATE_EXTENDED, &[])).is_some(),
        "TX-37"
    );
    assert!(
        h.query_by_label(&c.tr(ui::TIME_GO_HINT, &[])).is_some(),
        "TX-22"
    );
    assert!(h.query_by_label_contains("12077-0").is_some());
}

#[test]
fn ca216_the_date_field_keeps_a_five_digit_year_and_it_fits() {
    let typed = "12077-03-15 23:58:50";
    let scene = Scene::reference();
    let mut h = kit::harness(&scene, None, |_| {});
    let field = h.get_by_role_and_label(Role::TextInput, "Go to date (UTC)");
    let field_width = field.rect().width();
    field.focus();
    field.type_text(typed);
    h.run();
    let field = h.get_by_role_and_label(Role::TextInput, "Go to date (UTC)");
    assert_eq!(field.value().as_deref(), Some(typed));
    let text_width = |text: &str| {
        let font = egui::TextStyle::Body.resolve(&h.ctx.global_style());
        h.ctx.fonts_mut(|f| {
            f.layout_no_wrap(text.to_owned(), font, egui::Color32::WHITE)
                .size()
                .x
        })
    };
    let width = text_width(typed);
    assert!(width < field_width, "{width} px dans {field_width} px");
    // Champ des formulaires d'événement (`DATE_WIDTH`, 190 points) : date à la microseconde préremplie.
    let long = text_width("12077-03-15 23:58:50.000000");
    println!("saisie {width} / {field_width} ; formulaire {long} / 190");
    assert!(long < 190.0 - 8.0, "{long} px");
    h.get_by_label("Go").click();
    h.run();
    assert!(
        h.state()
            .commands
            .contains(&UiCommand::JumpUtc(typed.to_owned()))
    );
}
