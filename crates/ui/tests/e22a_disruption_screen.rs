//! Lot A3b d'E2.2a : la rupture à l'écran (EF-65, EF-59) et les défauts du rapport de système vus en vrai.

mod kit;
#[allow(dead_code)]
mod support;

use std::collections::BTreeMap;
use std::sync::Arc;

use egui_kittest::kittest::Queryable;
use pandora_events::{
    BodyRef, BodyReport, BodyValues, Elements, EventEnvelope, EventKind, EventLog, EventOrigin,
    Motion, Report, SystemCause, SystemReport, Temperature, Verdict,
};
use pandora_i18n::{Arg, Lang};
use pandora_model::{
    CategoryId, EventId, MessageKey, ObjectId, ObjectStore, PropertyKey, Provenance, Quantity,
    RegionId, Unit,
};
use pandora_ui::names::{display_name, is_catalog_body, is_moon, party_name};
use pandora_ui::panels::event_form::{Form, FormRequest, FormState, disrupt};
use pandora_ui::panels::events::journal::{Entry, JournalIndex, row_text};
use pandora_ui::panels::impact_report::ReportsState;
use pandora_ui::panels::inspector;
use pandora_ui::panels::notices;
use pandora_ui::panels::reports::ReportsPanelState;
use pandora_ui::panels::system_report::model;
use pandora_ui::{
    DisruptionFeed, EventIndex, Forecast, ForecastError, ForecastView, HostNoticeView,
    NoticeSeverity, SkipView, UiCommand,
};
use serde_json::{Value, json};
use support::{Scene, catalog, fake_utc};

const AU: f64 = 149_597_870_700.0;
const LANGS: [Lang; 2] = [Lang::Fr, Lang::En];
/// Second amas d'un astre des données : `2^31 + id` (plage de `content::events::disruption`).
const FRAGMENT: u64 = 1 << 31;

fn plain(text: &str) -> String {
    text.replace(['\u{2068}', '\u{2069}'], "")
}

fn envelope(id: u64, epoch: f64, kind: &str, payload: Value) -> EventEnvelope {
    EventEnvelope {
        id: EventId(id),
        seq: id,
        epoch_tdb_s: epoch,
        kind: EventKind(kind.to_owned()),
        schema_version: 1,
        origin: EventOrigin::User,
        payload,
    }
}

fn scene_with(events: Vec<EventEnvelope>, t: f64) -> Scene {
    let mut scene = Scene::reference();
    scene.events.log = EventLog::from_envelopes(events).expect("journal");
    scene.t_tdb_s = t;
    scene
}

fn flag() -> Quantity {
    Quantity {
        value_si: 1.0,
        unit: Unit::Dimensionless,
        provenance: Provenance::Created { event: EventId(1) },
    }
}

/// La scène où `of` est devenu un amas ; `second` ajoute le second amas, `off_model` la marque.
fn broken(mut scene: Scene, of: ObjectId, second: bool, off_model: bool) -> Scene {
    let mut all: Vec<_> = scene.objects.iter().cloned().collect();
    let at = all.iter().position(|o| o.id == of).expect("astre");
    let mut cluster = all[at].clone();
    cluster.category = CategoryId::new("debris_cluster");
    cluster
        .properties
        .insert(PropertyKey::new("debris"), flag());
    if off_model {
        cluster
            .properties
            .insert(PropertyKey::new("off_model"), flag());
    }
    all[at] = cluster.clone();
    if second {
        cluster.id = ObjectId(FRAGMENT + of.0);
        cluster.horizons_id = None;
        all.push(cluster);
    }
    scene.objects = ObjectStore::empty()
        .with_objects(all, &scene.categories)
        .expect("objets");
    scene
}

fn named(scene: &Scene, name: &str) -> ObjectId {
    scene
        .objects
        .iter()
        .find(|o| o.name == name)
        .unwrap_or_else(|| panic!("{name}"))
        .id
}

