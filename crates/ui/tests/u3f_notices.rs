//! Lot U3f : rapports retenus, fenêtre du rapport, notices d'événement (plan U3 § 2.6, tests f7 à f12 et f14).

mod kit;
#[allow(dead_code)]
mod support;

use std::collections::BTreeSet;

use egui_kittest::kittest::Queryable;
use pandora_events::{EventEnvelope, EventKind, EventLog, EventOrigin, Report};
use pandora_i18n::Lang;
use pandora_i18n::keys::{events, impact, ui, world};
use pandora_model::{EventId, MessageKey};
use pandora_ui::EventIndex;
use pandora_ui::panels::event_form::ImpactWatch;
use pandora_ui::panels::impact_report::ReportsState;
use pandora_ui::panels::notices::rows;
use pandora_ui::{HostNoticeView, NoticeSeverity, UiCommand};
use serde_json::json;
use support::{Scene, catalog};

const IMPACT_EPOCH: f64 = 100.0;

fn envelope(
    id: u64,
    epoch: f64,
    origin: EventOrigin,
    kind: &str,
    payload: serde_json::Value,
) -> EventEnvelope {
    EventEnvelope {
        id: EventId(id),
        seq: id,
        epoch_tdb_s: epoch,
        kind: EventKind(kind.to_owned()),
        schema_version: 1,
        origin,
        payload,
    }
}

fn log(envelopes: Vec<EventEnvelope>) -> EventLog {
    EventLog::from_envelopes(envelopes).expect("journal")
}

fn impact_envelope(id: u64) -> EventEnvelope {
    envelope(
        id,
        IMPACT_EPOCH,
        EventOrigin::Simulation,
        "impact",
        json!({"target": 1, "projectile": 2}),
    )
}

fn report(title: &'static str, warnings: &[&'static str]) -> Report {
    Report {
        title: MessageKey::from_static(title),
        items: Vec::new(),
        warnings: warnings
            .iter()
            .map(|k| MessageKey::from_static(k))
            .collect(),
        system: None,
    }
}

fn report_notice(id: u64, report: Report) -> HostNoticeView {
    HostNoticeView {
        key: report.title.clone(),
        args: Vec::new(),
        severity: NoticeSeverity::Info,
        report: Some(report),
        event: Some(EventId(id)),
    }
}

fn applied_notice(id: u64) -> HostNoticeView {
    HostNoticeView {
        key: MessageKey::from_static(ui::NOTICE_EVENT_APPLIED),
        args: vec![("event".to_owned(), id.to_string())],
        severity: NoticeSeverity::Info,
        report: None,
        event: Some(EventId(id)),
    }
}

fn scene_with(envelopes: Vec<EventEnvelope>, t_tdb_s: f64) -> Scene {
    let mut scene = Scene::reference();
    scene.events.log = log(envelopes);
    scene.t_tdb_s = t_tdb_s;
    scene
}

fn update<'a>(
    state: &mut ReportsState,
    scene: &'a Scene,
    notices: &'a [HostNoticeView],
) -> pandora_ui::UiView<'a> {
    let mut view = scene.view(None, None, true);
    view.notices = notices;
    state.update(&view, &EventIndex::of(view.event_log));
    view
}

#[test]
fn reports_wait_for_the_presented_date() {
    let notices = [report_notice(3, report(events::REPORT_IMPACT, &[]))];
    let mut state = ReportsState::default();
    let early = scene_with(vec![impact_envelope(3)], IMPACT_EPOCH - 1.0);
    let view = update(&mut state, &early, &notices);
    assert!(state.is_held(EventId(3)), "retenu");
    assert!(
        state
            .released_ids(&view, &EventIndex::of(view.event_log))
            .is_empty()
    );
    assert!(
        rows(&view, &[], &catalog(Lang::En)).is_empty(),
        "le bandeau ne précède pas l'impact"
    );
    let late = scene_with(vec![impact_envelope(3)], IMPACT_EPOCH);
    let view = update(&mut state, &late, &notices);
    assert_eq!(
        state.released_ids(&view, &EventIndex::of(view.event_log)),
        BTreeSet::from([EventId(3)])
    );
    assert_eq!(rows(&view, &[], &catalog(Lang::En)).len(), 1);
}

