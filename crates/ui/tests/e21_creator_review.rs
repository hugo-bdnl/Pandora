//! E2.1, lot 3 : un test par défaut de comportement relevé par la revue (M1 à M4, mineurs 1 à 9) et par l'essai à
//! l'écran (V1 à V6).

#[allow(dead_code)]
mod support;

#[allow(dead_code)]
#[path = "support/creator.rs"]
mod creator;

use creator::{PLANET, STAR, answer, catalog, open, scene, state, state_mut, with_creations};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use pandora_i18n::Lang;
use pandora_model::{ObjectId, PropertyKey};
use pandora_ui::creator::{
    BodyInfo, CentreChoice, CoreRefusal, CreatorEvaluation, CreatorKind, CurrentAnswer,
    CurrentOrbit, DefaultMark, HostFeed, Linked, PlaneChoice,
};
use pandora_ui::panels::event_form::creator::PlacementChoice;
use pandora_ui::panels::event_form::creator::model::{self, model};
use pandora_ui::panels::event_form::{self, FormRequest, FormState, request_open};
use pandora_ui::panels::inspector;
use pandora_ui::{Ui, UiCommand, UiView};
use support::Scene;

const LANGS: [Lang; 2] = [Lang::Fr, Lang::En];
const NEW_WARNING: [&str; 2] = [
    "Nouvel avertissement : lisez-le, puis validez à nouveau",
    "New warning: read it, then confirm again",
];
const UNBOUND: [&str; 2] = [
    "Orbite non liée : aucun élément actuel. Saisissez une orbite pour déplacer l'astre.",
    "Unbound orbit: no current elements. Enter a new orbit to move the body.",
];
const LOST: [&str; 2] = [
    "Le calcul du créateur s'est arrêté : redémarrez Pandora.",
    "The creator computation has stopped: restart Pandora.",
];
const NO_CENTRE: [&str; 2] = [
    "Choisissez le centre de l'orbite",
    "Choose the centre of the orbit",
];
const TX05: [&str; 2] = [
    "Valeur par défaut : convention de Pandora, aucune loi ne la prédit",
    "Default value: Pandora convention, no law predicts it",
];

fn pick(text: [&str; 2], lang: Lang) -> &str {
    match lang {
        Lang::Fr => text[0],
        Lang::En => text[1],
    }
}

/// `images` images du formulaire seul, et les commandes rendues.
fn frames(form: &mut FormState, view: &UiView<'_>, images: usize) -> Vec<UiCommand> {
    let ctx = egui::Context::default();
    let catalog = catalog(Lang::En);
    let mut commands = Vec::new();
    for _ in 0..images {
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            commands.extend(event_form::show(ui.ctx(), form, view, &catalog));
        });
        output.textures_delta.clear();
    }
    commands
}

fn modification(scene: &Scene, id: ObjectId) -> FormState {
    let mut form = FormState::default();
    form.set_feed(HostFeed {
        body: Some(BodyInfo {
            creator: true,
            centre: Some(CentreChoice::Body(scene.earth())),
            ..BodyInfo::unknown(id)
        }),
        ..HostFeed::default()
    });
    let view = scene.view_of(id);
    let _ = form.open(FormRequest::Modify(id), &view, &catalog(Lang::En));
    form.refresh_creator(&view);
    form
}

fn orbit_around(centre: ObjectId, plane: PlaneChoice, semi_major_au: f64) -> CurrentOrbit {
    CurrentOrbit {
        centre: CentreChoice::Body(centre),
        plane,
        semi_major_axis_m: semi_major_au * pandora_ui::creator::units::AU_M,
        eccentricity: 0.1,
        inclination_rad: 0.0,
        ascending_node_rad: 0.0,
        arg_periapsis_rad: 0.0,
        mean_anomaly_rad: 1.0,
    }
}

/// Répond à la saisie courante avec une orbite actuelle (ou son absence).
fn answer_orbit(form: &mut FormState, view: &UiView<'_>, current: CurrentAnswer) {
    form.refresh_creator(view);
    let current_state = state(form);
    let revision = current_state.draft().expect("saisie").revision;
    let assessed = creator::quiet(current_state);
    form.set_feed(HostFeed {
        evaluation: Some(CreatorEvaluation {
            revision,
            result: Ok(assessed),
            current_orbit: Some(current),
        }),
        ..form.feed().clone()
    });
    form.refresh_creator(view);
}

