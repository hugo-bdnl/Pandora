//! E2.1, lot 5c : panneau « Rapports » (EF-62, CA-209). Bouton, liste, filtre, rapports absents, coût.

mod kit;
#[allow(dead_code)]
mod support;

use egui_kittest::kittest::Queryable;
use pandora_events::{EventEnvelope, EventKind, EventLog, EventOrigin, Report};
use pandora_i18n::Lang;
use pandora_model::{EventId, MessageKey};
use pandora_ui::panels::impact_report::ReportsState;
use pandora_ui::panels::reports::{ReportEntry, ReportsPanelState};
use pandora_ui::{EventIndex, HostNoticeView, NoticeSeverity};
use serde_json::{Value, json};
use support::{Scene, catalog};

/// Première masse-test du catalogue (`pandora_data::testmasses`).
const CATALOG: u64 = 1 << 20;

fn envelope(id: u64, epoch: f64, kind: &str, payload: Value) -> EventEnvelope {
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

fn notice(id: u64, title: &'static str) -> HostNoticeView {
    let title = MessageKey::from_static(title);
    HostNoticeView {
        key: title.clone(),
        args: Vec::new(),
        severity: NoticeSeverity::Info,
        report: Some(Report {
            title,
            items: Vec::new(),
            warnings: Vec::new(),
            system: None,
        }),
        event: Some(EventId(id)),
    }
}

fn scene_with(events: Vec<EventEnvelope>, t: f64) -> Scene {
    let mut scene = Scene::reference();
    scene.events.log = EventLog::from_envelopes(events).expect("journal");
    scene.t_tdb_s = t;
    scene
}

/// Les lignes du panneau, dans l'ordre affiché, avec les rapports de `notices` gardés.
fn entries(
    scene: &Scene,
    notices: &[HostNoticeView],
    filter: Option<&str>,
    lang: Lang,
) -> Vec<ReportEntry> {
    let mut view = scene.view(None, None, true);
    view.notices = notices;
    let index = EventIndex::of(view.event_log);
    let mut held = ReportsState::default();
    held.update(&view, &index);
    let mut panel = ReportsPanelState::default();
    panel.set_filter(filter.map(str::to_owned));
    let listing = panel.listing(&view, &index, &held);
    let c = catalog(lang);
    (0..listing.len())
        .map(|i| panel.entry(&listing, i, &view, &held, &c))
        .collect()
}

fn plain(text: &str) -> String {
    text.replace(['\u{2068}', '\u{2069}'], "")
}

/// Un impact (10), une marée (20), une création sans rapport (30), un impact futur (90).
fn history() -> (Scene, Vec<HostNoticeView>) {
    let ids = Scene::reference().ids();
    let (sun, earth) = (ids[0].0, Scene::reference().earth().0);
    let scene = scene_with(
        vec![
            envelope(
                1,
                10.0,
                "impact",
                json!({"target": sun, "projectile": earth}),
            ),
            envelope(
                2,
                20.0,
                "tidal-warning",
                json!({"primary": sun, "secondary": earth}),
            ),
            envelope(
                3,
                30.0,
                "create-body",
                json!({"object": earth, "name": "Beta"}),
            ),
            envelope(
                4,
                90.0,
                "impact",
                json!({"target": sun, "projectile": earth}),
            ),
        ],
        50.0,
    );
    let notices = vec![
        notice(1, "event-report-impact"),
        notice(2, "event-report-tidal"),
        notice(4, "event-report-impact"),
    ];
    (scene, notices)
}

#[test]
fn ca209_the_latest_reached_report_comes_first_and_a_missing_one_is_said() {
    let (scene, notices) = history();
    let list = entries(&scene, &notices, None, Lang::Fr);
    let ids: Vec<u64> = list.iter().map(|e| e.event.0).collect();
    assert_eq!(ids, [3, 2, 1], "le futur (4) n'est pas montré");
    let c = catalog(Lang::Fr);
    assert_eq!(list[0].title, c.tr("event-report-spawn", &[]));
    assert!(!list[0].available);
    assert_eq!(list[2].title, c.tr("event-report-impact", &[]));
    assert!(list[2].available);
    assert_eq!(plain(&list[2].bodies), "Projectile : Terre, cible : Soleil");
    assert_eq!(plain(&list[1].bodies), "Terre et Soleil");
    assert!(!list[2].date.is_empty());
}

#[test]
fn ca209_the_filter_is_by_type_and_an_unknown_type_shows_its_title() {
    let (mut scene, mut notices) = history();
    let extra = envelope(5, 40.0, "zzz-new-kind", json!({"object": 1}));
    let log: Vec<_> = scene.events.log.iter().cloned().chain([extra]).collect();
    scene.events.log = EventLog::from_envelopes(log).expect("journal");
    // Aucun code propre à ce type : son titre est traduit.
    notices.push(notice(5, "event-report-set-fidelity"));
    let c = catalog(Lang::En);
    let all = entries(&scene, &notices, None, Lang::En);
    assert_eq!(all[0].title, c.tr("event-report-set-fidelity", &[]));
    let tidal = entries(&scene, &notices, Some("event-report-tidal"), Lang::En);
    assert_eq!(tidal.iter().map(|e| e.event.0).collect::<Vec<_>>(), [2]);
}

#[test]
fn ca209_five_thousand_catalogue_impacts_make_one_line_per_struck_body() {
    let sun = Scene::reference().ids()[0].0;
    let earth = Scene::reference().earth().0;
    let events = (1..=5_000_u64)
        .map(|i| {
            let target = if i % 1_000 == 0 { earth } else { sun };
            envelope(
                i,
                i as f64,
                "impact",
                json!({"target": target, "projectile": CATALOG + i}),
            )
        })
        .collect();
    let scene = scene_with(events, 1.0e9);
    let notices: Vec<_> = (4_990..=5_000)
        .map(|i| notice(i, "event-report-impact"))
        .collect();
    let list = entries(&scene, &notices, None, Lang::Fr);
    assert_eq!(list.len(), 2, "{list:?}");
    assert_eq!(list[0].event, EventId(5_000), "mène au dernier");
    assert!(list[0].available);
    assert_eq!(
        plain(&list[0].bodies),
        "Astéroïdes absorbés : Terre (nombre : 5)"
    );
    assert_eq!(
        plain(&list[1].bodies),
        "Astéroïdes absorbés : Soleil (nombre : 4995)"
    );

    // Journal et rapports inchangés : la liste n'est construite qu'une fois.
    let mut view = scene.view(None, None, true);
    view.notices = &notices;
    let index = EventIndex::of(view.event_log);
    let mut held = ReportsState::default();
    held.update(&view, &index);
    let mut panel = ReportsPanelState::default();
    for _ in 0..50 {
        let _ = panel.listing(&view, &index, &held);
    }
    assert_eq!(panel.builds(), 1);
}

#[test]
fn ca209_after_the_world_is_replaced_the_reports_are_said_unavailable() {
    let (scene, notices) = history();
    let mut view = scene.view(None, None, true);
    view.notices = &notices;
    let index = EventIndex::of(view.event_log);
    let mut held = ReportsState::default();
    held.update(&view, &index);
    let mut panel = ReportsPanelState::default();
    let before = panel.listing(&view, &index, &held);
    assert!(
        panel
            .entry(&before, 2, &view, &held, &catalog(Lang::En))
            .available
    );
    held.clear();
    let after = panel.listing(&view, &index, &held);
    assert_eq!(after.len(), 3);
    for i in 0..after.len() {
        assert!(
            !panel
                .entry(&after, i, &view, &held, &catalog(Lang::En))
                .available
        );
    }
}

#[test]
fn ca209_the_reports_button_opens_the_panel_in_place_of_the_events_one() {
    let (scene, notices) = history();
    let c = catalog(Lang::En);
    let mut h = kit::harness(&scene, None, |view| {
        view.notices = &notices;
        view.t_tdb_s = 50.0;
    });
    h.set_size(egui::vec2(1536.0, 864.0));
    h.run();
    let events = c.tr("ui-events-button", &[]);
    let reports = c.tr("ui-reports-button", &[]);
    let (a, b) = (
        h.get_by_label(&events).rect(),
        h.get_by_label(&reports).rect(),
    );
    assert!(
        a.right() <= b.left() && (a.center().y - b.center().y).abs() < 2.0,
        "juste après"
    );
    h.get_by_label(&events).click();
    h.run();
    let tab = c.tr("ui-events-tab-journal", &[]);
    assert!(h.query_by_label(&tab).is_some());
    h.get_by_label(&reports).click();
    h.run();
    assert!(h.query_by_label(&tab).is_none(), "l'un remplace l'autre");
    let filter = c.tr("ui-reports-filter", &[]);
    assert!(h.query_all_by_label(&filter).count() >= 1);
    // Un clic sur la ligne ouvre le rapport dans la fenêtre existante.
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1536.0, 864.0));
    let row = h
        .query_all_by_label_contains("Projectile: Earth")
        .last()
        .expect("ligne d'impact");
    assert!(screen.contains_rect(row.rect()), "{:?}", row.rect());
    let close = c.tr("ui-report-close", &[]);
    // La fenêtre du rapport a son propre « Fermer », en plus de celui du panneau.
    let before = h.query_all_by_label(&close).count();
    row.click();
    h.run();
    assert_eq!(
        h.query_all_by_label(&close).count(),
        before + 1,
        "fenêtre ouverte"
    );
    h.get_by_label(&events).click();
    h.run();
    assert!(
        h.query_all_by_label(&filter).count() == 0,
        "les rapports se ferment"
    );
}