fn disruption(id: u64, object: ObjectId, off_model: bool) -> EventEnvelope {
    envelope(
        id,
        10.0,
        "disruption",
        json!({"object": object.0, "cause": "forced", "record": {"off_model": off_model}}),
    )
}

#[test]
fn tx41_a_cluster_is_named_as_such_and_two_clusters_differ_in_both_languages() {
    let scene = Scene::reference();
    let titan = named(&scene, "Titan");
    let scene = broken(scene, titan, true, false);
    for (lang, first, second) in [
        (
            Lang::Fr,
            "Amas de débris (Titan)",
            "Amas de débris 2 (Titan)",
        ),
        (
            Lang::En,
            "Debris cluster (Titan)",
            "Debris cluster 2 (Titan)",
        ),
    ] {
        let c = catalog(lang);
        let shown = |id: ObjectId| plain(&display_name(scene.objects.get(id).expect("amas"), &c));
        assert_eq!(shown(titan), first);
        assert_eq!(shown(ObjectId(FRAGMENT + titan.0)), second);
        let view = scene.view(None, None, true);
        assert!(!is_moon(&view, titan.0), "un amas n'est pas une lune");
    }
    // La recherche et les étiquettes lisent le même nom.
    let c = catalog(Lang::Fr);
    let entries = pandora_ui::names::search_entries(&scene.objects, &scene.categories, &c);
    let found = entries
        .iter()
        .find(|e| e.id == titan)
        .expect("amas cherché");
    assert!(
        found
            .names
            .iter()
            .any(|n| plain(n) == "Amas de débris (Titan)"),
        "{:?}",
        found.names
    );
}

#[test]
fn an_absorbed_second_cluster_keeps_a_cluster_name_and_is_no_catalog_asteroid() {
    let titan = named(&Scene::reference(), "Titan");
    let second = FRAGMENT + titan.0;
    assert!(!is_catalog_body(second));
    assert!(is_catalog_body(1 << 20), "les masses-tests le restent");
    let impact = envelope(
        2,
        20.0,
        "impact",
        json!({"target": 3, "projectile": second}),
    );
    let mut scene = scene_with(vec![disruption(1, titan, false), impact], 50.0);
    // Les deux amas ont quitté le monde.
    let all: Vec<_> = scene
        .objects
        .iter()
        .filter(|o| o.id != titan)
        .cloned()
        .collect();
    scene.objects = ObjectStore::empty()
        .with_objects(all, &scene.categories)
        .expect("objets");
    let view = scene.view(None, None, true);
    let c = catalog(Lang::Fr);
    assert_eq!(
        plain(&party_name(&view, &c, second)),
        "Amas de débris 2 (Titan)"
    );
    assert_eq!(
        plain(&party_name(&view, &c, titan.0)),
        "Amas de débris (Titan)"
    );
    assert!(!is_moon(&view, titan.0));
    let index = EventIndex::of(&scene.events.log);
    assert!(
        !index.get(EventId(2)).expect("impact").catalog_projectile,
        "son impact a sa propre ligne"
    );
}

#[test]
fn tx41_tx45_the_cluster_sheet_says_what_it_is() {
    let scene = Scene::reference();
    let titan = named(&scene, "Titan");
    let marked = broken(Scene::reference(), titan, false, true);
    let unmarked = broken(Scene::reference(), titan, false, false);
    for lang in LANGS {
        let c = catalog(lang);
        let m = inspector::rows(&marked.view(Some(titan), None, true), &c).expect("fiche");
        assert_eq!(m.category, c.tr("category-debris-cluster", &[]));
        assert!(
            m.notes
                .contains(&c.tr("event-warning-disruption-dispersal", &[]))
        );
        let off = c.tr("event-warning-disruption-off-model", &[]);
        assert!(m.rows[0].marks.contains(&off), "{:?}", m.rows[0].marks);
        let m = inspector::rows(&unmarked.view(Some(titan), None, true), &c).expect("fiche");
        assert!(!m.rows[0].marks.contains(&off));
        // Hors de son cas : aucune de ces phrases sur la lune intacte.
        let m = inspector::rows(&scene.view(Some(titan), None, true), &c).expect("fiche");
        assert!(
            m.notes
                .iter()
                .all(|n| !n.contains(&c.tr("event-warning-disruption-dispersal", &[])))
        );
    }
}

