//! Notices, confirmation D57 et panneau de vue (lot U2e, e5, e6, e11).

#[allow(dead_code)]
mod support;

use pandora_i18n::Lang;
use pandora_i18n::keys::{ui, world};
use pandora_model::MessageKey;
use pandora_navigation::CameraModeRequest;
use pandora_ui::panels::{notices, view};
use pandora_ui::{HostNoticeView, NoticeSeverity, ScaleMode, UiCommand, UtcView};
use support::{Scene, catalog};

fn notice(key: &'static str, args: &[(&str, &str)]) -> HostNoticeView {
    HostNoticeView {
        key: MessageKey(std::borrow::Cow::Borrowed(key)),
        args: args
            .iter()
            .map(|(n, v)| ((*n).to_owned(), (*v).to_owned()))
            .collect(),
        severity: NoticeSeverity::Warning,
        report: None,
        event: None,
    }
}

#[test]
fn notices_are_translated_and_tdb_arguments_shown_in_utc() {
    let scene = Scene::reference();
    let c = catalog(Lang::En);
    let list = vec![notice(world::OUT_OF_RANGE, &[("t_tdb_s", "86400")])];
    let mut v = scene.view(None, None, true);
    v.notices = &list;
    let rows = notices::rows(&v, &[], &c);
    assert_eq!(rows.len(), 1);
    assert!(
        rows[0].text.contains("2000-01-02 12:00:00 UTC"),
        "{}",
        rows[0].text
    );
    assert!(!rows[0].text.contains('⟦'));
    // Un argument `_tdb_s` illisible reste tel quel, sans panique.
    let odd = vec![notice(world::OUT_OF_RANGE, &[("t_tdb_s", "n/a")])];
    v.notices = &odd;
    assert!(notices::rows(&v, &[], &c)[0].text.contains("n/a"));
    // 64 notices au plus, la plus récente en haut.
    let many: Vec<HostNoticeView> = (0..100)
        .map(|i| notice(ui::NOTICE_EVENT_APPLIED, &[("event", &i.to_string())]))
        .collect();
    v.notices = &many;
    let rows = notices::rows(&v, &[], &c);
    assert_eq!(rows.len(), notices::MAX_VISIBLE);
    assert!(rows[0].text.contains("99"), "{}", rows[0].text);
}

#[test]
fn notices_can_be_dismissed_one_by_one() {
    let scene = Scene::reference();
    let c = catalog(Lang::En);
    let a = notice(ui::NOTICE_EVENT_APPLIED, &[("event", "1")]);
    let b = notice(ui::NOTICE_EVENT_APPLIED, &[("event", "2")]);
    let list = vec![a.clone(), b.clone(), a.clone()];
    let mut v = scene.view(None, None, true);
    v.notices = &list;
    // Fermer la plus récente (ligne 0) ne cache qu'une des deux occurrences identiques.
    let rows = notices::rows(&v, &[], &c);
    assert_eq!(rows.len(), 3);
    let dismissed = vec![rows[0].notice.clone()];
    let after = notices::rows(&v, &dismissed, &c);
    assert_eq!(after.len(), 2);
    assert!(after.iter().any(|r| r.text.contains('2')));
    // Une entrée fermée qui n'est plus dans la liste de l'hôte est oubliée.
    let gone = notices::prune(
        &[notice(ui::NOTICE_EVENT_APPLIED, &[("event", "9")])],
        &list,
    );
    assert!(gone.is_empty());
}

