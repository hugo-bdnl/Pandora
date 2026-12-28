//! Revue du lot U3 : correctifs B1 (état daté), M1 (coût du journal), M3 (reprise D76), M4 (préremplissage et
//! « maintenant » en marche) et mineurs 2 et 6. Les cas M2 (pause à l'impact fantôme) sont dans `u3g_watch.rs`.
#![allow(clippy::disallowed_methods)] // le test M1 chronomètre

#[allow(dead_code)]
mod support;

use std::time::Instant;

use pandora_events::{EventEnvelope, EventKind, EventLog, EventOrigin, Report};
use pandora_i18n::keys::{events, ui};
use pandora_i18n::{Arg, Lang};
use pandora_model::{EventId, MessageKey, ObjectId, SelectedState};
use pandora_ui::panels::event_form::modify::ModifyState;
use pandora_ui::panels::event_form::when::{WhenMode, WhenState};
use pandora_ui::panels::event_form::{Form, FormRequest, FormState, modify};
use pandora_ui::panels::events::journal::{Entry, JournalIndex, utc_text};
use pandora_ui::panels::impact_report::ReportsState;
use pandora_ui::{
    DateInput, EventIndex, EventLimits, HostNoticeView, NoticeSeverity, Ui, UiCommand, UiView,
    UtcView,
};
use serde_json::json;
use support::{Scene, catalog};

const DAY_S: f64 = 86_400.0;

fn limits() -> EventLimits {
    EventLimits {
        mass_max_kg: 1.0e33,
        massive_mass_min_kg: 1.0,
        radius_max_m: 1.0e12,
        position_max_m: 1.0e15,
        speed_max_m_per_s: 0.1 * 299_792_458.0,
        massive_threshold_kg: 1.0e16,
        impact_parameter_max: 0.9,
        aim_span_max_s: 365.25 * DAY_S,
        star_domain_solar: (0.179, 31.0),
        solar_mass_kg: 1.988_4e30,
        name_max_chars: 64,
    }
}

fn fake_date(text: &str) -> DateInput {
    text.parse::<f64>()
        .map_or(DateInput::Format, DateInput::Tdb)
}

fn scene() -> Scene {
    let mut scene = Scene::reference();
    scene.events.limits = limits();
    scene
}

fn view_of<'a>(
    scene: &'a Scene,
    id: ObjectId,
    paused: bool,
    state: Option<&'a SelectedState>,
) -> UiView<'a> {
    let mut view = scene.view(Some(id), state, true);
    view.tdb_of_text = fake_date;
    view.paused = paused;
    view
}

fn envelope(id: u64, epoch: f64, kind: &str, payload: serde_json::Value) -> EventEnvelope {
    EventEnvelope {
        id: EventId(id),
        seq: id,
        epoch_tdb_s: epoch,
        kind: EventKind(kind.to_owned()),
        schema_version: 1,
        origin: EventOrigin::Simulation,
        payload,
    }
}

// ---------------------------------------------------------------------------------------------------------------
// B1 : position et vitesse ne se modifient qu'en mode « maintenant »
// ---------------------------------------------------------------------------------------------------------------

#[test]
fn b1_a_dated_velocity_change_is_refused_and_emits_nothing() {
    let scene = scene();
    let c = catalog(Lang::En);
    let earth = scene.earth();
    let v = view_of(&scene, earth, false, scene.states.get(&earth));
    let mut form = FormState::default();
    form.open(FormRequest::Modify(earth), &v, &c);
    let Some(Form::Modify(state)) = form.form_mut() else {
        panic!("formulaire de modification attendu");
    };
    let vy: f64 = state.velocity[1].trim().parse().expect("vy préremplie");
    state.velocity[1] = format!("{}", vy + 100.0);
    state.when = WhenState {
        mode: WhenMode::Date,
        text: format!("{}", v.t_tdb_s + 30.0 * DAY_S),
    };
    // Aucune commande de soumission : le formulaire reste ouvert, avec un refus.
    let refusal = form.submit(&v).expect_err("refusé");
    assert!(
        form.form().is_some(),
        "le formulaire reste ouvert après un refus"
    );
    assert!(
        !refusal.message(&c).is_empty(),
        "le refus est expliqué à l'utilisateur"
    );
    let Some(Form::Modify(state)) = form.form() else {
        panic!("formulaire attendu");
    };
    assert!(modify::submission(state, &v).is_err());
    assert!(modify::commands(state, &v, Default::default()).is_err());
}