fn payload(form: &FormState) -> serde_json::Value {
    state(form).draft().expect("saisie").payload.clone()
}

// M1
#[test]
fn m1_a_pending_submission_does_not_leave_with_a_warning_never_shown() {
    let scene = scene();
    let view = scene.view(None, None, true);
    let mut form = open(&view, FormRequest::Create(CreatorKind::Planet), Lang::En);
    let _ = frames(&mut form, &view, 2);
    assert!(form.submit(&view).is_err());
    let earth = scene.earth();
    answer(&mut form, &view, |a| a.warnings = vec![(3, vec![earth])]);
    let sent = frames(&mut form, &view, 3);
    assert!(sent.is_empty(), "rien ne part : {sent:?}");
    assert!(form.form().is_some(), "le formulaire reste ouvert");
    assert!(!state(&form).submit_pending());
    for lang in LANGS {
        let shown = form
            .refusal()
            .expect("dit pourquoi")
            .message(&catalog(lang));
        assert_eq!(shown, pick(NEW_WARNING, lang));
    }
    // Un nouvel appui, avertissement lu, envoie.
    assert!(form.submit(&view).is_ok());
}

#[test]
fn m1_a_pending_submission_leaves_when_the_answer_warns_of_nothing() {
    let scene = scene();
    let view = scene.view(None, None, true);
    let mut form = open(&view, FormRequest::Create(CreatorKind::Planet), Lang::En);
    let _ = frames(&mut form, &view, 2);
    assert!(form.submit(&view).is_err());
    answer(&mut form, &view, |_| {});
    let sent = frames(&mut form, &view, 2);
    assert!(
        sent.iter()
            .any(|c| matches!(c, UiCommand::SubmitNow { .. })),
        "{sent:?}"
    );
}

// M2
#[test]
fn m2_changing_the_centre_of_a_modification_replaces_the_plane_and_the_elements() {
    let scene = with_creations(scene());
    let view = scene.view_of(PLANET);
    let earth = scene.earth();
    let mut form = modification(&scene, PLANET);
    state_mut(&mut form).set_placement(&view, PlacementChoice::Orbit);
    answer_orbit(
        &mut form,
        &view,
        CurrentAnswer::Bound(orbit_around(earth, PlaneChoice::CenterEquator, 0.01)),
    );
    state_mut(&mut form).centre = Some(STAR);
    answer_orbit(
        &mut form,
        &view,
        CurrentAnswer::Bound(orbit_around(STAR, PlaneChoice::EclipticJ2000, 2.0)),
    );
    assert_eq!(state(&form).orbit.semi_major, "2");
    assert_eq!(
        state(&form).plane,
        None,
        "le plan prérempli n'est pas un choix"
    );
    assert!(payload(&form)["orbit"].get("plane").is_none());
}

// M3
#[test]
fn m3_an_orbit_that_follows_a_running_time_asks_for_the_pause_instead_of_waiting() {
    let scene = with_creations(scene());
    let mut form = modification(&scene, PLANET);
    let mut view = scene.view_of(PLANET);
    state_mut(&mut form).set_placement(&view, PlacementChoice::Orbit);
    state_mut(&mut form).centre = Some(STAR);
    view.paused = false;
    let refusal = form.submit(&view).expect_err("temps en marche");
    assert_eq!(
        refusal.reason,
        pandora_ui::panels::event_form::refusal::Reason::PauseForState
    );
    assert!(!state(&form).submit_pending(), "rien ne partira plus tard");
}

#[test]
fn m3_any_new_input_cancels_a_pending_submission() {
    let scene = scene();
    let view = scene.view(None, None, true);
    let mut form = open(&view, FormRequest::Create(CreatorKind::Planet), Lang::En);
    assert!(form.submit(&view).is_err());
    state_mut(&mut form).mass = "3".into();
    form.refresh_creator(&view);
    answer(&mut form, &view, |_| {});
    assert!(frames(&mut form, &view, 3).is_empty());
    assert!(!state(&form).submit_pending());
}

// M4
#[test]
fn m4_a_warning_names_the_body_being_created_as_typed() {
    let scene = scene();
    let view = scene.view(None, None, true);
    let mut form = open(&view, FormRequest::Create(CreatorKind::Planet), Lang::En);
    state_mut(&mut form).name = "Vulcan".into();
    let (earth, new) = (scene.earth(), ObjectId(4_294_967_296));
    answer(&mut form, &view, |a| {
        a.body = Some(new);
        a.warnings = vec![(3, vec![earth, new])];
    });
    let warnings = model(state(&form), &view, &catalog(Lang::En)).warnings;
    assert!(
        warnings[0].contains("Earth, Vulcan") && !warnings[0].contains('#'),
        "{warnings:?}"
    );
}