#[test]
fn ca209_without_any_report_the_panel_says_so() {
    let scene = scene_with(Vec::new(), 0.0);
    for lang in [Lang::En, Lang::Fr] {
        let c = catalog(lang);
        let mut h = kit::harness(&scene, None, |_| {});
        h.get_by_label("Reports").click();
        h.run();
        if lang == Lang::Fr {
            h.get_by_label("FR").click();
            h.run();
        }
        assert!(
            h.query_by_label(&c.tr("ui-reports-empty", &[])).is_some(),
            "{lang:?}"
        );
    }
}

/// Un texte réellement peint : ses lignes après mise en page, et s'il est entier dans sa zone visible.
struct Painted {
    lines: Vec<String>,
    /// Lignes demandées par le texte mis en page.
    asked: usize,
    rect: egui::Rect,
    visible: bool,
}

fn collect(shape: &egui::Shape, clip: egui::Rect, out: &mut Vec<Painted>) {
    match shape {
        egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| collect(s, clip, out)),
        egui::Shape::Text(text) => {
            let rect = text.galley.rect.translate(text.pos.to_vec2());
            out.push(Painted {
                lines: text
                    .galley
                    .rows
                    .iter()
                    .map(|row| row.glyphs.iter().map(|g| g.chr).collect())
                    .collect(),
                asked: text.galley.job.text.lines().count(),
                rect,
                visible: clip.expand(1.0).contains_rect(rect),
            });
        }
        _ => {}
    }
}