#[test]
fn b1_a_dated_mass_change_stays_allowed_and_the_state_fields_are_inactive() {
    let scene = scene();
    let c = catalog(Lang::En);
    let earth = scene.earth();
    let v = view_of(&scene, earth, false, scene.states.get(&earth));
    let mut state = ModifyState::new(&v, earth).expect("formulaire");
    state.mass = "6e24".to_owned();
    state.when = WhenState {
        mode: WhenMode::Date,
        text: format!("{}", v.t_tdb_s + 30.0 * DAY_S),
    };
    let submission = modify::submission(&state, &v).expect("la masse reste datable");
    assert!(submission.payload.get("state").is_none());
    let model = modify::model(&state, &v, &c);
    let enabled = |id| {
        model
            .fields
            .iter()
            .find(|f| f.id == id)
            .map(|f| f.enabled)
            .expect("champ")
    };
    assert!(enabled(modify::ModifyField::Mass));
    assert!(enabled(modify::ModifyField::Radius));
    assert!(!enabled(modify::ModifyField::Position));
    assert!(!enabled(modify::ModifyField::Velocity));
    assert!(
        model.state_note.is_some(),
        "une indication explique pourquoi"
    );

    // En mode « maintenant », les champs sont actifs et la note disparaît.
    state.when.mode = WhenMode::Now;
    let model = modify::model(&state, &v, &c);
    assert!(model.fields.iter().all(|f| f.enabled));
    assert!(model.state_note.is_none());
}

// ---------------------------------------------------------------------------------------------------------------
// M3 : la reprise automatique survit à un rejeu en pause
// ---------------------------------------------------------------------------------------------------------------

#[test]
fn m3_a_replay_while_paused_keeps_the_automatic_resume() {
    let scene = scene();
    let c = catalog(Lang::En);
    let earth = scene.earth();
    let mut v = view_of(&scene, earth, false, scene.states.get(&earth));
    let mut form = FormState::default();
    assert_eq!(
        form.open(FormRequest::Remove(earth), &v, &c),
        vec![UiCommand::Pause(true)]
    );
    // L'hôte applique la pause ; puis il rejoue (l'instant publié avance, ni la pause ni la vitesse ne changent).
    v.paused = true;
    form.observe(&v);
    v.t_tdb_s += 10.0 * DAY_S;
    form.observe(&v);
    v.t_tdb_s -= 3.0 * DAY_S;
    form.observe(&v);
    assert_eq!(
        form.close(),
        vec![UiCommand::Pause(false)],
        "le rejeu n'est pas une action de l'utilisateur"
    );
}

#[test]
fn m3_a_warp_change_while_paused_cancels_the_resume() {
    let scene = scene();
    let c = catalog(Lang::En);
    let earth = scene.earth();
    let mut v = view_of(&scene, earth, false, scene.states.get(&earth));
    let mut form = FormState::default();
    form.open(FormRequest::Remove(earth), &v, &c);
    v.paused = true;
    form.observe(&v);
    v.warp_s_per_s = 86_400.0;
    form.observe(&v);
    assert!(form.close().is_empty());
}

// ---------------------------------------------------------------------------------------------------------------
// M4 : préremplissage à la pause effective, « maintenant » en marche
// ---------------------------------------------------------------------------------------------------------------

fn moved(state: &SelectedState) -> SelectedState {
    let mut next = state.clone();
    next.local.velocity_m_per_s[1] += 5.0;
    if let Some(h) = next.heliocentric.as_mut() {
        h.velocity_m_per_s[1] += 5.0;
    }
    next
}

#[test]
fn m4_the_form_is_prefilled_again_when_the_pause_is_observed() {
    let scene = scene();
    let c = catalog(Lang::En);
    let earth = scene.earth();
    let running_state = scene.states.get(&earth).expect("état").clone();
    let paused_state = moved(&running_state);
    let running = view_of(&scene, earth, false, Some(&running_state));
    let mut form = FormState::default();
    form.open(FormRequest::Modify(earth), &running, &c);
    let before = match form.form() {
        Some(Form::Modify(s)) => s.velocity.clone(),
        _ => panic!("formulaire attendu"),
    };
    let paused = view_of(&scene, earth, true, Some(&paused_state));
    form.observe(&paused);
    let after = match form.form() {
        Some(Form::Modify(s)) => s.clone(),
        _ => panic!("formulaire attendu"),
    };
    assert_ne!(after.velocity, before, "préremplie de nouveau");
    let expected = paused_state.heliocentric.expect("hélio").velocity_m_per_s[1] / 1_000.0;
    let shown = after.velocity[1].trim().parse::<f64>().expect("nombre");
    assert!((shown - expected).abs() <= 1.0e-9 * expected.abs());
    // Les champs relus ne comptent pas comme modifiés : rien à envoyer.
    assert!(modify::submission(&after, &paused).is_err());
}

