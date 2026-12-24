//! U4e (plan U4 § 4, test e5b, A-37) : les surveillances d'impact sont retirées par un `Rejected` qui suit le tir, et
//! ne sont plus purgées au bout de 180 images.

#[allow(dead_code)]
mod support;

use pandora_i18n::Lang;
use pandora_model::{MessageKey, ObjectId};
use pandora_ui::panels::event_form::{Form, FormRequest, FormState};
use pandora_ui::{
    EventIndex, EventLimits, HostNoticeView, NoticeSeverity, SpawnKindView, SpawnPreset, UiView,
};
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
    scene.events.presets = vec![SpawnPreset {
        kind: SpawnKindView::Meteor,
        mass_kg: 1.2e7,
        radius_m: 10.0,
    }];
    scene
}

fn moon(scene: &Scene) -> ObjectId {
    scene
        .objects
        .iter()
        .find(|o| o.name == "Moon")
        .expect("Lune")
        .id
}

fn view<'a>(scene: &'a Scene, notices: &'a [HostNoticeView]) -> UiView<'a> {
    let mut view = scene.view(None, None, true);
    view.paused = true;
    view.notices = notices;
    view
}

fn rejection() -> HostNoticeView {
    HostNoticeView {
        key: MessageKey::from_static("world-event-rejected"),
        args: Vec::new(),
        severity: NoticeSeverity::Warning,
        report: None,
        event: None,
    }
}

/// Un tir visé soumis : une surveillance en attente.
fn shot(scene: &Scene, notices: &[HostNoticeView]) -> FormState {
    shot_in(FormState::default(), scene, notices)
}

fn shot_in(mut form: FormState, scene: &Scene, notices: &[HostNoticeView]) -> FormState {
    let v = view(scene, notices);
    form.open(FormRequest::Aim(moon(scene)), &v, &catalog(Lang::En));
    // La case n'est plus cochée d'office (demande de l'owner du 2026-12-24).
    match form.form_mut() {
        Some(Form::Spawn(s)) => s.pause_at_impact = true,
        _ => panic!("formulaire de tir"),
    }
    form.submit(&v).expect("tir");
    assert_eq!(form.impact_watches().len(), 1);
    form
}

fn track(form: &mut FormState, scene: &Scene, notices: &[HostNoticeView]) {
    let v = view(scene, notices);
    form.track_watches(&v, &EventIndex::of(v.event_log));
}

#[test]
fn a_rejection_after_the_shot_removes_its_watch() {
    let scene = scene();
    let mut notices = Vec::new();
    let mut form = shot(&scene, &notices);
    track(&mut form, &scene, &notices);
    assert_eq!(form.impact_watches().len(), 1, "en attente de l'hôte");
    notices.push(rejection());
    track(&mut form, &scene, &notices);
    assert!(form.impact_watches().is_empty(), "retirée au refus");
}

#[test]
fn an_old_rejection_does_not_remove_a_later_watch() {
    let scene = scene();
    let notices = vec![rejection()];
    // L'interface suit les notices à chaque image : le refus est déjà connu quand le tir part.
    let mut form = FormState::default();
    track(&mut form, &scene, &notices);
    let mut form = shot_in(form, &scene, &notices);
    track(&mut form, &scene, &notices);
    assert_eq!(form.impact_watches().len(), 1);
}

#[test]
fn a_long_replay_does_not_lose_the_pause_at_impact() {
    let scene = scene();
    let notices = Vec::new();
    let mut form = shot(&scene, &notices);
    for _ in 0..2_000 {
        track(&mut form, &scene, &notices);
    }
    assert_eq!(form.impact_watches().len(), 1, "toujours en attente");
}

#[test]
fn the_watches_are_cleared_when_the_world_is_replaced() {
    let scene = scene();
    let mut form = shot(&scene, &[]);
    form.clear_watches();
    assert!(form.impact_watches().is_empty());
}