/// Textes peints dans le panneau de gauche à la dernière image.
fn panel_texts(h: &egui_kittest::Harness<'_, kit::App>) -> Vec<Painted> {
    let mut out = Vec::new();
    for clipped in &h.output().shapes {
        collect(&clipped.shape, clipped.clip_rect, &mut out);
    }
    out.retain(|p| p.rect.left() < 560.0);
    out
}

#[test]
fn ca209_each_line_paints_its_bodies_first_and_the_list_fills_the_panel() {
    let ids = Scene::reference().ids();
    let (sun, earth) = (ids[0].0, Scene::reference().earth().0);
    let events = (1..=30)
        .map(|i| {
            let payload = json!({"target": sun, "projectile": earth});
            envelope(i, i as f64, "impact", payload)
        })
        .collect();
    let scene = scene_with(events, 50.0);
    let notices: Vec<_> = (1..=30).map(|i| notice(i, "event-report-impact")).collect();
    let c = catalog(Lang::En);
    let mut h = kit::harness(&scene, None, |view| {
        view.notices = &notices;
        view.t_tdb_s = 50.0;
    });
    h.set_size(egui::vec2(1536.0, 864.0));
    h.run();
    h.get_by_label(&c.tr("ui-reports-button", &[])).click();
    for _ in 0..4 {
        h.run();
    }
    let texts = panel_texts(&h);
    let starting = |prefix: &str| -> Vec<&Painted> {
        texts
            .iter()
            .filter(|p| p.visible && p.lines.first().is_some_and(|l| l.starts_with(prefix)))
            .collect()
    };
    let bodies = starting("Projectile: ");
    let heads = starting(&c.tr("event-report-impact", &[]));
    assert!(bodies.len() >= 10, "lignes visibles : {}", bodies.len());
    assert!(heads.len() >= 10, "types et dates : {}", heads.len());
    assert!(
        bodies[0].rect.top() < heads[0].rect.top(),
        "les astres d'abord"
    );
    let shown = bodies[0].lines.concat();
    assert!(shown.contains("target: "), "{shown}");
    // Aucun texte du panneau ne perd une ligne à la mise en page.
    for p in &texts {
        assert!(p.lines.len() >= p.asked, "tronqué : {:?}", p.lines);
    }
}
