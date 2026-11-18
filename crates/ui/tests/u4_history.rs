//! Lot U4d : événements historiques d'une partie chargée (EF-31b, D82, A-44, test d6). Le badge remplace « Annuler »
//! pour toute clé <= `history_until`.

mod kit;
#[allow(dead_code)]
mod support;

use egui_kittest::kittest::Queryable;
use pandora_events::{EventEnvelope, EventKey, EventKind, EventLog, EventOrigin};
use pandora_i18n::keys::ui;
use pandora_i18n::{Catalog, Lang};
use pandora_model::EventId;
use pandora_ui::panels::events::journal::{Entry, JournalIndex, RowText, row_text};
use pandora_ui::{EventStatusesView, UiCommand};
use serde_json::json;
use support::{Scene, catalog};

const DAY_S: f64 = 86_400.0;

fn envelope(id: u64, origin: EventOrigin) -> EventEnvelope {
    EventEnvelope {
        id: EventId(id),
        seq: id,
        epoch_tdb_s: id as f64 * DAY_S,
        kind: EventKind("remove-body".to_owned()),
        schema_version: 1,
        origin,
        payload: json!({"object": 3}),
    }
}

/// Trois événements de l'utilisateur ; les deux premiers précèdent la partie chargée.
fn scene_with_history() -> Scene {
    let mut scene = Scene::reference();
    let events: Vec<_> = (1..=3).map(|id| envelope(id, EventOrigin::User)).collect();
    scene.events.statuses = EventStatusesView {
        history_until: Some(EventKey::from(&events[1])),
        ..EventStatusesView::default()
    };
    scene.events.log = EventLog::from_envelopes(events).expect("journal");
    scene
}

fn texts(scene: &Scene, cat: &Catalog) -> Vec<RowText> {
    let view = scene.view(None, None, true);
    let index = JournalIndex::default().refreshed(&view, cat);
    index
        .entries()
        .iter()
        .map(|entry| match entry {
            Entry::Single(row) => row_text(row, &view, cat),
            Entry::Group(_) => panic!("pas de groupe"),
        })
        .collect()
}

#[test]
fn historical_rows_carry_the_badge_and_cannot_be_cancelled() {
    for lang in [Lang::Fr, Lang::En] {
        let cat = catalog(lang);
        let rows = texts(&scene_with_history(), &cat);
        for old in &rows[..2] {
            assert!(!old.can_cancel);
            assert_eq!(
                old.historical.as_deref(),
                Some(cat.tr(ui::EVENT_HISTORICAL, &[]).as_str())
            );
            assert_eq!(
                old.historical_hint.as_deref(),
                Some(cat.tr(ui::EVENT_HISTORICAL_HINT, &[]).as_str())
            );
        }
        assert!(rows[2].can_cancel && rows[2].historical.is_none());
    }
}

#[test]
fn without_history_every_user_event_stays_cancellable() {
    let mut scene = scene_with_history();
    scene.events.statuses = EventStatusesView::default();
    let rows = texts(&scene, &catalog(Lang::En));
    assert!(
        rows.iter()
            .all(|r| r.can_cancel && r.historical.is_none() && r.historical_hint.is_none())
    );
}

#[test]
fn the_cursor_is_inclusive() {
    let scene = scene_with_history();
    let rows = texts(&scene, &catalog(Lang::En));
    // history_until = clé de l'événement 2 : l'événement 2 est historique, le 3 ne l'est pas.
    assert!(rows[1].historical.is_some() && rows[2].historical.is_none());
}

#[test]
fn historical_events_show_a_badge_and_no_cancel() {
    // Deux événements : le premier précède la partie chargée ; le journal visible du banc n'en montre que deux.
    let mut scene = Scene::reference();
    let events: Vec<_> = (1..=2).map(|id| envelope(id, EventOrigin::User)).collect();
    scene.events.statuses = EventStatusesView {
        history_until: Some(EventKey::from(&events[0])),
        ..EventStatusesView::default()
    };
    scene.events.log = EventLog::from_envelopes(events).expect("journal");
    let mut h = kit::harness(&scene, None, |_| {});
    h.get_by_label("Events").click();
    h.run();
    h.get_by_label("Log").click();
    h.run();
    assert_eq!(h.get_all_by_label("Historical").count(), 1);
    // Un seul bouton « Cancel » : celui de l'événement planifié (le 2).
    assert_eq!(h.get_all_by_label("Cancel").count(), 1);
    h.get_by_label("Cancel").click();
    h.run();
    let cancels: Vec<_> = h
        .state()
        .commands
        .iter()
        .filter(|c| matches!(c, UiCommand::Cancel(_)))
        .collect();
    assert_eq!(cancels, vec![&UiCommand::Cancel(EventId(2))]);
}