// V1, mineur 1
#[test]
fn v1_an_untouched_modification_shows_the_current_values_and_waits_for_nothing() {
    let scene = with_creations(scene());
    let view = scene.view_of(PLANET);
    let form = modification(&scene, PLANET);
    let shown = model(state(&form), &view, &catalog(Lang::En));
    let computed: Vec<&str> = shown.rows.iter().map(|r| r.computed.as_str()).collect();
    assert!(!computed.contains(&"—"), "{computed:?}");
    assert!(computed.contains(&"0.72"), "{computed:?}");
    assert_eq!(shown.pending, None);
}

#[test]
fn minor1_nothing_is_said_pending_under_a_refusal() {
    let scene = scene();
    let view = scene.view(None, None, true);
    let mut form = open(&view, FormRequest::Create(CreatorKind::Planet), Lang::En);
    let revision = state(&form).draft().expect("saisie").revision;
    form.set_feed(HostFeed {
        evaluation: Some(CreatorEvaluation {
            revision,
            result: Err(CoreRefusal::FractionSum),
            current_orbit: None,
        }),
        ..HostFeed::default()
    });
    form.refresh_creator(&view);
    let shown = model(state(&form), &view, &catalog(Lang::En));
    assert!(shown.refusal.is_some());
    assert_eq!(shown.pending, None);
}

// V3
#[test]
fn v3_one_line_per_criterion_lists_every_body_once() {
    let scene = scene();
    let view = scene.view(None, None, true);
    let mut form = open(&view, FormRequest::Create(CreatorKind::Planet), Lang::En);
    let ids = scene.ids();
    let (a, b, c) = (ids[1], ids[2], ids[3]);
    answer(&mut form, &view, |assessed| {
        assessed.warnings = vec![(3, vec![a, c]), (3, vec![b, c]), (1, vec![a, b])];
    });
    let warnings = model(state(&form), &view, &catalog(Lang::En)).warnings;
    assert_eq!(warnings.len(), 2, "{warnings:?}");
    let name = |id| pandora_ui::creator::texts::name_of(&view, &catalog(Lang::En), id);
    for id in [a, b, c] {
        assert_eq!(warnings[0].matches(&name(id)).count(), 1, "{warnings:?}");
    }
}

/// Fenêtre du formulaire seule, à la taille d'écran donnée.
fn window(scene: &Scene, size: [f32; 2], lang: Lang) -> Harness<'_, FormState> {
    let catalog = catalog(lang);
    let mut asked = false;
    let mut harness = Harness::builder()
        .with_size(egui::vec2(size[0], size[1]))
        .build_ui_state(
            move |ui, form: &mut FormState| {
                let view = scene.view(None, None, true);
                if !asked {
                    request_open(ui.ctx(), FormRequest::Create(CreatorKind::Planet));
                    asked = true;
                }
                let ctx = ui.ctx().clone();
                let _ = event_form::show(&ctx, form, &view, &catalog);
            },
            FormState::default(),
        );
    harness.run();
    harness
}

fn warn_a_lot(harness: &mut Harness<'_, FormState>, scene: &Scene) {
    let view = scene.view(None, None, true);
    let ids = scene.ids();
    answer(harness.state_mut(), &view, |a| {
        a.warnings = (1..=7).map(|c| (c, ids.clone())).collect();
    });
    harness.run();
}

// V4
#[test]
fn v4_buttons_and_warnings_stay_on_screen_and_do_not_move() {
    let scene = scene();
    for size in [[1536.0, 864.0], [1280.0, 720.0]] {
        let mut harness = window(&scene, size, Lang::En);
        let before = harness.get_by_label("Create").rect();
        warn_a_lot(&mut harness, &scene);
        let after = harness.get_by_label("Create").rect();
        assert!(after.max.y <= size[1], "{size:?} {after:?}");
        assert!(
            (after.min.y - before.min.y).abs() < 0.5,
            "{before:?} {after:?}"
        );
        let warning = harness
            .query_all_by_label_contains("Orbit probably unstable")
            .next()
            .expect("avertissement")
            .rect();
        assert!(
            warning.min.y >= 0.0 && warning.min.y < after.min.y,
            "{size:?} {warning:?} {after:?}"
        );
    }
}