#[test]
fn d57_a_refused_jump_offers_a_confirmation_for_its_own_date() {
    let scene = Scene::reference();
    let c = catalog(Lang::En);
    // 86400 s TDB = 2000-01-02 12:00:00 pour la conversion de la scène de test.
    let list = vec![
        notice(
            world::JUMP_DROPS_RUNTIME_OBJECTS,
            &[("target_tdb_s", "8.64e4")],
        ),
        notice(world::OUT_OF_RANGE, &[("t_tdb_s", "0")]),
    ];
    let mut v = scene.view(None, None, true);
    v.notices = &list;
    let rows = notices::rows(&v, &[], &c);
    let drop = rows
        .iter()
        .find(|r| r.notice.key.0 == world::JUMP_DROPS_RUNTIME_OBJECTS)
        .expect("notice");
    let offer = drop.confirm.as_ref().expect("bouton de confirmation");
    assert_eq!(offer.label, c.tr(ui::TIME_CONFIRM_JUMP, &[]));
    assert_eq!(
        offer.command,
        UiCommand::JumpUtcConfirmed("2000-01-02 12:00:00.000000".to_owned())
    );
    assert!(
        drop.text.contains("2000-01-02 12:00:00 UTC"),
        "{}",
        drop.text
    );
    let other = rows
        .iter()
        .find(|r| r.notice.key.0 == world::OUT_OF_RANGE)
        .expect("notice");
    assert!(other.confirm.is_none());
    // Sans date visée lisible, aucune confirmation n'est proposée (jamais de saut vers une autre date).
    for args in [&[][..], &[("target_tdb_s", "n/a")][..]] {
        let odd = vec![notice(world::JUMP_DROPS_RUNTIME_OBJECTS, args)];
        let mut w = scene.view(None, None, true);
        w.notices = &odd;
        assert!(
            notices::rows(&w, &[], &c)
                .iter()
                .all(|r| r.confirm.is_none())
        );
    }
}

#[test]
fn d57_two_refusals_each_confirm_their_own_date() {
    let scene = Scene::reference();
    let c = catalog(Lang::En);
    let list = vec![
        notice(
            world::JUMP_DROPS_RUNTIME_OBJECTS,
            &[("target_tdb_s", "8.64e4")],
        ),
        notice(
            world::JUMP_DROPS_RUNTIME_OBJECTS,
            &[("target_tdb_s", "1.728e5")],
        ),
    ];
    let mut v = scene.view(None, None, true);
    v.notices = &list;
    let commands: Vec<UiCommand> = notices::rows(&v, &[], &c)
        .into_iter()
        .map(|r| r.confirm.expect("confirmation").command)
        .collect();
    // La plus récente en haut.
    assert_eq!(
        commands,
        vec![
            UiCommand::JumpUtcConfirmed("2000-01-03 12:00:00.000000".to_owned()),
            UiCommand::JumpUtcConfirmed("2000-01-02 12:00:00.000000".to_owned()),
        ]
    );
}

#[test]
fn view_panel_sends_camera_and_scale_commands() {
    let scene = Scene::reference();
    let c = catalog(Lang::En);
    let mut v = scene.view(None, None, true);
    v.camera_mode = CameraModeRequest::Follow;
    v.scale_mode = ScaleMode::Enlarged;
    let model = view::model(&v, &c);
    let cams: Vec<(String, bool, UiCommand)> = model
        .cameras
        .iter()
        .map(|b| (b.label.clone(), b.selected, b.command.clone()))
        .collect();
    assert_eq!(
        cams,
        vec![
            (
                "Orbit".to_owned(),
                false,
                UiCommand::SetCameraMode(CameraModeRequest::Orbit)
            ),
            (
                "Follow".to_owned(),
                true,
                UiCommand::SetCameraMode(CameraModeRequest::Follow)
            ),
            (
                "Free".to_owned(),
                false,
                UiCommand::SetCameraMode(CameraModeRequest::Free)
            ),
        ]
    );
    let scales: Vec<(String, bool, UiCommand)> = model
        .scales
        .iter()
        .map(|b| (b.label.clone(), b.selected, b.command.clone()))
        .collect();
    assert_eq!(
        scales,
        vec![
            (
                "Real".to_owned(),
                false,
                UiCommand::SetScaleMode(ScaleMode::Real)
            ),
            (
                "Enlarged".to_owned(),
                true,
                UiCommand::SetScaleMode(ScaleMode::Enlarged)
            ),
        ]
    );
}

