//! Journal d'événements trié par `(epoch_tdb_s, seq)` (lot P5, ADR-0021).
//!
//! Le journal est une valeur immuable à partage structurel : `with` et `without` rendent un nouveau journal. Il porte
//! le passé et le futur planifié ; le monde en est le seul propriétaire (ADR-0021 règle 1).

use std::cmp::Ordering;
use std::collections::BTreeSet;
use std::sync::Arc;

use pandora_model::EventId;

use crate::envelope::EventEnvelope;
use crate::error::EventError;

/// Clé d'ordre d'un événement : `(epoch_tdb_s, seq)`, comparée par `f64::total_cmp` puis `seq` (ADR-0021 règle 2).
/// L'égalité est celle de l'ordre (deux `NaN` identiques sont égaux), ce qui la rend compatible avec `Ord`.
#[derive(Debug, Clone, Copy)]
pub struct EventKey {
    pub epoch_tdb_s: f64,
    pub seq: u64,
}

impl EventKey {
    pub fn new(epoch_tdb_s: f64, seq: u64) -> Self {
        Self { epoch_tdb_s, seq }
    }
}

impl From<&EventEnvelope> for EventKey {
    fn from(e: &EventEnvelope) -> Self {
        Self::new(e.epoch_tdb_s, e.seq)
    }
}

impl PartialEq for EventKey {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for EventKey {}

impl PartialOrd for EventKey {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for EventKey {
    fn cmp(&self, other: &Self) -> Ordering {
        self.epoch_tdb_s
            .total_cmp(&other.epoch_tdb_s)
            .then(self.seq.cmp(&other.seq))
    }
}

/// Journal trié par [`EventKey`]. Égalité par valeur (le journal d'un monde restauré se compare à l'original).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EventLog {
    events: Arc<Vec<EventEnvelope>>,
}

impl EventLog {
    pub fn empty() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.events.len()
    }

    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    /// Même résultat que des [`EventLog::with`] successifs (époques normalisées, `-0.0` devient `0.0` ; `DuplicateId`,
    /// `DuplicateSeq`, époque non finie ; première erreur dans l'ordre d'entrée), en O(n log n).
    pub fn from_envelopes(mut events: Vec<EventEnvelope>) -> Result<Self, EventError> {
        let mut ids = BTreeSet::new();
        let mut seqs = BTreeSet::new();
        for e in &mut events {
            // Même normalisation et mêmes contrôles que `with`, dans l'ordre d'entrée : la première erreur est la même.
            e.epoch_tdb_s += 0.0;
            if !e.epoch_tdb_s.is_finite() {
                return Err(EventError::InvalidPayload(format!(
                    "époque non finie : {}",
                    e.epoch_tdb_s
                )));
            }
            if !ids.insert(e.id) {
                return Err(EventError::DuplicateId(e.id));
            }
            if !seqs.insert(e.seq) {
                return Err(EventError::DuplicateSeq(e.seq));
            }
        }
        // `seq` est unique : les clés le sont aussi, le tri (stable) ne départage jamais deux clés égales.
        events.sort_by_key(|e| EventKey::from(e));
        Ok(Self {
            events: Arc::new(events),
        })
    }

    /// Ajoute `e` à sa place. `id` ou `seq` en double, ou époque non finie : erreur, journal inchangé.
    pub fn with(&self, mut e: EventEnvelope) -> Result<Self, EventError> {
        // `-0.0` et `0.0` se comparent différemment par `total_cmp` mais désignent le même instant : on normalise.
        e.epoch_tdb_s += 0.0;
        if !e.epoch_tdb_s.is_finite() {
            return Err(EventError::InvalidPayload(format!(
                "époque non finie : {}",
                e.epoch_tdb_s
            )));
        }
        if self.events.iter().any(|x| x.id == e.id) {
            return Err(EventError::DuplicateId(e.id));
        }
        if self.events.iter().any(|x| x.seq == e.seq) {
            return Err(EventError::DuplicateSeq(e.seq));
        }
        let key = EventKey::from(&e);
        let at = self.events.partition_point(|x| EventKey::from(x) < key);
        let mut events = Vec::with_capacity(self.events.len() + 1);
        events.extend_from_slice(&self.events[..at]);
        events.push(e);
        events.extend_from_slice(&self.events[at..]);
        Ok(Self {
            events: Arc::new(events),
        })
    }