// V5
#[test]
fn v5_the_form_leaves_the_centre_of_the_screen_free() {
    let scene = scene();
    for size in [[1920.0, 1080.0], [1536.0, 864.0]] {
        let mut harness = window(&scene, size, Lang::Fr);
        warn_a_lot(&mut harness, &scene);
        let title = harness.get_by_label("Nouvelle planète").rect();
        assert!(title.center().x < size[0] / 4.0, "{size:?} {title:?}");
        for label in ["Créer", "Annuler", "Masse"] {
            let rect = harness
                .query_all_by_label(label)
                .next()
                .expect(label)
                .rect();
            assert!(rect.max.x < size[0] * 0.35, "{size:?} {label} {rect:?}");
        }
    }
}

#[test]
fn v5_the_form_takes_the_place_of_the_type_chooser() {
    let scene = scene();
    let mut asked = false;
    let ui = Ui::new(catalog(Lang::En));
    let scene = &scene;
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1920.0, 1080.0))
        .build_ui_state(
            move |egui_ui, ui: &mut Ui| {
                let view = scene.view(None, None, true);
                let ctx = egui_ui.ctx().clone();
                if asked {
                    let _ = ui.frame(&ctx, &view);
                } else {
                    let _ = ui.frame(&ctx, &view);
                    asked = true;
                }
            },
            ui,
        );
    harness.run_steps(2);
    harness.get_by_label("Events").click();
    harness.run_steps(3);
    harness.get_by_label("Create a planet").click();
    harness.run_steps(3);
    assert!(harness.query_by_label("New planet").is_some());
    assert!(harness.query_by_label("Create a star").is_none());
}

// V6, champs alignés
#[test]
fn v6_the_fields_are_aligned_in_a_column() {
    let scene = scene();
    for lang in LANGS {
        let harness = window(&scene, [1920.0, 1080.0], lang);
        let fields = match lang {
            Lang::Fr => ["Masse", "Demi-grand axe", "Longitude du nœud ascendant"],
            Lang::En => ["Mass", "Semi-major axis", "Longitude of ascending node"],
        };
        let lefts: Vec<f32> = fields
            .iter()
            .map(|label| {
                harness
                    .query_all_by_label(label)
                    .map(|n| n.rect())
                    .max_by(|a, b| a.min.x.total_cmp(&b.min.x))
                    .expect(label)
                    .min
                    .x
            })
            .collect();
        assert!(
            lefts.iter().all(|x| (x - lefts[0]).abs() < 0.5),
            "{lang:?} {lefts:?}"
        );
    }
}

#[test]
fn v6_a_convention_is_a_quiet_default_not_a_computed_warning() {
    let scene = with_creations(scene());
    for lang in LANGS {
        let view = scene.view(None, None, true);
        let mut form = open(&view, FormRequest::Create(CreatorKind::Planet), lang);
        answer(&mut form, &view, |a| {
            a.values[1].mark = DefaultMark::Convention
        });
        let shown = model(state(&form), &view, &catalog(lang));
        let albedo = shown
            .rows
            .iter()
            .find(|r| r.linked == Linked::Albedo)
            .expect("albédo");
        assert_eq!(albedo.lock_label, pick(["par défaut", "default"], lang));
        assert!(albedo.marks.is_empty(), "{:?}", albedo.marks);
        assert_eq!(albedo.quiet, vec![pick(TX05, lang).to_owned()]);
        let view = scene.view_of(PLANET);
        let info = BodyInfo {
            creator: true,
            ..BodyInfo::unknown(PLANET)
        };
        let panel = inspector::rows_with(&view, &catalog(lang), Some(&info)).expect("panneau");
        assert!(
            panel
                .rows
                .iter()
                .all(|r| !r.marks.iter().any(|m| m == pick(TX05, lang)))
        );
        assert!(
            panel
                .rows
                .iter()
                .any(|r| r.quiet.iter().any(|m| m == pick(TX05, lang)))
        );
    }
}

// Mineurs 2 et 8
#[test]
fn minor2_an_unbound_body_is_said_so_and_is_not_moved_by_default() {
    let scene = with_creations(scene());
    let view = scene.view_of(PLANET);
    let mut form = modification(&scene, PLANET);
    state_mut(&mut form).set_placement(&view, PlacementChoice::Orbit);
    let earth = scene.earth();
    answer_orbit(
        &mut form,
        &view,
        CurrentAnswer::Unbound(CentreChoice::Body(earth)),
    );
    assert_eq!(state(&form).orbit.semi_major, "");
    for lang in LANGS {
        let notes = model(state(&form), &view, &catalog(lang)).notes;
        assert!(notes.iter().any(|n| n == pick(UNBOUND, lang)), "{notes:?}");
    }
    assert!(payload(&form).get("orbit").is_none());
}

