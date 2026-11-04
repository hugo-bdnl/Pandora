//! Ordonnanceur : événements dus à leur instant exact (lot P5, ADR-0021 règle 2).

use crate::envelope::EventEnvelope;
use crate::log::{EventKey, EventLog};

/// Prochain événement à appliquer pour atteindre `to_tdb_s` : le premier de clé `> after` et d'époque `<= to_tdb_s`.
/// L'appelant avance le monde à son époque exacte, l'applique, puis rappelle avec la clé de cet événement.
pub fn next_due(log: &EventLog, after: Option<EventKey>, to_tdb_s: f64) -> Option<&EventEnvelope> {
    log.due_in(after, to_tdb_s).next()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::envelope::{EventKind, EventOrigin};
    use pandora_model::EventId;

    fn env(id: u64, epoch: f64) -> EventEnvelope {
        EventEnvelope {
            id: EventId(id),
            seq: id,
            epoch_tdb_s: epoch,
            kind: EventKind("k".into()),
            schema_version: 1,
            origin: EventOrigin::User,
            payload: serde_json::Value::Null,
        }
    }

    #[test]
    fn the_scheduler_walks_the_log_in_key_order() {
        let log = EventLog::empty()
            .with(env(2, 20.0))
            .unwrap()
            .with(env(1, 10.0))
            .unwrap();
        let first = next_due(&log, None, 30.0).unwrap();
        assert_eq!(first.id, EventId(1));
        let second = next_due(&log, Some(EventKey::from(first)), 30.0).unwrap();
        assert_eq!(second.id, EventId(2));
        assert!(next_due(&log, Some(EventKey::from(second)), 30.0).is_none());
        assert!(next_due(&log, None, 5.0).is_none());
    }
}
