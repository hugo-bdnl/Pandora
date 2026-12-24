//! Revue du lot U3, M2 : la pause à l'impact suit l'événement `spawn-body` du journal. Un tir refusé, ignoré, annulé ou
//! perdu par un saut ne met jamais le temps en pause ; la case n'existe que pour un tir visé.

#[allow(dead_code)]
mod support;

use std::f64::consts::PI;

use pandora_events::{EventEnvelope, EventKind, EventLog, EventOrigin};
use pandora_i18n::Lang;
use pandora_model::{EventId, MessageKey, ObjectId};
use pandora_ui::panels::event_form::spawn::{self, TrajectoryChoice};
use pandora_ui::panels::event_form::{Form, FormRequest, FormState, kinds};
use pandora_ui::panels::impact_report::ReportsState;
use pandora_ui::{
    DateInput, EventIndex, EventLimits, HostNoticeView, NoticeSeverity, SkipView, SpawnKindView,
    SpawnPreset, UiCommand, UiView,
};
use serde_json::json;
use support::{Scene, catalog};

const DAY_S: f64 = 86_400.0;
const SHOT_EVENT: EventId = EventId(77);

fn scene() -> Scene {
    let mut scene = Scene::reference();
    scene.events.limits = EventLimits {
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
    };
    let ball = |radius_m: f64| 4.0 / 3.0 * PI * radius_m * radius_m * radius_m * 3_000.0;
    scene.events.presets = [
        (SpawnKindView::Meteor, ball(10.0), 10.0),
        (SpawnKindView::Asteroid, ball(1_000.0), 1_000.0),
        (SpawnKindView::Planet, 5.972e24, 6.371e6),
        (SpawnKindView::Star, 1.988_4e30, 6.957e8),
    ]
    .map(|(kind, mass_kg, radius_m)| SpawnPreset {
        kind,
        mass_kg,
        radius_m,
    })
    .to_vec();
    scene
}

fn view_of(scene: &Scene) -> UiView<'_> {
    let mut view = scene.view(None, None, true);
    view.tdb_of_text = |text| {
        text.parse::<f64>()
            .map_or(DateInput::Format, DateInput::Tdb)
    };
    // Un tir visé « maintenant » n'est admis que temps en pause (seconde relecture U3, B1).
    view.paused = true;
    view
}

fn moon(scene: &Scene) -> ObjectId {
    scene
        .objects
        .iter()
        .find(|o| o.name == "Moon")
        .expect("Lune")
        .id
}

fn spawn_event(name: &str, epoch: f64, origin: EventOrigin) -> EventEnvelope {
    EventEnvelope {
        id: SHOT_EVENT,
        seq: 77,
        epoch_tdb_s: epoch,
        kind: EventKind(kinds::SPAWN_BODY.to_owned()),
        schema_version: 1,
        origin,
        payload: json!({ "name": name, "kind": "meteor" }),
    }
}

/// Ouvre le formulaire de tir visé sur la Lune et le valide : rend l'état du formulaire, le nom du tir et la date
/// d'impact.
fn aimed_shot(scene: &Scene) -> (FormState, String, f64) {
    let c = catalog(Lang::En);
    let v = view_of(scene);
    let mut form = FormState::default();
    form.open(FormRequest::Aim(moon(scene)), &v, &c);
    let name = match form.form() {
        Some(Form::Spawn(s)) => s.name.clone(),
        _ => panic!("formulaire de création attendu"),
    };
    // Demande de l'owner (2026-12-24) : la case n'est plus cochée d'office.
    match form.form_mut() {
        Some(Form::Spawn(s)) => s.pause_at_impact = true,
        _ => panic!("formulaire de création attendu"),
    }
    form.submit(&v).expect("commandes");
    let impact = form
        .impact_watches()
        .first()
        .and_then(|w| w.impact_epoch_tdb_s)
        .expect("une surveillance en attente");
    (form, name, impact)
}

fn pause_at(reports: &mut ReportsState, form: &FormState, scene: &Scene, t: f64) -> Vec<UiCommand> {
    let mut view = view_of(scene);
    view.t_tdb_s = t;
    view.paused = false; // le temps défile jusqu'à l'impact
    reports.pause_at_impact(form.impact_watches(), &view)
}

/// L'hôte répond `Rejected` : A-37, c'est le refus (et non plus un délai de 180 images) qui retire la surveillance.
fn reject(form: &mut FormState, scene: &Scene) {
    let notices = [HostNoticeView {
        key: MessageKey::from_static("world-event-rejected"),
        args: Vec::new(),
        severity: NoticeSeverity::Warning,
        report: None,
        event: None,
    }];
    let mut view = view_of(scene);
    view.notices = &notices;
    form.track_watches(&view, &EventIndex::of(view.event_log));
}

fn track(form: &mut FormState, scene: &Scene) {
    let view = view_of(scene);
    form.track_watches(&view, &EventIndex::of(view.event_log));
}

#[test]
fn m2_a_refused_shot_leaves_no_watch_and_no_pause() {
    let scene = scene();
    let (mut form, _, impact) = aimed_shot(&scene);
    assert_eq!(form.impact_watches().len(), 1, "en attente de l'hôte");
    let mut reports = ReportsState::default();
    // En attente, rien ne met le temps en pause, même à la date d'impact.
    assert!(pause_at(&mut reports, &form, &scene, impact + 1.0).is_empty());
    // Sans réponse de l'hôte, la surveillance attend (A-37) ; son refus la retire.
    for _ in 0..400 {
        track(&mut form, &scene);
    }
    assert_eq!(form.impact_watches().len(), 1, "toujours en attente");
    reject(&mut form, &scene);
    assert!(form.impact_watches().is_empty(), "purgée");
    assert!(pause_at(&mut reports, &form, &scene, impact + 2.0).is_empty());
}