#[test]
fn ca235_the_button_is_offered_only_when_the_host_says_so() {
    let scene = Scene::reference();
    let titan = named(&scene, "Titan");
    let c = catalog(Lang::En);
    let label = c.tr("ui-disrupt-button", &[]);
    let mut h = kit::harness(&scene, Some(titan), |_| {});
    assert!(h.query_by_label(&label).is_none(), "rien d'offert");
    h.state_mut().ui.set_disruption_feed(DisruptionFeed {
        offered: Some(titan),
        forecast: None,
    });
    h.run();
    h.get_by_label(&label).click();
    h.run();
    assert_eq!(h.state().ui.disruption_target(), Some(titan));
}

fn forecast(object: ObjectId, outcome: Result<ForecastView, ForecastError>) -> DisruptionFeed {
    DisruptionFeed {
        offered: Some(object),
        forecast: Some(Forecast { object, outcome }),
    }
}

#[test]
fn tx45_the_form_announces_the_clusters_and_off_model_before_validation() {
    let scene = Scene::reference();
    let titan = named(&scene, "Titan");
    for lang in LANGS {
        let c = catalog(lang);
        let view = scene.view(Some(titan), None, true);
        let mut form = FormState::default();
        form.open(FormRequest::Disrupt(titan), &view, &c);
        let lines = |form: &FormState| {
            let Some(Form::Disrupt(state)) = form.form() else {
                panic!("formulaire de rupture attendu")
            };
            disrupt::model(state, &view, &c)
                .lines
                .into_iter()
                .map(|(text, _)| plain(&text))
                .collect::<Vec<_>>()
        };
        let has = |lines: &[String], key: &str| lines.contains(&plain(&c.tr(key, &[])));
        assert!(has(&lines(&form), "ui-disrupt-pending"));
        assert!(form.submit(&view).is_err(), "sans prévision, rien ne part");

        form.set_disruption_feed(forecast(
            titan,
            Ok(ForecastView {
                clusters: 1,
                off_model: true,
            }),
        ));
        let shown = lines(&form);
        assert!(has(&shown, "ui-disrupt-one-cluster"), "{shown:?}");
        assert!(has(&shown, "event-warning-disruption-off-model"));
        assert!(!has(&shown, "event-warning-disruption-two-clusters"));

        form.set_disruption_feed(forecast(
            titan,
            Ok(ForecastView {
                clusters: 2,
                off_model: false,
            }),
        ));
        let shown = lines(&form);
        assert!(has(&shown, "ui-disrupt-two-clusters"), "{shown:?}");
        assert!(has(&shown, "event-warning-disruption-two-clusters"));
        assert!(!has(&shown, "event-warning-disruption-off-model"));

        form.set_disruption_feed(forecast(titan, Err(ForecastError::RequiresNBody)));
        let name = c.tr("body-titan", &[]);
        let refused = c.tr("event-requires-n-body", &[("object", Arg::Str(&name))]);
        assert_eq!(lines(&form), [plain(&refused)]);
        assert!(form.submit(&view).is_err());
        assert!(form.form().is_some(), "le formulaire reste ouvert");
    }
}