#[test]
fn a_report_with_an_unknown_epoch_is_shown_at_once() {
    let notices = [report_notice(9, report(events::REPORT_SPAWN, &[]))];
    let scene = scene_with(Vec::new(), 0.0);
    let mut state = ReportsState::default();
    let view = update(&mut state, &scene, &notices);
    assert_eq!(
        state.released_ids(&view, &EventIndex::of(view.event_log)),
        BTreeSet::from([EventId(9)])
    );
}

#[test]
fn a_reemitted_report_replaces_the_old_one() {
    let first = report(events::REPORT_IMPACT, &[]);
    let second = report(events::REPORT_IMPACT, &[impact::IMPACT_ESTIMATE]);
    let notices = [report_notice(3, first), report_notice(3, second.clone())];
    let scene = scene_with(vec![impact_envelope(3)], IMPACT_EPOCH);
    let mut state = ReportsState::default();
    let view = update(&mut state, &scene, &notices);
    assert_eq!(state.report(EventId(3)), Some(&second));
    assert_eq!(state.held_count(), 1);
    assert_eq!(
        rows(&view, &[], &catalog(Lang::En)).len(),
        1,
        "une ligne par événement"
    );
}

/// « Voir le rapport » de l'événement `id`.
fn ask(state: &mut ReportsState, view: &pandora_ui::UiView<'_>, id: u64) {
    let ctx = egui::Context::default();
    pandora_ui::panels::events::request_report(&ctx, EventId(id));
    state.take_request(&ctx, view, &EventIndex::of(view.event_log));
}

#[test]
fn reports_of_events_gone_from_the_log_are_dropped() {
    let notices = [report_notice(3, report(events::REPORT_IMPACT, &[]))];
    let with = scene_with(vec![impact_envelope(3)], IMPACT_EPOCH + 5.0);
    let mut state = ReportsState::default();
    let view = update(&mut state, &with, &notices);
    ask(&mut state, &view, 3);
    assert_eq!(state.open_event(), Some(EventId(3)));
    let without = scene_with(Vec::new(), IMPACT_EPOCH - 50.0);
    let view = update(&mut state, &without, &notices);
    assert!(!state.is_held(EventId(3)), "retiré après le retour arrière");
    assert_eq!(state.open_event(), None, "fenêtre refermée");
    assert!(
        state
            .released_ids(&view, &EventIndex::of(view.event_log))
            .is_empty()
    );
    // L'événement est redétecté : le rapport revient, la fenêtre reste fermée.
    let again = scene_with(vec![impact_envelope(3)], IMPACT_EPOCH + 1.0);
    update(&mut state, &again, &notices);
    assert!(state.is_held(EventId(3)));
    assert_eq!(state.open_event(), None);
}

#[test]
// Demande de l'owner (2026-12-24) : un impact n'interrompt pas la simulation ; la ligne du bandeau nomme les deux
// astres et mène au rapport.
fn no_report_opens_by_itself_and_the_impact_line_names_both_bodies() {
    let tidal = envelope(
        4,
        IMPACT_EPOCH,
        EventOrigin::Simulation,
        "tidal-warning",
        json!({"primary": 1, "secondary": 2}),
    );
    let scene = scene_with(vec![impact_envelope(3), tidal], IMPACT_EPOCH + 1.0);
    let mut state = ReportsState::default();
    let tidal_only = [report_notice(4, report(events::REPORT_TIDAL, &[]))];
    update(&mut state, &scene, &tidal_only);
    assert_eq!(state.open_event(), None);
    let both = [
        report_notice(4, report(events::REPORT_TIDAL, &[])),
        report_notice(3, report(events::REPORT_IMPACT, &[])),
    ];
    let view = update(&mut state, &scene, &both);
    assert_eq!(state.open_event(), None);
    let mut shown = view;
    shown.notices = &both;
    let lines = rows(&shown, &[], &catalog(Lang::En));
    let line = lines
        .iter()
        .find(|r| r.report.as_ref().is_some_and(|o| o.event == EventId(3)))
        .expect("ligne d'impact");
    let text = line.text.replace(['\u{2068}', '\u{2069}'], "");
    assert!(
        text.starts_with("Projectile: ") && text.contains(", target: "),
        "{text}"
    );
    ask(&mut state, &shown, 3);
    assert_eq!(state.open_event(), Some(EventId(3)));
}

