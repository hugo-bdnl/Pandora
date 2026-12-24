//! Seconde relecture du lot U3 : « maintenant » en marche n'embarque pas d'état (B1), index du journal reconstruit
//! après un rejeu qui remplace des événements du milieu (constat 2), rattachement d'un tir par sa date d'impact (3a).
#![allow(clippy::disallowed_methods)] // le test de coût chronomètre

#[allow(dead_code)]
mod support;

use std::time::Instant;

use pandora_events::{EventEnvelope, EventKind, EventLog, EventOrigin};
use pandora_i18n::Lang;
use pandora_model::{EventId, ObjectId};
use pandora_ui::event_index::log_digest;
use pandora_ui::panels::event_form::{Form, FormRequest, FormState, Reason, kinds};
use pandora_ui::panels::events::journal::JournalIndex;
use pandora_ui::{
    DateInput, EventIndex, EventLimits, SpawnKindView, SpawnPreset, UiCommand, UiView,
};
use serde_json::json;
use support::{Scene, catalog};

const DAY_S: f64 = 86_400.0;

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
    scene.events.presets = [
        (SpawnKindView::Meteor, 1.0e5, 10.0),
        (SpawnKindView::Asteroid, 1.0e13, 1_000.0),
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

fn view_of(scene: &Scene, id: Option<ObjectId>, paused: bool) -> UiView<'_> {
    let state = id.and_then(|id| scene.states.get(&id));
    let mut view = scene.view(id, state, true);
    view.tdb_of_text = |text| {
        text.parse::<f64>()
            .map_or(DateInput::Format, DateInput::Tdb)
    };
    view.paused = paused;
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

fn raise_vy(form: &mut FormState) {
    let Some(Form::Modify(state)) = form.form_mut() else {
        panic!("formulaire de modification attendu");
    };
    let vy: f64 = state.velocity[1].trim().parse().expect("vy préremplie");
    state.velocity[1] = format!("{}", vy + 100.0);
}

// ---------------------------------------------------------------------------------------------------------------
// B1 : « maintenant » n'embarque un état que temps en pause
// ---------------------------------------------------------------------------------------------------------------

#[test]
fn a_velocity_change_now_is_refused_while_time_runs_and_emits_nothing() {
    let scene = scene();
    let c = catalog(Lang::En);
    let earth = scene.earth();
    let running = view_of(&scene, Some(earth), false);
    let mut form = FormState::default();
    form.open(FormRequest::Modify(earth), &running, &c);
    raise_vy(&mut form);
    let refusal = form.submit(&running).expect_err("refusé en marche");
    assert_eq!(refusal.reason, Reason::PauseForState);
    assert!(form.form().is_some(), "le formulaire reste ouvert");
    assert!(!refusal.message(&c).is_empty());
    // Les champs saisis sont gardés.
    let Some(Form::Modify(state)) = form.form() else {
        panic!("formulaire attendu");
    };
    assert!(state.velocity[1].trim().parse::<f64>().is_ok());
}

#[test]
fn a_velocity_change_now_is_accepted_while_paused() {
    let scene = scene();
    let c = catalog(Lang::En);
    let earth = scene.earth();
    let paused = view_of(&scene, Some(earth), true);
    let mut form = FormState::default();
    assert!(
        form.open(FormRequest::Modify(earth), &paused, &c)
            .is_empty()
    );
    raise_vy(&mut form);
    let commands = form.submit(&paused).expect("accepté en pause");
    assert!(
        matches!(commands.as_slice(), [UiCommand::SubmitNow { kind, .. }] if kind == "modify-body"),
        "{commands:?}"
    );
}

#[test]
fn a_refusal_offers_pause_and_keeps_the_form_filled() {
    let scene = scene();
    let c = catalog(Lang::En);
    let earth = scene.earth();
    let running = view_of(&scene, Some(earth), false);
    let mut form = FormState::default();
    form.open(FormRequest::Modify(earth), &running, &c);
    raise_vy(&mut form);
    form.submit(&running).expect_err("refusé");
    // Le bouton « Mettre en pause » émet Pause(true) sans fermer le formulaire.
    let ctx = egui::Context::default();
    let mut commands = Vec::new();
    let mut output = ctx.run_ui(egui::RawInput::default(), |_| {
        commands = pandora_ui::panels::event_form::show(&ctx, &mut form, &running, &c);
    });
    output.textures_delta.clear();
    assert!(commands.is_empty(), "pas de commande sans clic");
    assert!(form.form().is_some());
    // Une fois le temps en pause, le refus disparaît et l'envoi passe.
    let paused = view_of(&scene, Some(earth), true);
    let mut output = ctx.run_ui(egui::RawInput::default(), |_| {
        let _ = pandora_ui::panels::event_form::show(&ctx, &mut form, &paused, &c);
    });
    output.textures_delta.clear();
    assert!(form.refusal().is_none(), "refus levé");
    assert!(form.submit(&paused).is_ok());
}

#[test]
fn a_mass_change_now_stays_allowed_while_time_runs() {
    let scene = scene();
    let c = catalog(Lang::En);
    let earth = scene.earth();
    let running = view_of(&scene, Some(earth), false);
    let mut form = FormState::default();
    form.open(FormRequest::Modify(earth), &running, &c);
    let Some(Form::Modify(state)) = form.form_mut() else {
        panic!("formulaire attendu");
    };
    state.mass = "6e24".to_owned();
    assert!(form.submit(&running).is_ok());
}

/// Coche « Mettre en pause à l'impact », qui ne l'est plus d'office (demande de l'owner du 2026-12-24).
fn check_pause(form: &mut FormState) {
    match form.form_mut() {
        Some(Form::Spawn(s)) => s.pause_at_impact = true,
        _ => panic!("formulaire de création attendu"),
    }
}

#[test]
fn an_aimed_shot_now_is_refused_while_time_runs_and_accepted_while_paused() {
    let scene = scene();
    let c = catalog(Lang::En);
    let running = view_of(&scene, None, false);
    let mut form = FormState::default();
    form.open(FormRequest::Aim(moon(&scene)), &running, &c);
    check_pause(&mut form);
    let refusal = form.submit(&running).expect_err("tir refusé en marche");
    assert_eq!(refusal.reason, Reason::PauseForState);
    assert!(form.form().is_some());
    assert!(
        form.impact_watches().is_empty(),
        "aucune surveillance pour un tir refusé"
    );
    let paused = view_of(&scene, None, true);
    let commands = form.submit(&paused).expect("accepté en pause");
    assert!(
        commands
            .iter()
            .any(|c| matches!(c, UiCommand::SubmitNow { kind, .. } if kind == "spawn-body")),
        "{commands:?}"
    );
    assert_eq!(form.impact_watches().len(), 1);
}

// ---------------------------------------------------------------------------------------------------------------
// Constat 2 : un rejeu remplace des événements du milieu
// ---------------------------------------------------------------------------------------------------------------

fn envelope(id: u64, kind: &str, origin: EventOrigin, payload: serde_json::Value) -> EventEnvelope {
    EventEnvelope {
        id: EventId(id),
        seq: id,
        epoch_tdb_s: id as f64,
        kind: EventKind(kind.to_owned()),
        schema_version: 1,
        origin,
        payload,
    }
}

fn tidal(id: u64) -> EventEnvelope {
    envelope(
        id,
        "tidal-warning",
        EventOrigin::Simulation,
        json!({"primary": 5, "secondary": 6}),
    )
}

fn user(id: u64) -> EventEnvelope {
    envelope(
        id,
        "modify-body",
        EventOrigin::User,
        json!({"object": 3, "properties": []}),
    )
}

/// Même longueur, mêmes extrémités, contenu du milieu remplacé.
fn before_and_after() -> (EventLog, EventLog) {
    (
        EventLog::from_envelopes(vec![user(1), tidal(2), user(3), tidal(4), user(9)])
            .expect("journal"),
        EventLog::from_envelopes(vec![user(1), tidal(5), tidal(6), tidal(7), user(9)])
            .expect("journal"),
    )
}

#[test]
fn the_event_index_is_rebuilt_when_middle_events_are_replaced() {
    let (before, after) = before_and_after();
    assert_eq!(before.len(), after.len());
    let index = EventIndex::of(&before);
    assert!(index.contains(EventId(3)));
    let index = index.refreshed(&after);
    assert_eq!(index.builds(), 2, "reconstruit");
    assert!(!index.contains(EventId(3)) && index.contains(EventId(6)));
    assert_eq!(index.tidal_until((5, 6), 100.0), Some((3, 7.0)));
    assert_eq!(index.refreshed(&after).builds(), 2, "puis stable");
}

#[test]
fn the_journal_index_is_rebuilt_when_middle_events_are_replaced() {
    let mut scene = scene();
    let c = catalog(Lang::En);
    let (before, after) = before_and_after();
    scene.events.log = before;
    let index = JournalIndex::default().refreshed(&scene.view(None, None, true), &c);
    assert_eq!(index.builds(), 1);
    scene.events.log = after;
    let view = scene.view(None, None, true);
    let index = index.refreshed(&view, &c);
    assert_eq!(index.builds(), 2, "reconstruit");
    assert_eq!(index.refreshed(&view, &c).builds(), 2, "puis stable");
}

#[test]
fn the_digest_costs_little_for_ten_thousand_events() {
    let log = EventLog::from_envelopes((0..10_000).map(user).collect()).expect("journal");
    let mut samples = Vec::new();
    for _ in 0..101 {
        let begun = Instant::now();
        let digest = log_digest(std::hint::black_box(&log));
        samples.push(begun.elapsed().as_secs_f64() * 1.0e6);
        std::hint::black_box(digest);
    }
    samples.sort_by(f64::total_cmp);
    let median = samples[samples.len() / 2];
    eprintln!("condensé : médiane {median:.1} µs pour 10 000 événements");
    // Cible : 50 µs (profil de test optimisé).
    assert!(median < 50.0, "{median:.1} µs");
}

// ---------------------------------------------------------------------------------------------------------------
// 3a : rattachement par date d'impact
// ---------------------------------------------------------------------------------------------------------------

#[test]
fn a_shot_is_linked_by_its_impact_epoch_not_only_by_name_and_date() {
    let mut scene = scene();
    let c = catalog(Lang::En);
    let v = view_of(&scene, None, true);
    let mut form = FormState::default();
    form.open(FormRequest::Aim(moon(&scene)), &v, &c);
    let name = match form.form() {
        Some(Form::Spawn(s)) => s.name.clone(),
        _ => panic!("formulaire de création attendu"),
    };
    check_pause(&mut form);
    form.submit(&v).expect("commandes");
    let impact = form.impact_watches()[0]
        .impact_epoch_tdb_s
        .expect("date d'impact");
    let t = scene.t_tdb_s;
    let shot = |id: u64, epoch: f64, impact: f64| EventEnvelope {
        id: EventId(id),
        seq: id,
        epoch_tdb_s: epoch,
        kind: EventKind(kinds::SPAWN_BODY.to_owned()),
        schema_version: 1,
        origin: EventOrigin::User,
        payload: json!({
            "name": name, "kind": "meteor",
            "trajectory": { "frame": "aimed", "impact_epoch_tdb_s": impact }
        }),
    };
    // Un tir plus ancien du même nom, plus proche de la date, mais visé ailleurs dans le temps ; le bon est un peu plus
    // loin dans le journal.
    scene.events.log =
        EventLog::from_envelopes(vec![shot(76, t, impact + 1.0), shot(77, t + 10.0, impact)])
            .expect("journal");
    let view = view_of(&scene, None, true);
    form.track_watches(&view, &EventIndex::of(view.event_log));
    assert_eq!(form.impact_watches()[0].event, Some(EventId(77)));
}