#[test]
fn p3_a_validated_form_sends_the_disruption_now_or_at_a_date() {
    let scene = Scene::reference();
    let titan = named(&scene, "Titan");
    let c = catalog(Lang::En);
    let view = scene.view(Some(titan), None, true);
    let ready = forecast(
        titan,
        Ok(ForecastView {
            clusters: 1,
            off_model: true,
        }),
    );
    let mut form = FormState::default();
    form.open(FormRequest::Disrupt(titan), &view, &c);
    form.set_disruption_feed(ready);
    let commands = form.submit(&view).expect("validé");
    assert_eq!(
        commands,
        [
            UiCommand::SubmitNow {
                kind: "disruption".to_owned(),
                payload: json!({"object": titan.0, "cause": "forced"}),
            },
            // Le formulaire avait mis le temps en pause : il le relance (D76).
            UiCommand::Pause(false),
        ]
    );

    let mut view = scene.view(Some(titan), None, true);
    view.tdb_of_text = |_| pandora_ui::DateInput::Tdb(2.0e9);
    form.open(FormRequest::Disrupt(titan), &view, &c);
    form.set_disruption_feed(ready);
    let Some(Form::Disrupt(state)) = form.form_mut() else {
        panic!("formulaire")
    };
    state.when.mode = pandora_ui::panels::event_form::when::WhenMode::Date;
    state.when.text = "2063-05-18 00:00:00".to_owned();
    let commands = form.submit(&view).expect("planifié");
    assert!(
        matches!(&commands[..], [UiCommand::Submit { kind, epoch_tdb_s, .. }, UiCommand::Pause(false)]
            if kind == "disruption" && *epoch_tdb_s == 2.0e9),
        "{commands:?}"
    );
}

#[test]
fn ca233_the_journal_names_the_cluster_and_marks_off_model_once_applied() {
    let titan = named(&Scene::reference(), "Titan");
    let mut scene = broken(
        scene_with(vec![disruption(1, titan, true)], 50.0),
        titan,
        false,
        true,
    );
    let c = catalog(Lang::Fr);
    let read = |scene: &Scene| {
        let view = scene.view(None, None, true);
        let index = JournalIndex::default().refreshed(&view, &c);
        let [Entry::Single(row)] = index.entries() else {
            panic!("une ligne")
        };
        row_text(row, &view, &c)
    };
    assert!(
        read(&scene).off_model.is_none(),
        "planifié : `record` ne se lit pas"
    );
    scene.events.statuses.applied = Some(pandora_events::EventKey {
        epoch_tdb_s: 10.0,
        seq: 1,
    });
    let text = read(&scene);
    assert_eq!(plain(&text.object), "Amas de débris (Titan)");
    assert_eq!(text.kind, c.tr("ui-event-kind-disruption", &[]));
    let (mark, hint) = text.off_model.expect("marque");
    assert_eq!(mark, c.tr("ui-disrupt-off-model-short", &[]));
    assert_eq!(hint, c.tr("event-warning-disruption-off-model", &[]));
}

fn report_notice(id: u64, title: &'static str, system: Option<SystemReport>) -> HostNoticeView {
    let title = MessageKey::from_static(title);
    HostNoticeView {
        key: title.clone(),
        args: Vec::new(),
        severity: NoticeSeverity::Info,
        report: Some(Report {
            title,
            items: Vec::new(),
            warnings: Vec::new(),
            system: system.map(Arc::new),
        }),
        event: Some(EventId(id)),
    }
}

