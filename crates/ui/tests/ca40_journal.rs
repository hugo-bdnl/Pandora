//! Lot U3e : journal des événements (plan U3 § 2.5, tests e1 à e6). Les critères se testent sur le modèle pur
//! (`panels::events::journal`) ; e7 passe par le vrai `Ui::frame` (`u3e_kit.rs`).

#[allow(dead_code)]
mod support;

use pandora_events::{EventEnvelope, EventKey, EventKind, EventLog, EventOrigin};
use pandora_i18n::keys::ui;
use pandora_i18n::{Arg, Lang};
use pandora_model::{EventId, MessageKey};
use pandora_ui::names::display_name;
use pandora_ui::panels::events::journal::{Entry, JournalIndex, Row, Status, row_text, status_of};
use pandora_ui::{EventStatusesView, SkipView};
use serde_json::{Value, json};
use support::{Scene, catalog};

const DAY_S: f64 = 86_400.0;

fn envelope(
    id: u64,
    epoch_tdb_s: f64,
    kind: &str,
    origin: EventOrigin,
    payload: Value,
) -> EventEnvelope {
    EventEnvelope {
        id: EventId(id),
        seq: id,
        epoch_tdb_s,
        kind: EventKind(kind.to_owned()),
        schema_version: 1,
        origin,
        payload,
    }
}

fn log_of(events: Vec<EventEnvelope>) -> EventLog {
    EventLog::from_envelopes(events).expect("journal")
}

fn tidal(id: u64, epoch: f64, primary: u64, secondary: u64) -> EventEnvelope {
    envelope(
        id,
        epoch,
        "tidal-warning",
        EventOrigin::Simulation,
        json!({"primary": primary, "secondary": secondary}),
    )
}

fn remove(id: u64, epoch: f64, object: u64) -> EventEnvelope {
    envelope(
        id,
        epoch,
        "remove-body",
        EventOrigin::User,
        json!({"object": object}),
    )
}

fn first_row(index: &JournalIndex) -> &Row {
    match &index.entries()[0] {
        Entry::Single(row) => row,
        Entry::Group(_) => panic!("ligne simple attendue"),
    }
}

#[test]
fn ef15_only_user_events_can_be_cancelled() {
    let mut scene = Scene::reference();
    let earth = scene.earth().0;
    scene.events.log = log_of(vec![
        remove(1, DAY_S, earth),
        envelope(
            2,
            2.0 * DAY_S,
            "impact",
            EventOrigin::Simulation,
            json!({"target": earth, "projectile": 5}),
        ),
    ]);
    let cat = catalog(Lang::En);
    let view = scene.view(None, None, true);
    let index = JournalIndex::default().refreshed(&view, &cat);
    let texts: Vec<_> = index
        .entries()
        .iter()
        .map(|entry| match entry {
            Entry::Single(row) => row_text(row, &view, &cat),
            Entry::Group(_) => panic!("pas de groupe"),
        })
        .collect();
    assert!(texts[0].can_cancel && texts[0].cancel_hint.is_none());
    assert!(!texts[1].can_cancel);
    assert_eq!(
        texts[1].cancel_hint.as_deref(),
        Some(cat.tr(ui::JOURNAL_CANCEL_CAUSE_HINT, &[]).as_str())
    );
}

#[test]
fn ef14_status_is_judged_at_the_presented_date() {
    let mut scene = Scene::reference();
    let earth = scene.earth().0;
    let epoch = 10.0 * DAY_S;
    let event = remove(1, epoch, earth);
    // Le monde a déjà appliqué l'événement (curseur au-delà), mais la date affichée est antérieure.
    scene.events.statuses = EventStatusesView {
        applied: Some(EventKey::from(&event)),
        skipped: Default::default(),
        ..EventStatusesView::default()
    };
    scene.events.log = log_of(vec![event]);
    let cat = catalog(Lang::En);

    scene.t_tdb_s = epoch - DAY_S;
    let view = scene.view(None, None, true);
    let index = JournalIndex::default().refreshed(&view, &cat);
    assert_eq!(status_of(first_row(&index), &view), Status::Scheduled);
    assert_eq!(
        row_text(first_row(&index), &view, &cat).status,
        cat.tr(ui::EVENT_STATUS_SCHEDULED, &[])
    );

    scene.t_tdb_s = epoch + DAY_S;
    let view = scene.view(None, None, true);
    assert_eq!(status_of(first_row(&index), &view), Status::Applied);
    assert_eq!(
        row_text(first_row(&index), &view, &cat).status,
        cat.tr(ui::EVENT_STATUS_APPLIED, &[])
    );
}

#[test]
fn a_past_event_the_cursor_has_not_reached_stays_scheduled() {
    let mut scene = Scene::reference();
    let earth = scene.earth().0;
    scene.events.log = log_of(vec![remove(1, DAY_S, earth)]);
    scene.t_tdb_s = 5.0 * DAY_S;
    let view = scene.view(None, None, true);
    let index = JournalIndex::default().refreshed(&view, &catalog(Lang::En));
    assert_eq!(status_of(first_row(&index), &view), Status::Scheduled);
}