#[test]
fn a_report_request_opens_a_released_report_and_closing_keeps_it_closed() {
    let notices = [report_notice(5, report(events::REPORT_SPAWN, &[]))];
    let scene = scene_with(Vec::new(), 0.0);
    let ctx = egui::Context::default();
    let mut state = ReportsState::default();
    let view = update(&mut state, &scene, &notices);
    assert_eq!(
        state.open_event(),
        None,
        "un rapport de création ne s'ouvre pas seul"
    );
    pandora_ui::panels::events::request_report(&ctx, EventId(5));
    state.take_request(&ctx, &view, &EventIndex::of(view.event_log));
    assert_eq!(state.open_event(), Some(EventId(5)));
    state.close();
    update(&mut state, &scene, &notices);
    assert_eq!(state.open_event(), None);
}

#[test]
fn ef19_warnings_of_a_report_make_a_warning_notice() {
    let notices = [report_notice(
        6,
        report(
            events::REPORT_SPAWN,
            &[
                events::WARNING_STAR_MASS_RANGE,
                events::WARNING_NONSTELLAR_GIANT,
            ],
        ),
    )];
    let scene = scene_with(Vec::new(), 0.0);
    let mut view = scene.view(None, None, true);
    view.notices = &notices;
    for (lang, word) in [(Lang::En, "0.179"), (Lang::Fr, "0,179")] {
        let c = catalog(lang);
        let list = rows(&view, &[], &c);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].severity, NoticeSeverity::Warning);
        assert!(list[0].text.contains(word), "{}", list[0].text);
        assert!(list[0].text.contains("0,179") || list[0].text.contains("0.179"));
        assert!(!list[0].text.contains('⟦'), "{}", list[0].text);
        let offer = list[0].report.as_ref().expect("bouton");
        assert_eq!(offer.event, EventId(6));
        assert_eq!(offer.label, c.tr(ui::NOTICE_VIEW_REPORT, &[]));
    }
    // Sans avertissement : information, avec le même bouton.
    let plain = [report_notice(6, report(events::REPORT_SPAWN, &[]))];
    view.notices = &plain;
    let list = rows(&view, &[], &catalog(Lang::En));
    assert_eq!(list[0].severity, NoticeSeverity::Info);
    assert!(list[0].report.is_some());
}

#[test]
fn event_applied_of_simulation_events_is_hidden() {
    let mut envelopes: Vec<EventEnvelope> = (1..=439)
        .map(|id| {
            envelope(
                id,
                id as f64,
                EventOrigin::Simulation,
                "tidal-warning",
                json!({"primary": 1, "secondary": 2}),
            )
        })
        .collect();
    envelopes.push(envelope(
        1000,
        10.0,
        EventOrigin::User,
        "remove-body",
        json!({"object": 5}),
    ));
    let scene = scene_with(envelopes, 1.0e6);
    let notices: Vec<HostNoticeView> = (1..=439).map(applied_notice).collect();
    let mut with_user = notices.clone();
    with_user.push(applied_notice(1000));
    let mut view = scene.view(None, None, true);
    view.notices = &notices;
    assert!(rows(&view, &[], &catalog(Lang::En)).is_empty());
    view.notices = &with_user;
    let list = rows(&view, &[], &catalog(Lang::En));
    assert_eq!(list.len(), 1);
    // Le bandeau porte le rang au journal (l'événement utilisateur, daté t = 10, est le 11e), pas l'identifiant 1000.
    assert!(list[0].text.contains("Event 11 "), "{}", list[0].text);
}

