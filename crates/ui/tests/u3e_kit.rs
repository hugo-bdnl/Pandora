//! Lot U3e, test e7 : « Events », puis « Log », puis « Cancel » émet `Cancel(id)` en trois clics.

mod kit;
#[allow(dead_code)]
mod support;

use egui_kittest::kittest::Queryable;
use pandora_events::{EventEnvelope, EventKind, EventLog, EventOrigin};
use pandora_model::EventId;
use pandora_ui::UiCommand;
use serde_json::json;
use support::Scene;

const DAY_S: f64 = 86_400.0;

fn envelope(id: u64, origin: EventOrigin, kind: &str, payload: serde_json::Value) -> EventEnvelope {
    EventEnvelope {
        id: EventId(id),
        seq: id,
        epoch_tdb_s: id as f64 * DAY_S,
        kind: EventKind(kind.to_owned()),
        schema_version: 1,
        origin,
        payload,
    }
}

#[test]
fn ef15_cancel_from_the_journal() {
    let mut scene = Scene::reference();
    let earth = scene.earth().0;
    scene.events.log = EventLog::from_envelopes(vec![
        envelope(
            1,
            EventOrigin::User,
            "remove-body",
            json!({"object": earth}),
        ),
        envelope(
            2,
            EventOrigin::Simulation,
            "impact",
            json!({"target": earth, "projectile": 5}),
        ),
    ])
    .expect("journal");
    let mut h = kit::harness(&scene, None, |_| {});
    h.get_by_label("Events").click();
    h.run();
    h.get_by_label("Log").click();
    h.run();
    // Un seul bouton : l'impact de la simulation n'a pas de bouton « Cancel ».
    assert_eq!(h.get_all_by_label("Cancel").count(), 1);
    h.get_by_label("Cancel").click();
    h.run();
    let cancels: Vec<_> = h
        .state()
        .commands
        .iter()
        .filter(|c| matches!(c, UiCommand::Cancel(_)))
        .collect();
    assert_eq!(cancels, vec![&UiCommand::Cancel(EventId(1))]);
}

#[test]
fn the_create_tab_offers_the_chooser() {
    let scene = Scene::reference();
    let mut h = kit::harness(&scene, None, |_| {});
    h.get_by_label("Events").click();
    h.run();
    for label in ["Create an asteroid", "Create a meteor"] {
        assert!(h.query_by_label(label).is_some(), "{label}");
    }
}