#[test]
fn d57_an_info_notice_with_the_same_key_has_no_confirm_button() {
    let scene = Scene::reference();
    let c = catalog(Lang::En);
    let mut after = notice(
        world::JUMP_DROPS_RUNTIME_OBJECTS,
        &[("target_tdb_s", "8.64e4")],
    );
    after.severity = NoticeSeverity::Info;
    let list = vec![after];
    let mut v = scene.view(None, None, true);
    v.notices = &list;
    let rows = notices::rows(&v, &[], &c);
    assert_eq!(rows.len(), 1);
    assert!(rows[0].confirm.is_none());
    // Et une notice Info n'est pas une confirmation en attente.
    assert!(notices::pending_confirmations(&list).is_empty());
}

#[test]
fn d57_every_state_changing_command_retires_pending_confirmations() {
    let refusal = notice(
        world::JUMP_DROPS_RUNTIME_OBJECTS,
        &[("target_tdb_s", "8.64e4")],
    );
    let list = vec![refusal.clone()];
    let retiring = [
        UiCommand::JumpUtc("x".to_owned()),
        UiCommand::JumpUtcConfirmed("x".to_owned()),
        UiCommand::Rewind(0.0),
        UiCommand::LoadGame,
        UiCommand::ImportScenario,
        UiCommand::PlayDemo,
        UiCommand::Submit {
            kind: "k".to_owned(),
            epoch_tdb_s: 0.0,
            payload: serde_json::Value::Null,
        },
        UiCommand::Cancel(pandora_model::EventId(1)),
    ];
    for command in retiring {
        let retired = notices::retired_by(std::slice::from_ref(&command), &list, &[]);
        assert_eq!(retired, vec![refusal.clone()], "{command:?}");
    }
    for command in [
        UiCommand::Pause(true),
        UiCommand::SetWarp(1.0),
        UiCommand::SaveGame,
        UiCommand::ExportScenario,
    ] {
        assert!(notices::retired_by(&[command], &list, &[]).is_empty());
    }
}

/// Borne basse de la plage de test : 0,5 s TDB (une borne qui n'est pas à la seconde entière).
fn bounded_utc(t_tdb_s: f64) -> Option<UtcView> {
    if t_tdb_s < 0.5 {
        None
    } else {
        support::fake_utc(t_tdb_s)
    }
}

/// Date TDB relue d'un texte `2000-01-01 12:00:SS.ffffff` (jour fixe de la scène de test).
fn tdb_of_text(text: &str) -> f64 {
    let seconds: f64 = text
        .strip_prefix("2000-01-01 12:00:")
        .unwrap_or_else(|| panic!("{text}"))
        .parse()
        .expect("secondes décimales");
    seconds
}

fn confirm_text(target: &str, utc_of: fn(f64) -> Option<UtcView>) -> String {
    let scene = Scene::reference();
    let c = catalog(Lang::En);
    let list = vec![notice(
        world::JUMP_DROPS_RUNTIME_OBJECTS,
        &[("target_tdb_s", target)],
    )];
    let mut v = scene.view(None, None, true);
    v.notices = &list;
    v.utc_of = utc_of;
    match notices::rows(&v, &[], &c)
        .remove(0)
        .confirm
        .expect("offre")
        .command
    {
        UiCommand::JumpUtcConfirmed(text) => text,
        other => panic!("{other:?}"),
    }
}

#[test]
fn d57_confirmed_date_round_trips_within_a_microsecond() {
    let refused = 0.123_456_789;
    let back = tdb_of_text(&confirm_text("0.123456789", support::fake_utc));
    assert!((back - refused).abs() < 1.0e-6, "{back}");
}

#[test]
fn d57_a_date_just_above_the_lower_bound_stays_in_range() {
    let text = confirm_text("0.58", bounded_utc);
    let back = tdb_of_text(&text);
    assert!(bounded_utc(back).is_some(), "{text} -> {back}");
    assert!((back - 0.58).abs() < 1.0e-6);
}