#[test]
fn skipped_events_show_a_translated_reason() {
    let mut scene = Scene::reference();
    scene.events.log = log_of(vec![envelope(
        7,
        DAY_S,
        "spawn-body",
        EventOrigin::User,
        json!({"object": 99, "name": "Probe"}),
    )]);
    scene.events.statuses.skipped.insert(
        EventId(7),
        SkipView {
            key: MessageKey::from_static("event-aim-failed"),
            args: vec![("reason".to_owned(), "aucune intersection".to_owned())],
        },
    );
    scene.t_tdb_s = 2.0 * DAY_S;
    for lang in [Lang::En, Lang::Fr] {
        let cat = catalog(lang);
        let view = scene.view(None, None, true);
        let index = JournalIndex::default().refreshed(&view, &cat);
        let text = row_text(first_row(&index), &view, &cat);
        let translated = cat.tr(
            "event-aim-failed",
            &[("reason", Arg::Str("aucune intersection"))],
        );
        assert_eq!(
            text.status,
            cat.tr(
                ui::JOURNAL_SKIP_REASON,
                &[("reason", Arg::Str(&translated))]
            )
        );
        let raw = cat.tr(
            ui::JOURNAL_RAW_REASON,
            &[("reason", Arg::Str("aucune intersection"))],
        );
        assert_eq!(text.detail.as_deref(), Some(raw.as_str()));
        assert!(!text.status.contains('⟦'));
    }
}

#[test]
fn q1_tidal_warnings_are_grouped_by_pair() {
    let mut scene = Scene::reference();
    let cat = catalog(Lang::En);
    let mut events: Vec<_> = (0..439_u64)
        .map(|i| tidal(i + 1, i as f64 * DAY_S, 3, 4))
        .collect();
    scene.events.log = log_of(events.clone());
    scene.t_tdb_s = 1_000.0 * DAY_S;
    let view = scene.view(None, None, true);
    let index = JournalIndex::default().refreshed(&view, &cat);
    assert_eq!(index.entries().len(), 1);
    let Entry::Group(group) = &index.entries()[0] else {
        panic!("groupe attendu");
    };
    assert_eq!(group.members.len(), 439);
    let text = group.text(&view, &cat);
    assert!(text.summary.contains("439"), "{}", text.summary);
    // Dernière date : 438 jours après J2000, 2001-03-14 (date factice des tests : TDB lu comme UTC).
    assert!(text.summary.contains("2001-03-14"), "{}", text.summary);
    assert_eq!(group.last().id, EventId(439));

    // Une seconde paire : deux lignes.
    events.push(tidal(1_000, 500.0 * DAY_S, 3, 5));
    scene.events.log = log_of(events);
    let view = scene.view(None, None, true);
    let index = JournalIndex::default().refreshed(&view, &cat);
    assert_eq!(index.entries().len(), 2);
}

#[test]
fn rows_name_targets_created_bodies_and_pairs() {
    let mut scene = Scene::reference();
    let bodies: Vec<_> = scene.objects.iter().cloned().collect();
    assert_eq!(bodies.len(), 14);
    let mut events: Vec<_> = bodies
        .iter()
        .enumerate()
        .map(|(i, o)| remove(i as u64 + 1, i as f64 * DAY_S, o.id.0))
        .collect();
    events.push(envelope(
        100,
        20.0 * DAY_S,
        "spawn-body",
        EventOrigin::User,
        json!({"object": 4_294_967_300_u64, "name": "Mon météore"}),
    ));
    let earth = scene.earth().0;
    events.push(tidal(101, 21.0 * DAY_S, earth, 4_294_967_300));
    scene.events.log = log_of(events);
    let cat = catalog(Lang::Fr);
    let view = scene.view(None, None, true);
    let index = JournalIndex::default().refreshed(&view, &cat);
    assert_eq!(index.entries().len(), 16);
    for (entry, body) in index.entries().iter().zip(&bodies) {
        let Entry::Single(row) = entry else {
            panic!("ligne simple")
        };
        let text = row_text(row, &view, &cat);
        assert_eq!(text.object, display_name(body, &cat));
        assert!(!text.object.contains('⟦'));
        if body.name == "Earth" {
            assert_eq!(text.object, "Terre");
        }
    }
    let Entry::Single(spawn) = &index.entries()[14] else {
        panic!()
    };
    assert_eq!(row_text(spawn, &view, &cat).object, "Mon météore");
    let Entry::Group(group) = &index.entries()[15] else {
        panic!("groupe")
    };
    let text = group.text(&view, &cat);
    assert!(text.summary.contains("Terre"), "{}", text.summary);
}

#[test]
fn the_row_index_is_rebuilt_only_when_the_log_changes() {
    let mut scene = Scene::reference();
    let earth = scene.earth().0;
    let cat = catalog(Lang::En);
    let make = |object: u64| {
        log_of(vec![
            remove(1, DAY_S, earth),
            remove(2, 2.0 * DAY_S, object),
        ])
    };
    scene.events.log = make(earth);
    let view = scene.view(None, None, true);
    let index = JournalIndex::default().refreshed(&view, &cat);
    assert_eq!(index.builds(), 1);
    let index = index.refreshed(&view, &cat);
    assert_eq!(index.builds(), 1, "même journal : index réutilisé");

    // Même longueur, même dernier id, même curseur : réutilisé.
    scene.events.log = make(earth + 1);
    let view = scene.view(None, None, true);
    let index = index.refreshed(&view, &cat);
    assert_eq!(index.builds(), 1);

    // Un événement de plus : reconstruit.
    let mut longer: Vec<_> = scene.events.log.iter().cloned().collect();
    longer.push(remove(3, 3.0 * DAY_S, earth));
    scene.events.log = log_of(longer);
    let view = scene.view(None, None, true);
    let index = index.refreshed(&view, &cat);
    assert_eq!(index.builds(), 2);

    // Le curseur avance : réutilisé (revue U3, M1 : l'index n'en dépend pas, le statut est jugé à l'image).
    scene.events.statuses.applied = Some(EventKey::new(DAY_S, 1));
    let view = scene.view(None, None, true);
    let index = index.refreshed(&view, &cat);
    assert_eq!(index.builds(), 2);

    // La langue change les noms : reconstruit.
    let index = index.refreshed(&view, &catalog(Lang::Fr));
    assert_eq!(index.builds(), 3);
}
