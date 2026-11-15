//! D57 : une confirmation de saut devient obsolète quand un autre saut ou retour arrière part (lot U2e, correctif B1).

mod kit;
#[allow(dead_code)]
mod support;

use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use pandora_i18n::keys::world;
use pandora_model::MessageKey;
use pandora_ui::{HostNoticeView, NoticeSeverity, UiCommand};
use support::Scene;

const CONFIRM: &str = "Confirm the jump";

fn refusal(target_tdb_s: &str) -> HostNoticeView {
    HostNoticeView {
        key: MessageKey(std::borrow::Cow::Borrowed(
            world::JUMP_DROPS_RUNTIME_OBJECTS,
        )),
        args: vec![("target_tdb_s".to_owned(), target_tdb_s.to_owned())],
        severity: NoticeSeverity::Warning,
        report: None,
        event: None,
    }
}

fn confirmations(h: &egui_kittest::Harness<'_, kit::App>) -> usize {
    h.query_all_by_label(CONFIRM).count()
}

#[test]
fn a_confirmation_confirms_the_refused_date_not_the_last_typed_one() {
    let scene = Scene::reference();
    let list: &'static [HostNoticeView] = Box::leak(vec![refusal("8.64e4")].into_boxed_slice());
    let mut h = kit::harness(&scene, None, move |v| v.notices = list);
    assert_eq!(confirmations(&h), 1);
    // Le scénario B1 : un autre saut est saisi, puis on confirme la notice d'origine.
    let field = h.get_by_role_and_label(Role::TextInput, "Go to date (UTC)");
    field.focus();
    field.type_text("2025-12-01 00:00:00");
    h.run();
    h.get_by_label("Go").click();
    h.run();
    assert_eq!(confirmations(&h), 0, "la confirmation obsolète disparaît");
    assert!(
        !h.state()
            .commands
            .iter()
            .any(|c| matches!(c, UiCommand::JumpUtcConfirmed(_)))
    );
}

#[test]
fn clicking_confirm_sends_the_date_of_that_notice() {
    let scene = Scene::reference();
    let list: &'static [HostNoticeView] = Box::leak(vec![refusal("8.64e4")].into_boxed_slice());
    let mut h = kit::harness(&scene, None, move |v| v.notices = list);
    h.get_by_label(CONFIRM).click();
    h.run();
    assert!(
        h.state().commands.contains(&UiCommand::JumpUtcConfirmed(
            "2000-01-02 12:00:00.000000".to_owned()
        )),
        "{:?}",
        h.state().commands
    );
}
