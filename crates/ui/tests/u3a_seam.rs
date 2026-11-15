//! Lot U3a, couture : `SubmitNow` ferme les confirmations D57 comme `Submit` (a4) ; la vue par défaut des
//! événements est vide et `Ui::frame` la dessine sans commande (crochets d'U3, corps vides).

mod kit;
#[allow(dead_code)]
mod support;

use pandora_i18n::keys::world;
use pandora_model::MessageKey;
use pandora_ui::panels::notices::{pending_confirmations, retired_by};
use pandora_ui::{HostNoticeView, NoticeSeverity, UiCommand};
use support::Scene;

fn refusal() -> HostNoticeView {
    HostNoticeView {
        key: MessageKey(std::borrow::Cow::Borrowed(
            world::JUMP_DROPS_RUNTIME_OBJECTS,
        )),
        args: vec![("target_tdb_s".to_owned(), "8.64e4".to_owned())],
        severity: NoticeSeverity::Warning,
        report: None,
        event: None,
    }
}

#[test]
fn submit_now_retires_pending_d57_confirmations() {
    let notices = vec![refusal()];
    assert_eq!(pending_confirmations(&notices).len(), 1);
    let submit = UiCommand::Submit {
        kind: "spawn-body".to_owned(),
        epoch_tdb_s: 1.0,
        payload: serde_json::json!({}),
    };
    let submit_now = UiCommand::SubmitNow {
        kind: "spawn-body".to_owned(),
        payload: serde_json::json!({}),
    };
    let by_submit = retired_by(&[submit], &notices, &[]);
    let by_submit_now = retired_by(&[submit_now], &notices, &[]);
    assert_eq!(by_submit, notices);
    assert_eq!(by_submit_now, by_submit, "comme `Submit`");
}

#[test]
fn an_unrelated_command_does_not_retire_confirmations() {
    let notices = vec![refusal()];
    assert!(retired_by(&[UiCommand::Pause(true)], &notices, &[]).is_empty());
}

#[test]
fn the_seam_hooks_draw_nothing_and_emit_nothing_with_the_empty_event_view() {
    let scene = Scene::reference();
    let mut h = kit::harness(&scene, None, |_| {});
    h.run();
    assert!(h.state().commands.is_empty(), "{:?}", h.state().commands);
}