    /// Sans l'événement `id` (inchangé s'il est absent).
    pub fn without(&self, id: EventId) -> Self {
        if !self.contains(id) {
            return self.clone();
        }
        Self {
            events: Arc::new(self.events.iter().filter(|e| e.id != id).cloned().collect()),
        }
    }

    pub fn contains(&self, id: EventId) -> bool {
        self.events.iter().any(|e| e.id == id)
    }

    pub fn get(&self, id: EventId) -> Option<&EventEnvelope> {
        self.events.iter().find(|e| e.id == id)
    }

    /// Dans l'ordre des clés.
    pub fn iter(&self) -> impl Iterator<Item = &EventEnvelope> {
        self.events.iter()
    }

    /// Événements dus : de clé strictement supérieure à `after` (le curseur ; `None` = depuis le début) et d'époque
    /// `<= to_tdb_s` (contrat d'ADR-0021 règle 2), dans l'ordre des clés.
    pub fn due_in(
        &self,
        after: Option<EventKey>,
        to_tdb_s: f64,
    ) -> impl Iterator<Item = &EventEnvelope> {
        let start = after.map_or(0, |k| {
            self.events.partition_point(|x| EventKey::from(x) <= k)
        });
        self.events[start..]
            .iter()
            .take_while(move |e| e.epoch_tdb_s <= to_tdb_s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::envelope::{EventKind, EventOrigin};

    fn env(id: u64, seq: u64, epoch: f64) -> EventEnvelope {
        EventEnvelope {
            id: EventId(id),
            seq,
            epoch_tdb_s: epoch,
            kind: EventKind("k".into()),
            schema_version: 1,
            origin: EventOrigin::User,
            payload: serde_json::Value::Null,
        }
    }

    fn ids(log: &EventLog) -> Vec<u64> {
        log.iter().map(|e| e.id.0).collect()
    }

    /// Générateur congruentiel (Knuth, MMIX) : mélange reproductible sans dépendance.
    fn shuffled(n: u64) -> Vec<EventEnvelope> {
        let mut state = 0x2545_f491_4f6c_dd1du64;
        let mut next = move || {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            state >> 33
        };
        let mut events: Vec<EventEnvelope> = (0..n)
            .map(|i| env(i, i + 10_000, (next() % 50) as f64 - 10.0))
            .collect();
        for i in (1..events.len()).rev() {
            let j = (next() % (i as u64 + 1)) as usize;
            events.swap(i, j);
        }
        events
    }

    fn successive(events: &[EventEnvelope]) -> Result<EventLog, EventError> {
        events
            .iter()
            .try_fold(EventLog::empty(), |log, e| log.with(e.clone()))
    }

    #[test]
    fn from_envelopes_equals_successive_with() {
        let mut events = shuffled(1_000);
        events[3].epoch_tdb_s = -0.0;
        events[4].epoch_tdb_s = 0.0;
        let log = EventLog::from_envelopes(events.clone()).unwrap();
        assert_eq!(log, successive(&events).unwrap());
        assert_eq!(log.len(), 1_000);
        assert!(
            log.iter()
                .all(|e| e.epoch_tdb_s.to_bits() != (-0.0f64).to_bits())
        );
        let keys: Vec<EventKey> = log.iter().map(EventKey::from).collect();
        assert!(keys.windows(2).all(|w| w[0] < w[1]));
        assert_eq!(
            EventLog::from_envelopes(Vec::new()).unwrap(),
            EventLog::empty()
        );

        // Mêmes erreurs : doublon d'identifiant, de `seq`, époque non finie ; la première dans l'ordre d'entrée.
        let mut dup_id = events.clone();
        dup_id[700].id = dup_id[20].id;
        let mut dup_seq = events.clone();
        dup_seq[800].seq = dup_seq[30].seq;
        let mut both = events.clone();
        both[900].id = both[10].id;
        both[400].seq = both[11].seq;
        let mut nan = events.clone();
        nan[500].epoch_tdb_s = f64::NAN;
        nan[600].id = nan[0].id;
        let mut same_envelope = events.clone();
        same_envelope[600].id = same_envelope[0].id;
        same_envelope[600].seq = same_envelope[0].seq;
        for case in [dup_id, dup_seq, both, nan, same_envelope] {
            let expected = successive(&case).unwrap_err();
            assert_eq!(EventLog::from_envelopes(case).unwrap_err(), expected);
        }
    }

    #[test]
    fn from_envelopes_orders_equal_epochs_by_seq() {
        let events = vec![env(1, 30, 5.0), env(2, 10, 5.0), env(3, 20, 5.0)];
        let log = EventLog::from_envelopes(events).unwrap();
        assert_eq!(ids(&log), vec![2, 3, 1]);
    }

    #[test]
    fn keys_order_by_total_cmp_then_seq() {
        assert!(EventKey::new(1.0, 9) < EventKey::new(2.0, 0));
        assert!(EventKey::new(1.0, 1) < EventKey::new(1.0, 2));
        assert!(EventKey::new(-0.0, 5) < EventKey::new(0.0, 0));
        assert_eq!(EventKey::new(3.0, 3), EventKey::new(3.0, 3));
    }

    #[test]
    fn with_keeps_the_log_sorted_and_refuses_duplicates() {
        let log = EventLog::empty()
            .with(env(1, 10, 5.0))
            .unwrap()
            .with(env(2, 11, 1.0))
            .unwrap()
            .with(env(3, 12, 5.0))
            .unwrap();
        assert_eq!(ids(&log), vec![2, 1, 3]);
        assert_eq!(
            log.with(env(1, 99, 9.0)).unwrap_err(),
            EventError::DuplicateId(EventId(1))
        );
        assert_eq!(
            log.with(env(9, 12, 9.0)).unwrap_err(),
            EventError::DuplicateSeq(12)
        );
        assert!(log.with(env(9, 13, f64::NAN)).is_err());
        assert_eq!(
            ids(&log),
            vec![2, 1, 3],
            "le journal d'origine est inchangé"
        );
    }

    #[test]
    fn a_negative_zero_epoch_is_normalised_to_positive_zero() {
        let log = EventLog::empty()
            .with(env(1, 1, 0.0))
            .unwrap()
            .with(env(2, 2, -0.0))
            .unwrap();
        assert!(log.iter().all(|e| e.epoch_tdb_s.to_bits() == 0));
        // Même instant : l'ordre est celui de `seq`, comme pour deux époques égales.
        assert_eq!(ids(&log), vec![1, 2]);
        assert_eq!(log.due_in(None, 0.0).count(), 2);
    }

    #[test]
    fn without_removes_one_event_and_ignores_an_absent_one() {
        let log = EventLog::empty()
            .with(env(1, 1, 1.0))
            .unwrap()
            .with(env(2, 2, 2.0))
            .unwrap();
        assert_eq!(ids(&log.without(EventId(1))), vec![2]);
        assert_eq!(log.without(EventId(7)), log);
    }

    #[test]
    fn due_in_is_after_the_cursor_and_up_to_the_instant() {
        let log = EventLog::empty()
            .with(env(1, 1, 1.0))
            .unwrap()
            .with(env(2, 2, 1.0))
            .unwrap()
            .with(env(3, 3, 2.0))
            .unwrap()
            .with(env(4, 4, 3.0))
            .unwrap();
        let due = |after, t| log.due_in(after, t).map(|e| e.id.0).collect::<Vec<_>>();
        assert_eq!(due(None, 2.0), vec![1, 2, 3]);
        assert_eq!(due(Some(EventKey::new(1.0, 1)), 2.0), vec![2, 3]);
        assert_eq!(due(Some(EventKey::new(2.0, 3)), 2.5), Vec::<u64>::new());
        assert_eq!(due(None, 0.5), Vec::<u64>::new());
        assert_eq!(due(Some(EventKey::new(1.0, 2)), 9.0), vec![3, 4]);
    }
}
