//! Lot A4b d'E2.2a : la supernova à l'écran (EF-56, EF-59) et les deux défauts du bandeau vus en vrai. Modèles purs et
//! vrai `Ui::frame` sans fenêtre ; les parcours sur l'hôte sont dans `app/tests/e22a_supernova_ui.rs`.

mod kit;
#[allow(dead_code)]
mod support;

use std::cell::Cell;
use std::rc::Rc;

use egui_kittest::kittest::Queryable;
use pandora_events::{
    EventEnvelope, EventKind, EventLog, EventOrigin, Report, SystemCause, SystemReport,
};
use pandora_i18n::Lang;
use pandora_model::{
    CategoryId, EventId, MessageKey, ObjectId, ObjectStore, PropertyKey, Provenance, Quantity, Unit,
};
use pandora_ui::names::display_name;
use pandora_ui::panels::event_form::supernova::{self, Tone};
use pandora_ui::panels::event_form::{Form, FormRequest, FormState};
use pandora_ui::panels::events::journal::{Entry, JournalIndex, row_text};
use pandora_ui::panels::inspector;
use pandora_ui::panels::supernova_report::{cited_by_supernova, energy_rows};
use pandora_ui::supernova::{
    Forecast, ForecastError, ForecastView, KickView, RemnantNature, RemnantView,
};
use pandora_ui::{HostNoticeView, NoticeSeverity, SupernovaFeed, SupernovaRequest};
use serde_json::{Value, json};
use support::{Scene, catalog};

const SUN: ObjectId = ObjectId(0);

fn plain(text: &str) -> String {
    text.replace(['\u{2068}', '\u{2069}'], "")
}

fn envelope(id: u64, kind: &str, payload: Value) -> EventEnvelope {
    EventEnvelope {
        id: EventId(id),
        seq: id,
        epoch_tdb_s: 10.0,
        kind: EventKind(kind.to_owned()),
        schema_version: 1,
        origin: EventOrigin::User,
        payload,
    }
}

fn named(scene: &Scene, name: &str) -> ObjectId {
    let found = scene.objects.iter().find(|o| o.name == name);
    found.unwrap_or_else(|| panic!("{name}")).id
}

fn supernova_event(scene: &Scene, mark: &str) -> EventEnvelope {
    let of = |name: &str, ratio: f64, possible: bool| {
        json!({ "object": named(scene, name).0, "distance_m": 1.5e11, "ratio": ratio,
            "destruction_possible": possible, "inside_max_radius": false })
    };
    let received = json!([of("Jupiter", 0.198613, false), of("Earth", 410.571, true)]);
    envelope(
        1,
        "supernova",
        json!({ "object": 0, "seed": 1, "record": { "mark": mark, "received": received } }),
    )
}

fn scene_after(mark: &str) -> Scene {
    let mut scene = Scene::reference();
    let event = supernova_event(&scene, mark);
    scene.events.log = EventLog::from_envelopes(vec![event]).expect("journal");
    scene.events.statuses.applied = scene.events.log.iter().map(Into::into).last();
    scene.t_tdb_s = 50.0;
    scene
}

/// La scène où le Soleil est un reste de catégorie `category`.
fn remnant_scene(category: &str, mark: &str) -> Scene {
    let mut scene = Scene::reference();
    let mut all: Vec<_> = scene.objects.iter().cloned().collect();
    let sun = all.iter_mut().find(|o| o.id == SUN).expect("Soleil");
    sun.category = CategoryId::new(category);
    let mut put = |key: &str, value_si: f64, unit| {
        let provenance = Provenance::Created { event: EventId(1) };
        let quantity = Quantity {
            value_si,
            unit,
            provenance,
        };
        sun.properties.insert(PropertyKey::new(key), quantity);
    };
    put("effective_temperature", 1_698_156.0, Unit::K);
    put("luminosity", 9.18e26, Unit::W);
    put("rotation_period", 2.2e6, Unit::S);
    put(mark, 1.0, Unit::Dimensionless);
    let mut registry = support::categories();
    registry = registry_with(registry, category);
    scene.categories = registry;
    scene.objects = ObjectStore::empty()
        .with_objects(all, &scene.categories)
        .expect("objets");
    scene
}