#[test]
fn m2_an_accepted_shot_is_linked_and_pauses_at_the_impact() {
    let mut scene = scene();
    let (mut form, name, impact) = aimed_shot(&scene);
    let t = scene.t_tdb_s;
    scene.events.log =
        EventLog::from_envelopes(vec![spawn_event(&name, t, EventOrigin::User)]).expect("journal");
    track(&mut form, &scene);
    assert_eq!(form.impact_watches()[0].event, Some(SHOT_EVENT), "reliée");
    let mut reports = ReportsState::default();
    assert!(pause_at(&mut reports, &form, &scene, impact - 1.0).is_empty());
    assert_eq!(
        pause_at(&mut reports, &form, &scene, impact),
        vec![UiCommand::Pause(true)]
    );
    // Toujours au journal des centaines d'images plus tard : la surveillance reste.
    for _ in 0..400 {
        track(&mut form, &scene);
    }
    assert_eq!(form.impact_watches().len(), 1);
}

#[test]
fn m2_a_cancelled_shot_or_one_lost_to_a_jump_gives_no_pause() {
    let mut scene = scene();
    let (mut form, name, impact) = aimed_shot(&scene);
    let t = scene.t_tdb_s;
    scene.events.log =
        EventLog::from_envelopes(vec![spawn_event(&name, t, EventOrigin::User)]).expect("journal");
    track(&mut form, &scene);
    assert_eq!(form.impact_watches().len(), 1);
    // Annulé (ou perdu par un saut confirmé) : le journal ne l'a plus.
    scene.events.log = EventLog::empty();
    track(&mut form, &scene);
    assert!(form.impact_watches().is_empty());
    let mut reports = ReportsState::default();
    assert!(pause_at(&mut reports, &form, &scene, impact + 1.0).is_empty());
}

#[test]
fn m2_a_skipped_shot_gives_no_pause() {
    let mut scene = scene();
    let (mut form, name, impact) = aimed_shot(&scene);
    let t = scene.t_tdb_s;
    scene.events.log =
        EventLog::from_envelopes(vec![spawn_event(&name, t, EventOrigin::User)]).expect("journal");
    scene.events.statuses.skipped.insert(
        SHOT_EVENT,
        SkipView {
            key: pandora_model::MessageKey::from_static("world-event-skipped"),
            args: Vec::new(),
        },
    );
    track(&mut form, &scene);
    assert!(form.impact_watches().is_empty(), "ignoré : purgée");
    let mut reports = ReportsState::default();
    assert!(pause_at(&mut reports, &form, &scene, impact + 1.0).is_empty());
}

#[test]
fn m2_an_older_body_of_the_same_name_is_never_taken_for_the_shot() {
    let mut scene = scene();
    // Un tir de même nom, créé plus tôt sans surveillance, est déjà au journal.
    let t = scene.t_tdb_s;
    scene.events.log = EventLog::from_envelopes(vec![spawn_event("Meteor", t, EventOrigin::User)])
        .expect("journal");
    let (mut form, name, impact) = aimed_shot(&scene);
    assert_eq!(name, "Meteor");
    for _ in 0..400 {
        track(&mut form, &scene);
    }
    assert_eq!(form.impact_watches()[0].event, None, "jamais reliée");
    reject(&mut form, &scene);
    assert!(
        form.impact_watches().is_empty(),
        "le tir refusé n'adopte pas l'ancien événement"
    );
    let mut reports = ReportsState::default();
    assert!(pause_at(&mut reports, &form, &scene, impact + 1.0).is_empty());
}

#[test]
fn m2_the_box_is_ticked_and_offered_only_for_an_aimed_shot() {
    let scene = scene();
    let c = catalog(Lang::En);
    let v = view_of(&scene);
    let mut form = FormState::default();
    form.open(FormRequest::Spawn(spawn::SmallBody::Meteor), &v, &c);
    let Some(Form::Spawn(state)) = form.form_mut() else {
        panic!("formulaire de création attendu");
    };
    assert!(!state.pause_at_impact, "décochée par défaut");
    assert!(!spawn::model(state, &v, &c).pause_at_impact_visible);
    // Demande de l'owner (2026-12-24) : la case reste disponible, jamais cochée d'office.
    state.trajectory = TrajectoryChoice::Aimed;
    assert!(!state.pause_at_impact);
    assert!(spawn::model(state, &v, &c).pause_at_impact_visible);
    state.trajectory = TrajectoryChoice::Relative;
    assert!(!spawn::model(state, &v, &c).pause_at_impact_visible);

    // Une case cochée à la main puis masquée ne crée aucune surveillance.
    state.trajectory = TrajectoryChoice::Free;
    state.pause_at_impact = true;
    form.submit(&v).expect("commandes");
    assert!(form.impact_watches().is_empty());

    // La demande « Viser » ouvre un tir visé, case décochée.
    let mut aimed = FormState::default();
    aimed.open(FormRequest::Aim(moon(&scene)), &v, &c);
    let Some(Form::Spawn(state)) = aimed.form() else {
        panic!("formulaire de création attendu");
    };
    assert!(!state.pause_at_impact && state.trajectory == TrajectoryChoice::Aimed);
}