#[test]
fn m4_a_touched_form_is_not_prefilled_again() {
    let scene = scene();
    let c = catalog(Lang::En);
    let earth = scene.earth();
    let running_state = scene.states.get(&earth).expect("état").clone();
    let paused_state = moved(&running_state);
    let running = view_of(&scene, earth, false, Some(&running_state));
    let mut form = FormState::default();
    form.open(FormRequest::Modify(earth), &running, &c);
    let typed = {
        let Some(Form::Modify(s)) = form.form_mut() else {
            panic!("formulaire attendu");
        };
        s.mass = "7e24".to_owned();
        s.velocity.clone()
    };
    let paused = view_of(&scene, earth, true, Some(&paused_state));
    form.observe(&paused);
    let Some(Form::Modify(after)) = form.form() else {
        panic!("formulaire attendu");
    };
    assert_eq!(after.mass, "7e24");
    assert_eq!(after.velocity, typed, "rien n'est écrasé");
}

#[test]
fn m4_applying_now_after_the_user_restarted_time_pauses_around_the_event() {
    let scene = scene();
    let c = catalog(Lang::En);
    let earth = scene.earth();
    let state = scene.states.get(&earth).expect("état");
    let mut v = view_of(&scene, earth, false, Some(state));
    let mut form = FormState::default();
    form.open(FormRequest::Modify(earth), &v, &c);
    v.paused = true;
    form.observe(&v);
    // L'utilisateur relance le temps pendant la saisie.
    v.paused = false;
    form.observe(&v);
    let Some(Form::Modify(s)) = form.form_mut() else {
        panic!("formulaire attendu");
    };
    s.mass = "6e24".to_owned();
    let commands = form.submit(&v).expect("commandes");
    assert!(
        matches!(
            commands.as_slice(),
            [
                UiCommand::Pause(true),
                UiCommand::SubmitNow { kind, .. },
                UiCommand::Pause(false)
            ] if kind == "modify-body"
        ),
        "{commands:?}"
    );
}

#[test]
fn m4_a_form_left_paused_by_the_user_does_not_resume_the_time() {
    let scene = scene();
    let c = catalog(Lang::En);
    let earth = scene.earth();
    let state = scene.states.get(&earth);
    let v = view_of(&scene, earth, true, state);
    let mut form = FormState::default();
    assert!(form.open(FormRequest::Modify(earth), &v, &c).is_empty());
    let Some(Form::Modify(s)) = form.form_mut() else {
        panic!("formulaire attendu");
    };
    s.mass = "6e24".to_owned();
    let commands = form.submit(&v).expect("commandes");
    assert!(
        matches!(commands.as_slice(), [UiCommand::SubmitNow { .. }]),
        "{commands:?}"
    );
}

// ---------------------------------------------------------------------------------------------------------------
// Mineur 2 : un groupe de marées ne compte que les entrées jusqu'à la date affichée
// ---------------------------------------------------------------------------------------------------------------

fn tidal(id: u64, epoch: f64) -> EventEnvelope {
    envelope(
        id,
        epoch,
        "tidal-warning",
        json!({"primary": 5, "secondary": 6}),
    )
}

#[test]
fn minor2_a_tidal_group_counts_only_entries_up_to_the_displayed_date() {
    let mut scene = scene();
    scene.events.log =
        EventLog::from_envelopes(vec![tidal(1, 10.0), tidal(2, 20.0), tidal(3, 30.0)])
            .expect("journal");
    scene.t_tdb_s = 25.0;
    let c = catalog(Lang::En);
    let v = scene.view(None, None, true);
    let index = JournalIndex::default().refreshed(&v, &c);
    let Some(Entry::Group(group)) = index.entries().first() else {
        panic!("un groupe attendu");
    };
    let text = group.text(&v, &c);
    let expected = c.tr(
        ui::JOURNAL_TIDAL_GROUP,
        &[
            ("body", Arg::Str(&group.body)),
            ("primary", Arg::Str(&group.primary)),
            ("count", Arg::Int(2)),
            ("date", Arg::Str(&utc_text(&v, 20.0))),
        ],
    );
    assert_eq!(text.summary, expected);
}

// ---------------------------------------------------------------------------------------------------------------
// Mineur 6 : l'éviction retire d'abord les rapports de marée
// ---------------------------------------------------------------------------------------------------------------

fn report_notice(id: u64, title: &'static str) -> HostNoticeView {
    HostNoticeView {
        key: MessageKey::from_static(title),
        args: Vec::new(),
        severity: NoticeSeverity::Info,
        report: Some(Report {
            title: MessageKey::from_static(title),
            items: Vec::new(),
            warnings: Vec::new(),
            system: None,
        }),
        event: Some(EventId(id)),
    }
}

#[test]
fn minor6_eviction_removes_tidal_reports_before_any_impact_report() {
    let scene = scene();
    let mut notices: Vec<HostNoticeView> = (0..200)
        .map(|id| report_notice(id, events::REPORT_IMPACT))
        .collect();
    notices.extend((200..300).map(|id| report_notice(id, events::REPORT_TIDAL)));
    let mut view = scene.view(None, None, true);
    view.notices = &notices;
    let mut state = ReportsState::default();
    state.update(&view, &EventIndex::of(view.event_log));
    assert_eq!(state.held_count(), 256);
    for id in 0..200 {
        assert!(
            state.is_held(EventId(id)),
            "le rapport d'impact {id} est retenu"
        );
    }
}