#[test]
fn a_star_below_the_limit_has_its_own_text_in_the_journal_and_the_banner() {
    let scene = Scene::reference();
    let sun = named(&scene, "Sun");
    let titan = named(&scene, "Titan");
    let warning = |id, secondary: ObjectId| {
        envelope(
            id,
            10.0,
            "tidal-warning",
            json!({"primary": 3, "secondary": secondary.0}),
        )
    };
    for (body, key_journal, key_banner) in [
        (
            sun,
            "ui-journal-tidal-star-group",
            "ui-notice-tidal-star-group",
        ),
        (titan, "ui-journal-tidal-group", "ui-notice-tidal-group"),
    ] {
        let scene = scene_with(vec![warning(1, body)], 50.0);
        let notices = [report_notice(1, "event-report-tidal", None)];
        for lang in LANGS {
            let c = catalog(lang);
            let mut view = scene.view(None, None, true);
            view.notices = &notices;
            let args = [
                (
                    "body",
                    Arg::Str(&c.tr(
                        &format!("body-{}", if body == sun { "sun" } else { "titan" }),
                        &[],
                    )),
                ),
                ("primary", Arg::Str(&c.tr("body-earth", &[]))),
                ("count", Arg::Int(1)),
                ("date", Arg::Str("2000-01-01 12:00:10")),
            ];
            let index = JournalIndex::default().refreshed(&view, &c);
            let [Entry::Group(group)] = index.entries() else {
                panic!("un groupe")
            };
            assert_eq!(
                plain(&group.text(&view, &c).summary),
                plain(&c.tr(key_journal, &args))
            );
            let rows = notices::rows(&view, &[], &c);
            assert_eq!(plain(&rows[0].text), plain(&c.tr(key_banner, &args)));
        }
    }
}

#[test]
fn a_disruption_ignored_for_too_many_bodies_says_why() {
    let titan = named(&Scene::reference(), "Titan");
    let mut scene = scene_with(vec![disruption(1, titan, false)], 50.0);
    let detail = "P-B : au plus 8 systèmes et 64 corps massifs".to_owned();
    let args = vec![("detail".to_owned(), detail)];
    scene.events.statuses.skipped.insert(
        EventId(1),
        SkipView {
            key: MessageKey::from_static("sim-invalid"),
            args: args.clone(),
        },
    );
    let notices = [HostNoticeView {
        key: MessageKey::from_static("sim-invalid"),
        args,
        severity: NoticeSeverity::Warning,
        report: None,
        event: Some(EventId(1)),
    }];
    for lang in LANGS {
        let c = catalog(lang);
        let why = c.tr("ui-disrupt-too-many-bodies", &[]);
        let mut view = scene.view(None, None, true);
        view.notices = &notices;
        let rows = notices::rows(&view, &[], &c);
        assert_eq!(rows[0].text, why);
        assert_eq!(rows[0].detail, None, "pas de texte technique");
        let index = JournalIndex::default().refreshed(&view, &c);
        let [Entry::Single(row)] = index.entries() else {
            panic!("une ligne")
        };
        let text = row_text(row, &view, &c);
        assert!(text.status.contains(&why), "{}", text.status);
        assert_eq!(text.detail, None);
    }
}

#[test]
fn ca230_the_disruption_is_listed_in_reports_under_the_cluster_name() {
    let titan = named(&Scene::reference(), "Titan");
    let scene = broken(
        scene_with(vec![disruption(1, titan, false)], 50.0),
        titan,
        false,
        false,
    );
    let view = scene.view(None, None, true);
    let c = catalog(Lang::Fr);
    let index = EventIndex::of(&scene.events.log);
    let (mut panel, held) = (ReportsPanelState::default(), ReportsState::default());
    let listing = panel.listing(&view, &index, &held);
    assert_eq!(listing.len(), 1, "listé même sans rapport gardé");
    let entry = panel.entry(&listing, 0, &view, &held, &c);
    assert_eq!(entry.title, c.tr("event-report-disruption", &[]));
    assert_eq!(plain(&entry.bodies), "Amas de débris (Titan)");
}

// ---- Défauts du rapport de système vus en vrai ----

fn body(id: u64, name: &str) -> BodyRef {
    BodyRef {
        id: ObjectId(id),
        name: name.to_owned(),
        horizons_id: None,
    }
}

fn orbit(period_d: f64) -> BodyValues {
    BodyValues {
        host: vec![body(1, "Sun-X")],
        distance_m: Some(AU),
        motion: Motion::Bound(Elements {
            semi_major_axis_m: AU,
            eccentricity: 0.1,
            inclination_rad: 0.0,
            period_s: period_d * 86_400.0,
            periapsis_m: 0.9 * AU,
            mu_m3_per_s2: 1.3e20,
        }),
        temperature: Temperature::Equilibrium(200.0),
    }
}