struct Remnant(&'static str, &'static str);

impl pandora_model::Category for Remnant {
    fn id(&self) -> CategoryId {
        CategoryId::new(self.0)
    }
    fn label(&self) -> MessageKey {
        MessageKey::from_static(self.1)
    }
    fn properties(&self) -> &[pandora_model::PropertySpec] {
        &[]
    }
    fn dynamics_role(&self) -> pandora_model::DynamicsRole {
        pandora_model::DynamicsRole::Massive
    }
    fn render_hint(&self, _object: &pandora_model::Object) -> pandora_model::RenderHint {
        pandora_model::RenderHint::Point
    }
}

fn registry_with(
    registry: pandora_model::CategoryRegistry,
    category: &str,
) -> pandora_model::CategoryRegistry {
    let added = if category == "black_hole" {
        Remnant("black_hole", "category-black-hole")
    } else {
        Remnant("neutron_star", "category-neutron-star")
    };
    registry
        .register(std::sync::Arc::new(added))
        .expect("catégorie")
}

/// Prévision du tirage 256,8 km/s ; une valeur saisie y est rendue telle quelle, comme le moteur (`kick_of`).
fn neutron_forecast(request: SupernovaRequest, mentions: Vec<&'static str>) -> Forecast {
    Forecast {
        request,
        seed: request.seed.unwrap_or(7),
        outcome: Ok(ForecastView {
            remnant: Some(RemnantView {
                nature: RemnantNature::NeutronStar,
                mass_solar: 1.314,
                radius_m: 12_450.0,
            }),
            kick: Some(KickView {
                speed_m_per_s: request.speed_m_per_s.unwrap_or(256_765.6),
                direction: request.direction.unwrap_or([0.0, 0.6, -0.8]),
            }),
            mentions,
        }),
    }
}

fn state(form: &FormState) -> &supernova::SupernovaState {
    match form.form() {
        Some(Form::Supernova(state)) => state,
        other => panic!("{other:?}"),
    }
}

