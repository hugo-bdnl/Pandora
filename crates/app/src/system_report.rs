//! Rapport de système (EF-66) côté produit : la réponse à la demande va à l'interface, et le journal dit quels
//! rapports étaient attendus, pour qu'un rapport perdu (partie rechargée) soit dit « non disponible » (EF-62 (4)).

use std::collections::BTreeSet;
use std::sync::Arc;

use pandora_content::events::impact;
use pandora_content::system_report::expected_cause;
use pandora_data::initial::FIRST_RUNTIME_OBJECT_ID;
use pandora_data::testmasses::FIRST_TESTMASS_OBJECT_ID;
use pandora_events::{EventEnvelope, EventLog};
use pandora_model::EventId;
use pandora_ui::Ui;
use pandora_world::HostNotice;

/// Impact d'un corps du catalogue : jamais une étoile. Ils arrivent par milliers, et `expected_cause` relit le journal
/// à chaque impact : sans ce tri, le coût croîtrait avec le carré du journal.
pub(crate) fn is_catalog_impact(event: &EventEnvelope) -> bool {
    event.kind.0 == impact::KIND
        && event
            .payload
            .get("projectile")
            .and_then(serde_json::Value::as_u64)
            .is_some_and(|id| (FIRST_TESTMASS_OBJECT_ID..FIRST_RUNTIME_OBJECT_ID).contains(&id))
}

/// Événements du journal qui ont dû produire un rapport de système.
pub fn expected_reports(log: &EventLog) -> BTreeSet<EventId> {
    log.iter()
        .filter(|e| !is_catalog_impact(e) && expected_cause(e, log).is_some())
        .map(|e| e.id)
        .collect()
}

/// Remet à l'interface la réponse à « Rapport du système » ; les autres notices n'y font rien.
pub fn deliver(ui: &mut Ui, notice: &HostNotice) {
    if let HostNotice::SystemReport(report) = notice {
        ui.show_system_report(Arc::clone(report));
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use pandora_content::events::{remove, spawn};
    use pandora_events::{EventKind, EventOrigin, SystemCause, SystemReport};
    use pandora_i18n::{Catalog, Lang};
    use serde_json::{Value, json};

    use super::*;

    fn envelope(id: u64, kind: &str, payload: Value) -> EventEnvelope {
        EventEnvelope {
            id: EventId(id),
            seq: id,
            epoch_tdb_s: id as f64,
            kind: EventKind(kind.to_owned()),
            schema_version: 1,
            origin: EventOrigin::User,
            payload,
        }
    }

    #[test]
    fn ca230_stars_created_or_removed_are_expected_and_nothing_else() {
        let log = EventLog::from_envelopes(vec![
            envelope(1, spawn::KIND, json!({"kind": "star", "object": 9_000_000})),
            envelope(2, remove::KIND, json!({"object": 9_000_000})),
            envelope(3, remove::KIND, json!({"object": 3})),
            envelope(4, remove::KIND, json!({"object": 0})),
            envelope(
                5,
                impact::KIND,
                json!({"target": 3, "projectile": FIRST_TESTMASS_OBJECT_ID + 1}),
            ),
        ])
        .expect("journal");
        let got: Vec<u64> = expected_reports(&log).into_iter().map(|e| e.0).collect();
        assert_eq!(got, [1, 2, 4]);
    }

    #[test]
    fn ef66_the_host_answer_reaches_the_interface_and_other_notices_do_not() {
        let mut ui = Ui::new(Catalog::new(Lang::En).expect("catalogue"));
        deliver(&mut ui, &HostNotice::EventApplied(EventId(1)));
        assert!(ui.on_demand_report().is_none());
        let report = Arc::new(SystemReport {
            cause: SystemCause::OnDemand,
            subjects: Vec::new(),
            from_tdb_s: 0.0,
            to_tdb_s: 1.0,
            bodies: Vec::new(),
            counted: BTreeMap::new(),
        });
        deliver(&mut ui, &HostNotice::SystemReport(Arc::clone(&report)));
        assert_eq!(ui.on_demand_report(), Some(&report));
    }
}