#[test]
fn tidal_report_notices_are_grouped_by_pair() {
    let tidal = |id: u64, secondary: u64| {
        envelope(
            id,
            id as f64,
            EventOrigin::Simulation,
            "tidal-warning",
            json!({"primary": 1, "secondary": secondary}),
        )
    };
    let scene = scene_with(
        vec![tidal(1, 2), tidal(2, 2), tidal(3, 2), tidal(4, 3)],
        1.0e6,
    );
    let notices: Vec<HostNoticeView> = [1, 2, 3, 4]
        .iter()
        .map(|id| report_notice(*id, report(events::REPORT_TIDAL, &[])))
        .collect();
    let mut view = scene.view(None, None, true);
    view.notices = &notices;
    let c = catalog(Lang::En);
    let list = rows(&view, &[], &c);
    assert_eq!(list.len(), 2, "deux paires, deux lignes");
    let counts: Vec<bool> = list.iter().map(|r| r.text.contains("entries: 3")).collect();
    assert!(
        counts.contains(&true),
        "{:?}",
        list.iter().map(|r| &r.text).collect::<Vec<_>>()
    );
    let group = list
        .iter()
        .find(|r| r.text.contains("entries: 3"))
        .expect("groupe");
    assert_eq!(
        group.report.as_ref().map(|o| o.event),
        Some(EventId(3)),
        "dernière entrée"
    );
    assert_eq!(
        group.members.len(),
        3,
        "fermer le groupe ferme ses trois notices"
    );
}

#[test]
fn d57_the_info_notice_has_its_own_key_and_no_button() {
    let scene = scene_with(Vec::new(), 0.0);
    let info = HostNoticeView {
        key: MessageKey::from_static(world::JUMP_CHANGES_DROPPED),
        args: vec![
            ("target_tdb_s".to_owned(), "8.64e4".to_owned()),
            ("applied_events".to_owned(), "1".to_owned()),
            ("pending_events".to_owned(), "0".to_owned()),
            ("runtime_objects".to_owned(), "2".to_owned()),
            ("created_regions".to_owned(), "0".to_owned()),
        ],
        severity: NoticeSeverity::Info,
        report: None,
        event: None,
    };
    let refusal = HostNoticeView {
        key: MessageKey::from_static(world::JUMP_DROPS_RUNTIME_OBJECTS),
        severity: NoticeSeverity::Warning,
        ..info.clone()
    };
    let notices = [info, refusal];
    let mut view = scene.view(None, None, true);
    view.notices = &notices;
    let list = rows(&view, &[], &catalog(Lang::En));
    let info_row = list
        .iter()
        .find(|r| r.notice.severity == NoticeSeverity::Info)
        .expect("info");
    let refusal_row = list
        .iter()
        .find(|r| r.notice.severity == NoticeSeverity::Warning)
        .expect("refus");
    assert!(info_row.confirm.is_none());
    assert!(refusal_row.confirm.is_some());
    assert_ne!(info_row.text, refusal_row.text);
    assert!(info_row.text.contains("lost"), "{}", info_row.text);
}

fn watch(epoch: Option<f64>) -> ImpactWatch {
    ImpactWatch::new("Tir", 0.0, epoch).linked(EventId(1))
}

fn pause_at(
    state: &mut ReportsState,
    watches: &[ImpactWatch],
    t: f64,
    paused: bool,
) -> Vec<UiCommand> {
    let mut scene = Scene::reference();
    scene.t_tdb_s = t;
    let mut view = scene.view(None, None, true);
    view.paused = paused;
    state.pause_at_impact(watches, &view)
}