#[test]
fn minor8_choosing_orbit_without_touching_it_sends_no_orbit() {
    let scene = with_creations(scene());
    let view = scene.view_of(PLANET);
    let earth = scene.earth();
    let mut form = modification(&scene, PLANET);
    state_mut(&mut form).set_placement(&view, PlacementChoice::Orbit);
    assert!(payload(&form).get("orbit").is_none());
    answer_orbit(
        &mut form,
        &view,
        CurrentAnswer::Bound(orbit_around(earth, PlaneChoice::CenterEquator, 0.01)),
    );
    assert!(payload(&form).get("orbit").is_none());
    assert!(form.submit(&view).is_err(), "rien n'est changé");
    state_mut(&mut form).orbit.eccentricity = "0.2".into();
    form.refresh_creator(&view);
    assert!(payload(&form).get("orbit").is_some());
}

// Mineur 3
#[test]
fn minor3_the_panel_reads_two_stars_from_the_host_not_from_every_object() {
    let scene = with_creations(scene());
    let earth = scene.earth();
    let view = scene.view_of(earth);
    let tx11 = |lit: bool| {
        let info = BodyInfo {
            lit_by_two_stars: lit,
            ..BodyInfo::unknown(earth)
        };
        inspector::rows_with(&view, &catalog(Lang::En), Some(&info))
            .expect("panneau")
            .notes
            .iter()
            .any(|n| n.contains("eclipses of the other star"))
    };
    assert!(tx11(true));
    assert!(!tx11(false));
}

// Mineur 4
#[test]
fn minor4_a_lost_computation_is_said_and_nothing_stays_pending() {
    let scene = scene();
    let view = scene.view(None, None, true);
    let mut form = open(&view, FormRequest::Create(CreatorKind::Planet), Lang::En);
    form.set_feed(HostFeed {
        evaluator_lost: true,
        ..HostFeed::default()
    });
    form.refresh_creator(&view);
    for lang in LANGS {
        let shown = model(state(&form), &view, &catalog(lang));
        assert_eq!(shown.refusal.as_deref(), Some(pick(LOST, lang)));
        assert_eq!(shown.pending, None);
    }
    assert!(form.submit(&view).is_err());
    assert!(!state(&form).submit_pending());
}

// Mineur 6
#[test]
fn minor6_a_missing_orbit_centre_is_named() {
    let scene = scene();
    let view = scene.view(None, None, true);
    let mut form = open(&view, FormRequest::Create(CreatorKind::Planet), Lang::En);
    state_mut(&mut form).centre = None;
    form.refresh_creator(&view);
    for lang in LANGS {
        let shown = model(state(&form), &view, &catalog(lang));
        assert_eq!(shown.refusal.as_deref(), Some(pick(NO_CENTRE, lang)));
    }
}

// Mineur 7
#[test]
fn minor7_the_pair_list_does_not_offer_the_centre_itself() {
    let scene = scene();
    let view = scene.view(None, None, true);
    let mut form = open(&view, FormRequest::Create(CreatorKind::Planet), Lang::En);
    let earth = scene.earth();
    state_mut(&mut form).centre = Some(earth);
    let pair = model::pair_bodies(state(&form), &view, &catalog(Lang::En));
    assert!(!pair.is_empty());
    assert!(pair.iter().all(|(id, _)| *id != earth));
}

// Mineur 9
#[test]
fn minor9_a_prefilled_composition_is_written_as_typed() {
    let mut scene = with_creations(scene());
    let mut planet = scene.objects.get(PLANET).expect("planète").clone();
    planet
        .properties
        .get_mut(&PropertyKey::new("ice_fraction"))
        .expect("glace")
        .value_si = 0.07;
    let others: Vec<_> = scene
        .objects
        .iter()
        .filter(|o| o.id != PLANET)
        .cloned()
        .chain([planet])
        .collect();
    scene.objects = pandora_model::ObjectStore::empty()
        .with_objects(others, &scene.categories)
        .expect("objets");
    let form = modification(&scene, PLANET);
    assert_eq!(state(&form).ice, "7");
}