// ---------------------------------------------------------------------------------------------------------------
// M1 : une image ne parcourt plus le journal
// ---------------------------------------------------------------------------------------------------------------

const LOG_EVENTS: u64 = 10_000;
const REPORTS: u64 = 256;
/// Avant le correctif : environ 13,5 ms (parcours du journal par rapport et par notice) ; après : sous 2 ms.
const FRAME_LIMIT_MS: f64 = 6.0;

fn utc(_t: f64) -> Option<UtcView> {
    None
}

#[test]
fn m1_a_frame_does_not_walk_the_log_per_report() {
    let mut scene = scene();
    let envelopes: Vec<EventEnvelope> = (0..LOG_EVENTS)
        .map(|i| {
            envelope(
                i,
                i as f64,
                "modify-body",
                json!({"object": 3, "properties": []}),
            )
        })
        .collect();
    scene.events.log = EventLog::from_envelopes(envelopes).expect("journal");
    scene.t_tdb_s = LOG_EVENTS as f64;
    let notices: Vec<HostNoticeView> = (0..REPORTS)
        .map(|i| report_notice(LOG_EVENTS - 1 - i, events::REPORT_TIDAL))
        .collect();
    let mut view = scene.view(None, None, true);
    view.notices = &notices;
    view.utc_of = utc;
    let mut ui = Ui::new(catalog(Lang::En));
    let ctx = egui::Context::default();
    let mut frame_ms = Vec::new();
    for _ in 0..6 {
        let begun = Instant::now();
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1920.0, 1080.0),
            )),
            ..Default::default()
        };
        let mut output = ctx.run_ui(raw, |root| {
            let _ = ui.frame(&root.ctx().clone(), &view);
        });
        output.textures_delta.clear();
        frame_ms.push(begun.elapsed().as_secs_f64() * 1_000.0);
    }
    assert_eq!(
        ui.event_index_builds(),
        1,
        "l'index partagé n'est construit qu'une fois pour un journal inchangé"
    );
    frame_ms.remove(0);
    frame_ms.sort_by(f64::total_cmp);
    let median = frame_ms[frame_ms.len() / 2];
    eprintln!("m1 : images (ms) {frame_ms:?}");
    assert!(
        median < FRAME_LIMIT_MS,
        "image médiane {median:.1} ms avec {LOG_EVENTS} événements et {REPORTS} rapports"
    );
}

#[test]
fn m3_a_time_command_of_the_user_cancels_the_resume_but_other_commands_do_not() {
    let scene = scene();
    let c = catalog(Lang::En);
    let earth = scene.earth();
    let v = view_of(&scene, earth, false, scene.states.get(&earth));
    let open = || {
        let mut form = FormState::default();
        form.open(FormRequest::Remove(earth), &v, &c);
        form
    };
    for command in [
        UiCommand::SetWarp(2.0),
        UiCommand::Pause(false),
        UiCommand::JumpUtc("2030-01-01 00:00:00".to_owned()),
        UiCommand::Rewind(1.0),
    ] {
        let mut form = open();
        form.note_time_commands(std::slice::from_ref(&command));
        assert!(form.close().is_empty(), "{command:?}");
    }
    let mut form = open();
    form.note_time_commands(&[UiCommand::Select(None), UiCommand::Cancel(EventId(1))]);
    assert_eq!(form.close(), vec![UiCommand::Pause(false)]);
}

#[test]
fn minor4_observe_runs_before_the_target_is_dropped() {
    let mut scene = scene();
    let c = catalog(Lang::En);
    let earth = scene.earth();
    let mut form = FormState::default();
    {
        let v = view_of(&scene, earth, false, scene.states.get(&earth));
        form.open(FormRequest::Remove(earth), &v, &c);
        let paused = view_of(&scene, earth, true, scene.states.get(&earth));
        form.observe(&paused);
    }
    // L'utilisateur relance le temps et le corps disparaît dans la même image : aucune reprise à émettre.
    scene.objects = pandora_model::ObjectStore::empty();
    let v = view_of(&scene, earth, false, None);
    let ctx = egui::Context::default();
    let mut commands = Vec::new();
    let mut output = ctx.run_ui(egui::RawInput::default(), |_| {
        commands = pandora_ui::panels::event_form::show(&ctx, &mut form, &v, &c);
    });
    output.textures_delta.clear();
    assert!(form.form().is_none(), "formulaire fermé");
    assert!(commands.is_empty(), "{commands:?}");
}