#[test]
fn q4_pause_at_the_impact_of_a_created_body() {
    let mut state = ReportsState::default();
    let watches = [watch(Some(IMPACT_EPOCH))];
    assert!(pause_at(&mut state, &watches, IMPACT_EPOCH - 1.0, false).is_empty());
    assert_eq!(
        pause_at(&mut state, &watches, IMPACT_EPOCH, false),
        vec![UiCommand::Pause(true)]
    );
    assert!(
        pause_at(&mut state, &watches, IMPACT_EPOCH + 5.0, false).is_empty(),
        "une seule fois"
    );
    // Retour arrière puis nouvelle approche : la pause est de nouveau armée.
    assert!(pause_at(&mut state, &watches, IMPACT_EPOCH - 10.0, false).is_empty());
    assert_eq!(
        pause_at(&mut state, &watches, IMPACT_EPOCH + 1.0, false),
        vec![UiCommand::Pause(true)]
    );
}

#[test]
fn q4_without_a_watch_or_an_epoch_nothing_is_paused() {
    let mut state = ReportsState::default();
    assert!(
        pause_at(&mut state, &[], 1.0e9, false).is_empty(),
        "case décochée : rien n'est retenu"
    );
    assert!(pause_at(&mut state, &[watch(None)], 1.0e9, false).is_empty());
    assert!(
        pause_at(&mut state, &[watch(Some(IMPACT_EPOCH))], 1.0e9, true).is_empty(),
        "déjà en pause"
    );
}

#[test]
fn the_frame_leaves_the_impact_window_closed_until_the_banner_button() {
    let scene = scene_with(vec![impact_envelope(3)], IMPACT_EPOCH + 1.0);
    let notices = vec![report_notice(
        3,
        report(events::REPORT_IMPACT, &[impact::IMPACT_ESTIMATE]),
    )];
    let mut h = kit::harness(&scene, None, |view| view.notices = &notices);
    h.run();
    // Demande de l'owner (2026-12-24) : un impact n'interrompt pas la simulation.
    assert!(h.query_by_label("Notes").is_none(), "fenêtre ouverte seule");
    h.get_by_label("View report").click();
    h.run();
    assert!(h.query_by_label("Notes").is_some(), "mentions du rapport");
    h.get_by_label("Close").click();
    h.run();
    assert!(h.query_by_label("Notes").is_none(), "fenêtre fermée");
}

#[test]
fn the_applied_banner_uses_the_journal_rank_not_the_raw_id() {
    // Identifiant brut 0 : le journal le numérote « 1. », le bandeau doit dire « Event 1 applied ».
    let scene = scene_with(
        vec![envelope(
            0,
            10.0,
            EventOrigin::User,
            "modify-body",
            json!({"target": 1}),
        )],
        20.0,
    );
    let notices = [applied_notice(0)];
    let mut view = scene.view(None, None, true);
    view.notices = &notices;
    let shown = rows(&view, &[], &catalog(Lang::En));
    assert_eq!(shown.len(), 1);
    assert!(shown[0].text.contains("Event 1 "), "{}", shown[0].text);
    assert!(!shown[0].text.contains("Event 0"), "{}", shown[0].text);
}

// Demande de l'owner (2026-12-24) : seule la démonstration (EF-30) ouvre le bilan, et elle le demande.
#[test]
fn the_demo_opens_the_impact_report_of_its_shot_and_no_older_one() {
    let scene = scene_with(vec![impact_envelope(3)], IMPACT_EPOCH + 1.0);
    let notices = [report_notice(3, report(events::REPORT_IMPACT, &[]))];
    let mut state = ReportsState::default();
    let view = update(&mut state, &scene, &notices);
    let index = EventIndex::of(view.event_log);
    state.open_impact_since(&view, &index, IMPACT_EPOCH + 0.5);
    assert_eq!(state.open_event(), None, "impact antérieur au tir");
    state.open_impact_since(&view, &index, IMPACT_EPOCH - 1_200.0);
    assert_eq!(state.open_event(), Some(EventId(3)));
}
