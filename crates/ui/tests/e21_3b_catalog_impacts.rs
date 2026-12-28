//! E2.1, lot 3b : une étoile créée absorbe des centaines d'astéroïdes du catalogue. Leurs rapports n'ouvrent pas la fenêtre,
//! tiennent en une ligne par astre touché et n'évincent pas les autres rapports d'impact ; l'index du journal n'est
//! reconstruit que si le journal change.

#[allow(dead_code)]
mod support;

use pandora_events::{EventEnvelope, EventKind, EventLog, EventOrigin, Report};
use pandora_i18n::Lang;
use pandora_model::{EventId, MessageKey};
use pandora_ui::EventIndex;
use pandora_ui::panels::impact_report::ReportsState;
use pandora_ui::panels::notices::{derived_notices, rows_indexed};
use pandora_ui::{HostNoticeView, NoticeSeverity};
use serde_json::json;
use support::{Scene, catalog};

/// Première masse-test du catalogue (`pandora_data::testmasses`).
const CATALOG: u64 = 1 << 20;
/// Premier objet créé à l'exécution.
const CREATED: u64 = 1 << 32;

fn impact(id: u64, target: u64, projectile: u64) -> EventEnvelope {
    EventEnvelope {
        id: EventId(id),
        seq: id,
        epoch_tdb_s: id as f64,
        kind: EventKind("impact".to_owned()),
        schema_version: 1,
        origin: EventOrigin::Simulation,
        payload: json!({"target": target, "projectile": projectile}),
    }
}

fn notice(id: u64) -> HostNoticeView {
    let title = MessageKey::from_static("event-report-impact");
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

fn scene_with(events: Vec<EventEnvelope>) -> Scene {
    let mut scene = Scene::reference();
    scene.events.log = EventLog::from_envelopes(events).expect("journal");
    scene.t_tdb_s = 1.0e9;
    scene
}

#[test]
fn thousands_of_catalog_impacts_hold_in_one_line_per_struck_body() {
    let sun = Scene::reference().ids()[0];
    let earth = Scene::reference().earth();
    let events = (1..=5_000)
        .map(|i| impact(i, if i % 1_000 == 0 { earth.0 } else { sun.0 }, CATALOG + i))
        .collect();
    let scene = scene_with(events);
    let notices: Vec<HostNoticeView> = (4_937..=5_000).map(notice).collect();
    let mut view = scene.view(None, None, true);
    view.notices = &notices;

    let index = EventIndex::of(view.event_log);
    for (lang, expected) in [
        (
            Lang::Fr,
            "Astéroïdes absorbés : Soleil (nombre : 4995, dernier le ",
        ),
        (Lang::En, "Asteroids absorbed: Sun (count: 4995, last on "),
    ] {
        let lines = rows_indexed(&view, &index, &[], &catalog(lang));
        assert_eq!(lines.len(), 2, "une ligne par astre touché : {lines:?}");
        assert!(
            lines.iter().any(|l| l.text.starts_with(expected)),
            "{lines:?}"
        );
        // Le rapport reste accessible : celui du dernier impact.
        assert!(lines.iter().all(|l| l.report.is_some()));
    }
    assert_eq!(derived_notices(&view, &index).len(), 2);
    let again = index.clone().refreshed(view.event_log);
    assert_eq!(
        again.builds(),
        index.builds(),
        "journal inchangé : rien de recalculé"
    );

    let mut reports = ReportsState::default();
    reports.update(&view, &index);
    assert_eq!(
        reports.open_event(),
        None,
        "la fenêtre ne s'ouvre pas seule"
    );
    assert!(reports.is_held(EventId(5_000)));
}

#[test]
fn catalog_reports_never_evict_the_report_of_a_created_body_or_a_planet() {
    let sun = Scene::reference().ids()[0];
    let earth = Scene::reference().earth();
    // Le plus ancien : un corps créé frappe la Terre ; puis 300 astéroïdes du catalogue.
    let mut events = vec![impact(1, earth.0, CREATED)];
    events.extend((2..=301).map(|i| impact(i, sun.0, CATALOG + i)));
    let scene = scene_with(events);
    let notices: Vec<HostNoticeView> = (1..=301).map(notice).collect();
    let mut view = scene.view(None, None, true);
    view.notices = &notices;
    let index = EventIndex::of(view.event_log);
    let mut reports = ReportsState::default();
    reports.update(&view, &index);
    assert_eq!(reports.held_count(), 256);
    assert!(reports.is_held(EventId(1)) && reports.is_held(EventId(301)));
    // Demande de l'owner (2026-12-24) : aucune fenêtre ne s'ouvre seule, quel que soit le projectile.
    assert_eq!(reports.open_event(), None);
}