fn row(id: u64, name: &str, before: BodyValues, after: BodyValues) -> BodyReport {
    BodyReport {
        body: body(id, name),
        region: RegionId(0),
        category: CategoryId::new("planet"),
        verdict: Verdict::Present,
        also_released: false,
        note: None,
        remnant: None,
        before: Some(before),
        after: Some(after),
    }
}

fn report(cause: SystemCause, bodies: Vec<BodyReport>) -> SystemReport {
    SystemReport {
        cause,
        subjects: vec![body(2, "Titan")],
        from_tdb_s: 0.123_456,
        to_tdb_s: 86_400.987_654,
        bodies,
        counted: BTreeMap::new(),
    }
}

#[test]
fn the_report_period_is_given_to_the_second() {
    let c = catalog(Lang::Fr);
    let t = model(&report(SystemCause::OnDemand, Vec::new()), &c, fake_utc);
    let heading = plain(&t.heading.expect("période"));
    assert_eq!(heading, "Du 2000-01-01 12:00:00 au 2000-01-02 12:00:00 UTC");
}

#[test]
fn a_body_without_any_value_shows_one_dash_not_an_arrow() {
    let empty = BodyValues {
        host: Vec::new(),
        distance_m: None,
        motion: Motion::None,
        temperature: Temperature::NoEmission,
    };
    let sun = row(1, "Sun-X", empty.clone(), empty);
    let t = model(
        &report(SystemCause::OnDemand, vec![sun]),
        &catalog(Lang::En),
        fake_utc,
    );
    assert_eq!(t.rows[0].distance, "—");
    assert_eq!(t.rows[0].host, "—");
    assert_eq!(t.rows[0].orbit, "—");
}

#[test]
fn a_period_reads_in_hours_days_or_years() {
    for (period_d, fr, en) in [
        (0.319, "7,66 h", "7.66 h"),
        (1.769, "1,77 j", "1.77 d"),
        (686.98, "1,88 an", "1.88 yr"),
    ] {
        let moon = row(2, "M", orbit(period_d), orbit(period_d));
        for (lang, want) in [(Lang::Fr, fr), (Lang::En, en)] {
            let r = report(SystemCause::OnDemand, vec![moon.clone()]);
            let t = model(&r, &catalog(lang), fake_utc);
            let text = plain(&t.rows[0].orbit_full);
            assert!(text.contains(want), "{want} : {text}");
        }
    }
}

fn long_report() -> SystemReport {
    let mut bodies: Vec<BodyReport> = (0..60)
        .map(|i| row(100 + i, &format!("Body {i}"), orbit(1.769), orbit(686.98)))
        .collect();
    bodies[0].verdict = Verdict::Disrupted;
    report(SystemCause::Disruption, bodies)
}

/// Ouvre le rapport depuis le bandeau, à la taille d'écran donnée, en français (libellés les plus longs).
fn opened<'a>(
    scene: &'a Scene,
    notices: &'a [HostNoticeView],
    size: egui::Vec2,
) -> egui_kittest::Harness<'a, kit::App> {
    let c = catalog(Lang::Fr);
    let mut h = kit::harness(scene, None, move |view| view.notices = notices);
    h.set_size(size);
    h.run();
    h.get_by_label("FR").click();
    h.run();
    h.get_by_label(&c.tr("ui-notice-view-report", &[])).click();
    h.run();
    h.run();
    h
}