/// Répond à la demande du formulaire, comme l'hôte avant chaque image.
fn answer(form: &mut FormState, mentions: &[&'static str]) {
    let request = form.supernova_request(3.0e7).expect("demande");
    form.set_supernova_feed(SupernovaFeed {
        forecast: Some(neutron_forecast(request, mentions.to_vec())),
        ..SupernovaFeed::default()
    });
}

/// La scène avec la borne de vitesse que l'hôte fournit (0,1 c).
fn limited() -> Scene {
    let mut scene = Scene::reference();
    scene.events.limits.speed_max_m_per_s = 3.0e7;
    scene
}

fn opened(scene: &Scene, lang: Lang) -> FormState {
    let view = scene.view(Some(SUN), None, true);
    let mut form = FormState::default();
    form.open(FormRequest::Supernova(SUN), &view, &catalog(lang));
    form
}

const MARKS: [&str; 2] = [
    "event-warning-supernova-off-model",
    "event-warning-supernova-advanced",
];

#[test]
fn ef56_the_form_says_the_forecast_with_off_model_and_advanced_told_apart() {
    let scene = Scene::reference();
    for lang in [Lang::Fr, Lang::En] {
        let c = catalog(lang);
        let view = scene.view(Some(SUN), None, true);
        let mut form = opened(&scene, lang);
        let pending = supernova::model(state(&form), &view, &c);
        assert_eq!(pending.lines[0].0, c.tr("ui-supernova-pending", &[]));
        assert!(!pending.kick);
        answer(&mut form, &MARKS);
        let shown = supernova::model(state(&form), &view, &c);
        assert_eq!(shown.lines[0].1, Tone::OffModel);
        assert_eq!(shown.lines[1].1, Tone::Advanced);
        let remnant: Vec<String> = shown.remnant.iter().map(|l| plain(l)).collect();
        let expected = match lang {
            Lang::Fr => [
                "Une étoile à neutrons.",
                "Masse : 1,31 fois celle du Soleil.",
                "Rayon : 12,4 km.",
            ],
            _ => [
                "A neutron star.",
                "Mass: 1.31 times that of the Sun.",
                "Radius: 12.4 km.",
            ],
        };
        assert_eq!(remnant[..2], expected[..2], "{remnant:?}");
        assert!(remnant[2].contains("km"), "{remnant:?}");
        assert!(shown.kick);
    }
}

#[test]
fn tx49_only_edited_values_leave_and_the_draw_can_be_restored_or_redone() {
    let scene = limited();
    let view = scene.view(Some(SUN), None, true);
    let mut form = opened(&scene, Lang::En);
    let refused = supernova::submission(state(&form), &view);
    assert!(refused.is_err(), "sans prévision, rien ne part");
    answer(&mut form, &MARKS);
    let sent = supernova::submission(state(&form), &view).expect("soumission");
    assert_eq!(sent.kind, "supernova");
    assert_eq!(sent.payload, json!({ "object": 0, "seed": 7 }));

    let edit = |form: &mut FormState, change: &dyn Fn(&mut supernova::SupernovaState)| {
        if let Some(Form::Supernova(state)) = form.form_mut() {
            change(state);
        }
    };
    edit(&mut form, &|s| s.speed = Some("270".to_owned()));
    let stale = supernova::submission(state(&form), &view);
    assert!(
        stale.is_err(),
        "la prévision n'est pas encore celle de la saisie"
    );
    answer(&mut form, &MARKS);
    let sent = supernova::submission(state(&form), &view).expect("soumission");
    assert_eq!(sent.payload["chosen_speed_m_per_s"], 270_000.0);
    assert!(sent.payload.get("chosen_direction").is_none());

    edit(&mut form, &|s| {
        s.reset_kick();
        s.direction = Some(["0".to_owned(), "1".to_owned(), "0".to_owned()]);
    });
    answer(&mut form, &MARKS);
    let sent = supernova::submission(state(&form), &view).expect("soumission");
    assert!(sent.payload.get("chosen_speed_m_per_s").is_none());
    assert_eq!(sent.payload["chosen_direction"], json!([0.0, 1.0, 0.0]));

    edit(&mut form, &|s| s.redraw());
    assert_eq!(state(&form).seed, Some(8));
    assert!(state(&form).speed.is_none() && state(&form).direction.is_none());
}

#[test]
fn invalid_kick_values_are_refused_with_a_message() {
    let scene = limited();
    let view = scene.view(Some(SUN), None, true);
    let c = catalog(Lang::En);
    let cases = [
        ("-1", ["0", "0", "1"], "ui-supernova-error-speed"),
        ("NaN", ["0", "0", "1"], "ui-supernova-error-speed"),
        ("1e9", ["0", "0", "1"], "ui-supernova-error-speed"),
        ("10", ["0", "0", "0"], "ui-supernova-error-direction"),
        ("10", ["x", "0", "1"], "ui-supernova-error-direction"),
    ];
    for (speed, direction, key) in cases {
        let mut form = opened(&scene, Lang::En);
        answer(&mut form, &MARKS);
        if let Some(Form::Supernova(s)) = form.form_mut() {
            s.speed = Some(speed.to_owned());
            s.direction = Some(direction.map(str::to_owned));
        }
        assert_eq!(form.supernova_request(3.0e7), None, "{speed} {direction:?}");
        let refusal = supernova::submission(state(&form), &view).expect_err("refus");
        assert!(refusal.message(&c).contains(&c.tr(key, &[])), "{key}");
    }
}

#[test]
fn a_refused_forecast_is_said_and_nothing_leaves() {
    let scene = Scene::reference();
    let view = scene.view(Some(SUN), None, true);
    let c = catalog(Lang::En);
    let mut form = opened(&scene, Lang::En);
    let request = form.supernova_request(3.0e7).expect("demande");
    form.set_supernova_feed(SupernovaFeed {
        forecast: Some(Forecast {
            request,
            seed: 1,
            outcome: Err(ForecastError::LastMassive),
        }),
        ..SupernovaFeed::default()
    });
    let shown = supernova::model(state(&form), &view, &c);
    assert!(plain(&shown.lines[0].0).contains("last massive body"));
    assert!(supernova::submission(state(&form), &view).is_err());
}

#[test]
fn po9_destroy_is_offered_for_cited_bodies_only_and_the_energy_table_reads_plainly() {
    let scene = scene_after("advanced-by-you");
    let c = catalog(Lang::Fr);
    let earth = named(&scene, "Earth");
    let view = scene.view(Some(earth), None, true);
    assert!(cited_by_supernova(&view, earth));
    assert!(!cited_by_supernova(&view, named(&scene, "Mars")));
    let rows = energy_rows(EventId(1), &view, &c);
    assert_eq!(rows.len(), 2);
    assert_eq!((rows[0].object, rows[0].destroy), (earth, true));
    assert_eq!(plain(&rows[0].energy), "411 fois");
    assert_eq!(
        rows[0].note,
        c.tr("event-supernova-destruction-possible", &[])
    );
    assert_eq!(plain(&rows[1].energy), "0,199 fois");
    assert!(rows[1].note.is_empty());

    let label = c.tr("ui-supernova-destroy", &[]);
    let mut h = kit::harness(&scene, Some(earth), |_| {});
    h.get_by_label(&catalog(Lang::En).tr("ui-supernova-destroy", &[]))
        .click();
    h.run();
    let title = plain(&catalog(Lang::En).tr(
        "ui-destroy-title",
        &[("name", pandora_i18n::Arg::Str("Earth"))],
    ));
    assert_eq!(
        h.state().ui.disruption_target(),
        Some(earth),
        "{label} {title}"
    );
    assert!(h.state().ui.disruption_destroys());

    // Annulée : l'événement n'est plus au journal, plus rien à proposer.
    let empty = Scene::reference();
    assert!(!cited_by_supernova(
        &empty.view(Some(earth), None, true),
        earth
    ));
}

#[test]
fn ef59_the_journal_marks_off_model_and_advanced_by_you() {
    for (mark, key) in [
        ("off-model", "ui-disrupt-off-model-short"),
        ("advanced-by-you", "ui-journal-advanced-short"),
    ] {
        let scene = scene_after(mark);
        let c = catalog(Lang::Fr);
        let view = scene.view(None, None, true);
        let entries = JournalIndex::default().refreshed(&view, &c);
        let Some(Entry::Single(row)) = entries.entries().first() else {
            panic!("ligne du journal");
        };
        let text = row_text(row, &view, &c);
        assert_eq!(text.kind, "Supernova");
        let short = text.off_model.map(|(short, _)| short);
        assert_eq!(short, Some(c.tr(key, &[])), "{mark}");
    }
}

#[test]
fn ef56_the_neutron_star_sheet_keeps_marks_and_drops_stale_values() {
    let scene = remnant_scene("neutron_star", "advanced_by_user");
    for (lang, name, temperature) in [
        (
            Lang::Fr,
            "Étoile à neutrons (Soleil)",
            "1,7 million de K — estimation",
        ),
        (Lang::En, "Neutron star (Sun)", "1.7 million K — estimate"),
    ] {
        let c = catalog(lang);
        let sun = scene.objects.get(SUN).expect("reste");
        assert_eq!(plain(&display_name(sun, &c)), name);
        let m = inspector::rows(&scene.view(Some(SUN), None, true), &c).expect("fiche");
        let values: Vec<String> = m.rows.iter().map(|r| plain(&r.value)).collect();
        assert!(values.iter().any(|v| v == temperature), "{values:?}");
        let rotation = c.tr("ui-creator-rotation", &[]);
        assert!(m.rows.iter().all(|r| r.label != rotation));
        let tx14 = c.tr("ui-creator-tx14", &[]);
        assert!(m.rows.iter().any(|r| r.marks.contains(&tx14)));
        let advanced = c.tr("event-warning-supernova-advanced", &[]);
        assert!(m.rows[0].marks.contains(&advanced), "{:?}", m.rows[0].marks);
        // La recherche le trouve sous ce nom.
        let entries = pandora_ui::names::search_entries(&scene.objects, &scene.categories, &c);
        let found = entries.iter().find(|e| e.id == SUN).expect("cherché");
        assert!(found.names.iter().any(|n| plain(n) == name));
    }
}

#[test]
fn tx52_the_black_hole_sheet_has_no_temperature_and_no_brightness() {
    let scene = remnant_scene("black_hole", "off_model");
    let c = catalog(Lang::En);
    let m = inspector::rows(&scene.view(Some(SUN), None, true), &c).expect("fiche");
    for key in ["ui-row-temperature", "ui-row-luminosity"] {
        let label = c.tr(key, &[]);
        assert!(m.rows.iter().all(|r| r.label != label), "{key}");
    }
    assert!(
        m.notes
            .contains(&c.tr("event-warning-supernova-black-hole", &[]))
    );
    assert_eq!(plain(&m.rows[0].value), "Black hole (Sun)");
}

#[test]
fn po4_a_body_out_of_reach_says_so_on_its_sheet() {
    let scene = Scene::reference();
    let earth = named(&scene, "Earth");
    let mut h = kit::harness(&scene, Some(earth), |_| {});
    let text = catalog(Lang::En).tr("ui-inspector-beyond-zone", &[]);
    assert!(h.query_by_label(&text).is_none());
    h.state_mut().ui.set_supernova_feed(SupernovaFeed {
        out_of_reach: Some(earth),
        ..SupernovaFeed::default()
    });
    h.run();
    assert!(h.query_by_label(&text).is_some());
}

fn notice(event: u64, key: &'static str, report: Option<Report>) -> HostNoticeView {
    HostNoticeView {
        key: MessageKey::from_static(key),
        args: vec![("event".to_owned(), event.to_string())],
        severity: NoticeSeverity::Info,
        report,
        event: Some(EventId(event)),
    }
}

#[test]
fn the_applied_line_leaves_with_its_cancelled_event() {
    let mut logged = Scene::reference();
    let event = envelope(1, "remove-body", json!({ "object": 4 }));
    logged.events.log = EventLog::from_envelopes(vec![event]).expect("journal");
    logged.t_tdb_s = 50.0;
    let empty = Scene::reference();
    let notices = [notice(1, "ui-notice-event-applied", None)];
    let text =
        |h: &egui_kittest::Harness<'_, kit::App>| h.query_by_label_contains("applied").is_some();
    let cancelled = Rc::new(Cell::new(false));
    let seen = Rc::clone(&cancelled);
    let mut h = kit::harness(&logged, None, |view| {
        view.notices = &notices;
        if seen.get() {
            view.event_log = &empty.events.log;
        }
    });
    assert!(text(&h), "la ligne est là tant que l'événement existe");
    cancelled.set(true);
    h.run();
    assert!(!text(&h), "annulé : la ligne part");
}

#[test]
fn a_second_banner_line_is_not_clipped_under_a_three_line_one() {
    let mut scene = Scene::reference();
    let event = envelope(1, "supernova", json!({ "object": 0 }));
    scene.events.log = EventLog::from_envelopes(vec![event]).expect("journal");
    scene.t_tdb_s = 50.0;
    let report = Report {
        title: MessageKey::from_static("event-report-disruption"),
        items: Vec::new(),
        warnings: [
            "event-warning-disruption-off-model",
            "event-warning-disruption-dispersal",
            "event-warning-disruption-two-clusters",
        ]
        .map(MessageKey::from_static)
        .to_vec(),
        system: Some(std::sync::Arc::new(SystemReport {
            cause: SystemCause::Disruption,
            subjects: Vec::new(),
            from_tdb_s: 0.0,
            to_tdb_s: 1.0,
            bodies: Vec::new(),
            counted: Default::default(),
        })),
    };
    let long = notice(1, "event-report-disruption", Some(report));
    let second = HostNoticeView {
        key: MessageKey::from_static("ui-notice-event-applied"),
        args: vec![("event".to_owned(), "1".to_owned())],
        severity: NoticeSeverity::Warning,
        report: None,
        event: None,
    };
    let one = [long.clone()];
    let two = [second, long];
    let added = Rc::new(Cell::new(false));
    let seen = Rc::clone(&added);
    let mut h = kit::harness(&scene, None, |view| {
        view.notices = if seen.get() { &two } else { &one };
    });
    added.set(true);
    h.run();
    let banner = h
        .ctx
        .memory(|m| m.area_rect(egui::Id::new("ui-notices")))
        .expect("bandeau");
    let line = h.get_by_label_contains("applied").rect();
    assert!(banner.contains_rect(line), "{line:?} hors de {banner:?}");
}

#[test]
fn a_planned_supernova_says_the_forecast_is_for_the_shown_date() {
    let scene = limited();
    let view = scene.view(Some(SUN), None, true);
    let c = catalog(Lang::Fr);
    let mut form = opened(&scene, Lang::Fr);
    answer(&mut form, &MARKS);
    let phrase = c.tr("ui-disrupt-at-shown-date", &[]);
    let says = |form: &FormState| {
        let shown = supernova::model(state(form), &view, &c);
        shown.lines.iter().any(|(line, _)| *line == phrase)
    };
    assert!(!says(&form));
    if let Some(Form::Supernova(s)) = form.form_mut() {
        s.when.mode = pandora_ui::panels::event_form::when::WhenMode::Date;
    }
    assert!(says(&form));
}

/// Borne de vitesse de l'hôte, m/s (0,1 c), et vitesse propre de l'étoile : le moteur borne leur somme.
const SPEED_LIMIT: f64 = 29_979_245.8;
const STAR_SPEED: f64 = 30_000.0;

fn host_answers(h: &mut egui_kittest::Harness<'_, kit::App>) {
    let ui = &mut h.state_mut().ui;
    let forecast = ui.supernova_request(SPEED_LIMIT).map(|request| {
        let speed = request.speed_m_per_s.unwrap_or(0.0);
        if speed + STAR_SPEED >= SPEED_LIMIT {
            Forecast {
                request,
                seed: request.seed.unwrap_or(7),
                outcome: Err(ForecastError::SpeedOutOfRange),
            }
        } else {
            neutron_forecast(request, Vec::new())
        }
    });
    ui.set_supernova_feed(SupernovaFeed {
        forecast,
        offered: Some(SUN),
        out_of_reach: None,
    });
}

/// Tape `text` dans le champ, une touche par image. Rend le texte du champ (`None` : il a disparu) et la demande.
fn typed(field: &str, text: &str) -> (Option<String>, Option<SupernovaRequest>) {
    use egui::accesskit::Role;
    let mut scene = Scene::reference();
    scene.events.limits.speed_max_m_per_s = SPEED_LIMIT;
    let mut h = kit::harness(&scene, Some(SUN), |_| {});
    pandora_ui::panels::event_form::request_open(&h.ctx, FormRequest::Supernova(SUN));
    h.run();
    for _ in 0..3 {
        host_answers(&mut h);
        h.run();
    }
    h.get_by_role_and_label(Role::TextInput, field).focus();
    h.run();
    for c in text.chars() {
        h.event(egui::Event::Text(c.to_string()));
        h.run();
        host_answers(&mut h);
        h.run();
    }
    let shown = h.query_by_role_and_label(Role::TextInput, field).map(|n| {
        egui_kittest::kittest::NodeT::accesskit_node(&n)
            .value()
            .unwrap_or_default()
    });
    (shown, h.state().ui.supernova_request(SPEED_LIMIT))
}

/// Relecture d'A4b, M1 : la prévision porte la valeur saisie ; la comparer au texte rendait le champ au tirage.
#[test]
fn a_typed_speed_is_never_replaced_by_the_draw() {
    for (text, expected) in [("300.0", 300_000.0), ("0.05", 50.0), ("0.0", 0.0)] {
        let (shown, request) = typed("Speed", text);
        assert_eq!(shown.as_deref(), Some(text));
        assert_eq!(request.expect("demande").speed_m_per_s, Some(expected));
    }
    let (_, back) = typed("Speed", "256.8");
    assert_eq!(
        back.expect("demande").speed_m_per_s,
        None,
        "le tirage retapé"
    );
}

/// Relecture d'A4b, M2 : le moteur borne étoile + impulsion ; le champ reste là pour corriger.
#[test]
fn a_speed_the_engine_refuses_can_still_be_corrected() {
    let (shown, _) = typed("Speed", "29960");
    assert_eq!(shown.as_deref(), Some("29960"));
}

/// Une direction minuscule ou énorme part normée : le moteur la refuserait sinon.
#[test]
fn a_tiny_or_huge_direction_is_sent_normalised() {
    let scene = limited();
    for c in ["1e-200", "1e200"] {
        let mut form = opened(&scene, Lang::En);
        answer(&mut form, &MARKS);
        if let Some(Form::Supernova(s)) = form.form_mut() {
            s.direction = Some(["0".to_owned(), c.to_owned(), "0".to_owned()]);
        }
        let request = form.supernova_request(3.0e7).expect("demande");
        assert_eq!(request.direction, Some([0.0, 1.0, 0.0]), "{c}");
    }
}

/// Relecture d'A4b, m1 et m2 : autour d'un reste, on place des astres comme autour de l'étoile.
#[test]
fn bodies_are_placed_around_a_remnant_as_around_its_star() {
    use pandora_ui::creator::CreatorKind;
    use pandora_ui::panels::event_form::spawn::SmallBody;
    let proposed = |scene: &Scene| {
        let view = scene.view(Some(SUN), None, true);
        [
            FormRequest::Spawn(SmallBody::Asteroid),
            FormRequest::Create(CreatorKind::Planet),
        ]
        .map(|request| {
            let mut form = FormState::default();
            form.open(request, &view, &catalog(Lang::En));
            form.refresh_creator(&view);
            match form.form() {
                Some(Form::Spawn(s)) => format!("{:?} {:?}", s.position, s.velocity),
                Some(Form::Creator(s)) => format!(
                    "{:?} {} {}",
                    s.centre,
                    s.orbit.semi_major,
                    s.distance_unit().0
                ),
                other => panic!("{other:?}"),
            }
        })
    };
    let star = proposed(&Scene::reference());
    assert!(star[0].contains("2.7"), "{star:?}");
    for category in ["neutron_star", "black_hole"] {
        let scene = remnant_scene(category, "off_model");
        assert_eq!(proposed(&scene), star, "{category}");
    }
}

/// Vu en vrai le 2026-12-29 : les champs préremplis gardaient le point décimal en français.
#[test]
fn the_drawn_speed_follows_the_language() {
    use egui::accesskit::Role;
    for (lang, label, expected) in [(Lang::Fr, "Vitesse", "256,8"), (Lang::En, "Speed", "256.8")] {
        let mut scene = Scene::reference();
        scene.events.limits.speed_max_m_per_s = SPEED_LIMIT;
        let mut h = kit::harness(&scene, Some(SUN), |_| {});
        h.state_mut().ui = pandora_ui::Ui::new(catalog(lang));
        pandora_ui::panels::event_form::request_open(&h.ctx, FormRequest::Supernova(SUN));
        h.run();
        for _ in 0..3 {
            host_answers(&mut h);
            h.run();
        }
        let field = h.get_by_role_and_label(Role::TextInput, label);
        let shown = egui_kittest::kittest::NodeT::accesskit_node(&field).value();
        assert_eq!(shown.as_deref(), Some(expected));
    }
}