#[test]
fn the_report_window_fits_its_table_and_keeps_its_headers_on_scroll() {
    let scene = scene_with(vec![envelope(1, 10.0, "test", json!({}))], 50.0);
    let notices = [report_notice(1, "event-report-system", Some(long_report()))];
    let c = catalog(Lang::Fr);
    for size in [egui::vec2(1536.0, 864.0), egui::vec2(2560.0, 1440.0)] {
        let mut h = opened(&scene, &notices, size);
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
        let window = h
            .ctx
            .memory(|m| m.area_rect(egui::Id::new("ui-report-system-window")))
            .expect("fenêtre");
        assert!(screen.contains_rect(window), "{size:?} {window:?}");
        let last = h
            .get_by_label(&c.tr("ui-system-col-temperature", &[]))
            .rect();
        assert!(
            window.contains_rect(last),
            "{size:?} : dernière colonne visible"
        );
        // La colonne la plus large à droite est la température : peu de vide après elle.
        let unused = window.right()
            - h.get_by_label(&c.tr("ui-system-col-temperature", &[]))
                .rect()
                .left();
        assert!(
            unused < 0.25 * window.width(),
            "{size:?} : {unused} pt après la dernière colonne"
        );
        let before = h.get_by_label(&c.tr("ui-system-col-verdict", &[])).rect();
        let first = h.get_by_label("Body 0").rect();
        h.hover_at(first.center());
        for _ in 0..5 {
            h.event(egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, -200.0),
                modifiers: egui::Modifiers::NONE,
                phase: egui::TouchPhase::Move,
            });
            h.run();
        }
        assert!(
            h.query_by_label("Body 0")
                .is_none_or(|n| n.rect().top() < before.bottom()),
            "{size:?} : les lignes ont défilé"
        );
        let after = h.get_by_label(&c.tr("ui-system-col-verdict", &[])).rect();
        assert_eq!(before, after, "{size:?} : les en-têtes restent");
    }
}

#[test]
fn the_banner_of_a_report_is_whole_at_1536_by_864() {
    let titan = named(&Scene::reference(), "Titan");
    let scene = scene_with(vec![disruption(1, titan, false)], 50.0);
    let mut notice = report_notice(1, "event-report-disruption", Some(long_report()));
    if let Some(report) = &mut notice.report {
        report.warnings = vec![
            MessageKey::from_static("event-warning-disruption-dispersal"),
            MessageKey::from_static("event-warning-disruption-off-model"),
        ];
    }
    let notices = [notice];
    let c = catalog(Lang::Fr);
    let text = {
        let mut view = scene.view(None, None, true);
        view.notices = &notices;
        notices::rows(&view, &[], &c)[0].text.clone()
    };
    let mut h = kit::harness(&scene, None, |view| view.notices = &notices);
    h.set_size(egui::vec2(1536.0, 864.0));
    h.run();
    h.get_by_label("FR").click();
    h.run();
    h.run();
    let label = h.get_by_label(&text).rect();
    let line = h.ctx.global_style().text_styles[&egui::TextStyle::Body].size;
    assert!(label.height() > 1.8 * line, "plusieurs lignes : {label:?}");
    assert!(label.right() <= 1536.0, "{label:?}");
}

#[test]
fn a_cluster_of_a_created_planet_opens_the_body_form_not_the_creator() {
    let titan = named(&Scene::reference(), "Titan");
    let scene = broken(Scene::reference(), titan, false, false);
    let c = catalog(Lang::En);
    let view = scene.view(Some(titan), None, true);
    let mut form = FormState::default();
    form.set_feed(pandora_ui::creator::HostFeed {
        body: Some(pandora_ui::creator::BodyInfo {
            creator: true,
            ..pandora_ui::creator::BodyInfo::unknown(titan)
        }),
        ..Default::default()
    });
    form.open(FormRequest::Modify(titan), &view, &c);
    assert!(
        matches!(form.form(), Some(Form::Modify(_))),
        "{:?}",
        form.form()
    );
}

#[test]
fn tx41_the_report_table_names_the_second_cluster() {
    let second = row(FRAGMENT + 3, "Earth", orbit(365.0), orbit(365.0));
    let r = report(SystemCause::Disruption, vec![second]);
    for (lang, want) in [
        (Lang::Fr, "Amas de débris 2 (Terre)"),
        (Lang::En, "Debris cluster 2 (Earth)"),
    ] {
        let t = model(&r, &catalog(lang), fake_utc);
        assert_eq!(plain(&t.rows[0].name), want);
    }
}

/// CA-233 : un premier amas qui n'est plus au monde garde son nom au journal, planète des données ou astre créé.
#[test]
fn ca233_the_journal_still_names_a_cluster_that_left_the_world() {
    let earth = named(&Scene::reference(), "Earth");
    let created = ObjectId((1 << 32) + 4);
    let spawn = envelope(
        1,
        5.0,
        "spawn-body",
        json!({"object": created.0, "name": "Roc", "kind": "planet"}),
    );
    let mut scene = scene_with(
        vec![
            spawn,
            disruption(2, earth, false),
            disruption(3, created, false),
        ],
        50.0,
    );
    let rest: Vec<_> = scene
        .objects
        .iter()
        .filter(|o| o.id != earth)
        .cloned()
        .collect();
    scene.objects = ObjectStore::empty()
        .with_objects(rest, &scene.categories)
        .expect("objets");
    let view = scene.view(None, None, true);
    let c = catalog(Lang::Fr);
    let index = JournalIndex::default().refreshed(&view, &c);
    let names: Vec<String> = index
        .entries()
        .iter()
        .filter_map(|e| match e {
            Entry::Single(row) => Some(plain(&row_text(row, &view, &c).object)),
            _ => None,
        })
        .collect();
    for want in ["Amas de débris (Terre)", "Amas de débris (Roc)"] {
        assert!(names.iter().any(|n| n == want), "{want} : {names:?}");
    }
}

/// EF-65 (4) : dans un rapport postérieur à la rupture, l'amas n'est plus nommé comme la planète, ni en ligne ni en hôte.
#[test]
fn ef65_a_later_report_names_the_first_cluster_as_a_cluster() {
    let mut cluster = row(3, "Roc", orbit(365.0), orbit(365.0));
    cluster.category = CategoryId::new("debris_cluster");
    let around = BodyValues {
        host: vec![body(3, "Roc")],
        ..orbit(27.0)
    };
    let moon = row(4, "Lune-X", around.clone(), around);
    let c = catalog(Lang::Fr);
    let table = |cause, cluster: &BodyReport| {
        model(
            &report(cause, vec![cluster.clone(), moon.clone()]),
            &c,
            fake_utc,
        )
    };
    let later = table(SystemCause::StarAdded, &cluster);
    assert_eq!(plain(&later.rows[0].name), "Amas de débris (Roc)");
    assert_eq!(plain(&later.rows[1].host), "Amas de débris (Roc)");
    // Le rapport de la rupture elle-même dit « Roc : rompu ».
    cluster.verdict = Verdict::Disrupted;
    let own = table(SystemCause::Disruption, &cluster);
    assert_eq!(plain(&own.rows[0].name), "Roc");
}

/// EF-45 : la collision d'une lune reste annoncée quand la lune est rompue plus tard ; une collision de l'amas n'en est pas une.
#[test]
fn ef45_a_past_moon_collision_survives_its_disruption() {
    let moon = named(&Scene::reference(), "Titan");
    let hit = |id, epoch| EventEnvelope {
        origin: EventOrigin::Simulation,
        ..envelope(
            id,
            epoch,
            "impact",
            json!({"target": moon.0, "projectile": (1u64 << 32) + 9}),
        )
    };
    let lines = |events: Vec<EventEnvelope>| {
        let scene = broken(scene_with(events, 50.0), moon, false, false);
        let index = EventIndex::of(&scene.events.log);
        notices::derived_notices(&scene.view(None, None, true), &index).len()
    };
    assert_eq!(lines(vec![hit(2, 5.0), disruption(1, moon, false)]), 1);
    assert_eq!(lines(vec![disruption(1, moon, false), hit(2, 20.0)]), 0);
}
