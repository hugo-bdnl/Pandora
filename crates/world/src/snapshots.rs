//! Snapshots (ADR-0015), lot P4 : ancre, événement, récent, historique, plafond dur.
//!
//! Un snapshot du monde regroupe, par région, le snapshot de son propagateur (état de reprise complet, ADR-0009
//! règle 7) et le magasin d'objets (`Arc`, partagé tant qu'aucun événement ne l'a changé, ADR-0011). Les snapshots sont
//! partagés par `Arc` entre les classes : un « récent » promu en « historique » n'occupe la mémoire qu'une fois.
//! Les octets sont comptés une seule fois par snapshot distinct.
//!
//! La cadence des classes « récent » et « historique » dépend du temps de CALCUL d'intégration cumulé (ADR-0015
//! point 2), mesuré par l'appelant (l'hôte) et fourni par [`SnapshotRing::due`] : choisir l'instant de prise selon le
//! temps de calcul ne change pas l'état, le déterminisme reste intact.

use std::collections::{BTreeSet, VecDeque};
use std::sync::Arc;

use pandora_model::ObjectStore;

use crate::region::PropagatorSnapshot;

/// Classe d'un snapshot (ordre = indice dans [`SnapshotStats::count_by_class`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapshotClass {
    Anchor,
    Event,
    Recent,
    History,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SnapshotPolicy {
    pub event_slots: usize,
    pub recent_slots: usize,
    pub history_slots: usize,
    pub recent_period_compute_s: f64,
    pub history_period_compute_s: f64,
    pub hard_cap_bytes: usize,
}

impl Default for SnapshotPolicy {
    /// 10, 40, 30, 1 s, 10 s, 512 Mio = 536 870 912 o (contrat d'API).
    fn default() -> Self {
        Self {
            event_slots: 10,
            recent_slots: 40,
            history_slots: 30,
            recent_period_compute_s: 1.0,
            history_period_compute_s: 10.0,
            hard_cap_bytes: 536_870_912,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SnapshotStats {
    /// Octets occupés par les snapshots distincts (tas des états de reprise compris).
    pub bytes: usize,
    /// Nombre de places occupées par classe : ancre, événement, récent, historique (un snapshot promu compte dans
    /// les deux classes, mais ses octets une seule fois).
    pub count_by_class: [usize; 4],
    /// Durée murale de la dernière ré-intégration d'un retour arrière, mesurée par l'hôte.
    pub last_replay_wall_s: f64,
}

/// Snapshot du monde à l'instant `t_tdb_s`.
pub(crate) struct WorldSnapshot {
    pub(crate) t_tdb_s: f64,
    pub(crate) store: ObjectStore,
    /// Un snapshot de propagateur par région, dans l'ordre de `RegionId`.
    pub(crate) propagators: Vec<Box<dyn PropagatorSnapshot>>,
    bytes: usize,
}

impl WorldSnapshot {
    pub(crate) fn new(
        t_tdb_s: f64,
        store: ObjectStore,
        propagators: Vec<Box<dyn PropagatorSnapshot>>,
    ) -> Self {
        // Le magasin est partagé par `Arc` avec le monde vivant : non compté (un événement qui le change, lot P5,
        // en fera une copie propre, à compter alors).
        let bytes = std::mem::size_of::<Self>()
            + propagators.capacity() * std::mem::size_of::<Box<dyn PropagatorSnapshot>>()
            + propagators.iter().map(|p| p.bytes()).sum::<usize>();
        Self {
            t_tdb_s,
            store,
            propagators,
            bytes,
        }
    }

    pub(crate) fn bytes(&self) -> usize {
        self.bytes
    }
}

/// Ce que la cadence demande après du calcul d'intégration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Due {
    /// Prendre un snapshot « récent » maintenant.
    pub(crate) recent: bool,
    /// Le promouvoir aussi en « historique ».
    pub(crate) history: bool,
}

/// Les quatre classes de l'ADR-0015.
pub(crate) struct SnapshotRing {
    policy: SnapshotPolicy,
    anchor: Arc<WorldSnapshot>,
    events: VecDeque<Arc<WorldSnapshot>>,
    recent: VecDeque<Arc<WorldSnapshot>>,
    history: VecDeque<Arc<WorldSnapshot>>,
    recent_compute_s: f64,
    history_compute_s: f64,
    last_replay_wall_s: f64,
}

impl SnapshotRing {
    pub(crate) fn new(policy: SnapshotPolicy, anchor: WorldSnapshot) -> Self {
        Self {
            policy,
            anchor: Arc::new(anchor),
            events: VecDeque::new(),
            recent: VecDeque::new(),
            history: VecDeque::new(),
            recent_compute_s: 0.0,
            history_compute_s: 0.0,
            last_replay_wall_s: 0.0,
        }
    }

    pub(crate) fn anchor_tdb_s(&self) -> f64 {
        self.anchor.t_tdb_s
    }

    /// Classe « événement » : les `event_slots` derniers, avant chaque événement appliqué.
    pub(crate) fn record_event(&mut self, snapshot: WorldSnapshot) {
        self.events.push_back(Arc::new(snapshot));
        while self.events.len() > self.policy.event_slots {
            self.events.pop_front();
        }
        self.enforce_cap();
    }

    /// Ajoute `compute_s` de calcul d'intégration cumulé et dit si un snapshot est dû. Une période de calcul écoulée
    /// remet son compteur à zéro (le snapshot dû est pris par l'appelant dans la foulée).
    pub(crate) fn due(&mut self, compute_s: f64) -> Due {
        self.recent_compute_s += compute_s;
        self.history_compute_s += compute_s;
        let history = self.history_compute_s >= self.policy.history_period_compute_s;
        let recent = history || self.recent_compute_s >= self.policy.recent_period_compute_s;
        if recent {
            self.recent_compute_s = 0.0;
        }
        if history {
            self.history_compute_s = 0.0;
        }
        Due { recent, history }
    }

    /// Classe « récent » (les `recent_slots` derniers), promu en « historique » si demandé : `history_slots` places,
    /// dont la moitié ancienne est éclaircie d'un sur deux quand elles sont pleines.
    pub(crate) fn record_cadence(&mut self, snapshot: WorldSnapshot, promote: bool) {
        let snapshot = Arc::new(snapshot);
        self.recent.push_back(Arc::clone(&snapshot));
        while self.recent.len() > self.policy.recent_slots {
            self.recent.pop_front();
        }
        if promote {
            self.push_history(snapshot);
        }
        self.enforce_cap();
    }

    fn push_history(&mut self, snapshot: Arc<WorldSnapshot>) {
        if self.history.len() >= self.policy.history_slots {
            let older_half = self.history.len() / 2;
            let thinned: VecDeque<_> = std::mem::take(&mut self.history)
                .into_iter()
                .enumerate()
                .filter(|(i, _)| *i >= older_half || i % 2 == 0)
                .map(|(_, s)| s)
                .collect();
            self.history = thinned;
        }
        while self.history.len() >= self.policy.history_slots.max(1) {
            self.history.pop_front();
        }
        if self.policy.history_slots > 0 {
            self.history.push_back(snapshot);
        }
    }

    /// Plafond dur (ADR-0015 point 3) : réduire d'abord l'historique, puis le récent ; l'ancre et les événements restent.
    fn enforce_cap(&mut self) {
        while self.bytes() > self.policy.hard_cap_bytes {
            if self.history.pop_front().is_some() || self.recent.pop_front().is_some() {
                continue;
            }
            break;
        }
    }

    fn all(&self) -> impl Iterator<Item = &Arc<WorldSnapshot>> {
        std::iter::once(&self.anchor)
            .chain(&self.events)
            .chain(&self.recent)
            .chain(&self.history)
    }

    /// Octets des snapshots distincts.
    pub(crate) fn bytes(&self) -> usize {
        let mut seen = BTreeSet::new();
        self.all()
            .filter(|s| seen.insert(Arc::as_ptr(s) as usize))
            .map(|s| s.bytes())
            .sum()
    }

    /// Snapshots d'instant <= `t_tdb_s`, du plus récent au plus ancien (l'ancre en dernier recours), sans doublon.
    pub(crate) fn candidates_before(&self, t_tdb_s: f64) -> Vec<Arc<WorldSnapshot>> {
        let mut seen = BTreeSet::new();
        let mut found: Vec<_> = self
            .all()
            .filter(|s| s.t_tdb_s <= t_tdb_s && seen.insert(Arc::as_ptr(s) as usize))
            .cloned()
            .collect();
        // Tri stable : à instant égal, l'ordre de classe (ancre, événement, récent, historique) est conservé.
        found.sort_by(|a, b| b.t_tdb_s.total_cmp(&a.t_tdb_s));
        found
    }

    /// Oublie les snapshots postérieurs à `t_tdb_s` (la ligne du temps repart de là) ; l'ancre reste.
    pub(crate) fn truncate_after(&mut self, t_tdb_s: f64) {
        for queue in [&mut self.events, &mut self.recent, &mut self.history] {
            queue.retain(|s| s.t_tdb_s <= t_tdb_s);
        }
    }

    pub(crate) fn set_last_replay_wall_s(&mut self, wall_s: f64) {
        self.last_replay_wall_s = wall_s;
    }

    pub(crate) fn stats(&self) -> SnapshotStats {
        SnapshotStats {
            bytes: self.bytes(),
            count_by_class: [1, self.events.len(), self.recent.len(), self.history.len()],
            last_replay_wall_s: self.last_replay_wall_s,
        }
    }

    /// Classe et instant de chaque place, pour les tests et le diagnostic.
    pub(crate) fn times_tdb_s(&self) -> Vec<(SnapshotClass, f64)> {
        let tag = |class, queue: &VecDeque<Arc<WorldSnapshot>>| {
            queue
                .iter()
                .map(move |s| (class, s.t_tdb_s))
                .collect::<Vec<_>>()
        };
        let mut out = vec![(SnapshotClass::Anchor, self.anchor.t_tdb_s)];
        out.extend(tag(SnapshotClass::Event, &self.events));
        out.extend(tag(SnapshotClass::Recent, &self.recent));
        out.extend(tag(SnapshotClass::History, &self.history));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::any::Any;

    struct Dummy(usize);

    impl PropagatorSnapshot for Dummy {
        fn bytes(&self) -> usize {
            self.0
        }
        fn as_any(&self) -> &dyn Any {
            self
        }
    }

    fn snap(t_tdb_s: f64, payload_bytes: usize) -> WorldSnapshot {
        WorldSnapshot::new(
            t_tdb_s,
            ObjectStore::empty(),
            vec![Box::new(Dummy(payload_bytes))],
        )
    }

    /// Taille d'un snapshot de test, structure comprise.
    fn size(payload_bytes: usize) -> usize {
        snap(0.0, payload_bytes).bytes()
    }

    fn ring(policy: SnapshotPolicy) -> SnapshotRing {
        SnapshotRing::new(policy, snap(0.0, 1000))
    }

    /// Une seconde de calcul à la fois : prend les snapshots dus à l'instant `t`.
    fn tick(r: &mut SnapshotRing, t: f64, bytes: usize) {
        let due = r.due(1.0);
        if due.recent {
            r.record_cadence(snap(t, bytes), due.history);
        }
    }

    #[test]
    fn default_policy_is_the_adr_0015_contract() {
        let p = SnapshotPolicy::default();
        assert_eq!(
            (p.event_slots, p.recent_slots, p.history_slots),
            (10, 40, 30)
        );
        assert_eq!(
            (p.recent_period_compute_s, p.history_period_compute_s),
            (1.0, 10.0)
        );
        assert_eq!(p.hard_cap_bytes, 536_870_912);
    }

    #[test]
    fn event_class_keeps_the_ten_last() {
        let mut r = ring(SnapshotPolicy::default());
        for k in 1..=25 {
            r.record_event(snap(f64::from(k), 100));
        }
        let times = r.times_tdb_s();
        let events: Vec<f64> = times
            .iter()
            .filter(|(c, _)| *c == SnapshotClass::Event)
            .map(|(_, t)| *t)
            .collect();
        assert_eq!(events, (16..=25).map(f64::from).collect::<Vec<_>>());
    }

    #[test]
    fn recent_every_second_history_every_ten_seconds_of_compute() {
        let mut r = ring(SnapshotPolicy::default());
        // 10 s de calcul par pas de 0,25 s : 10 récents, 1 historique (le dixième).
        for k in 1..=40 {
            let due = r.due(0.25);
            if due.recent {
                r.record_cadence(snap(f64::from(k), 100), due.history);
            }
        }
        let s = r.stats();
        assert_eq!(s.count_by_class, [1, 0, 10, 1]);
        // 100 s de plus : le récent plafonne à 40, l'historique reçoit 10 promotions.
        for k in 0..100 {
            tick(&mut r, 100.0 + f64::from(k), 100);
        }
        let s = r.stats();
        assert_eq!(s.count_by_class, [1, 0, 40, 11]);
        // Un snapshot promu est partagé : ses octets ne sont comptés qu'une fois.
        let shared = r
            .recent
            .iter()
            .filter(|s| r.history.iter().any(|h| Arc::ptr_eq(s, h)))
            .count();
        assert!(shared > 0);
        let others = 40 + 11 - shared;
        assert_eq!(s.bytes, size(1000) + others * size(100));
    }

    #[test]
    fn history_thins_the_older_half_when_full() {
        let policy = SnapshotPolicy {
            history_slots: 8,
            ..SnapshotPolicy::default()
        };
        let mut r = ring(policy);
        for k in 1..=8 {
            r.push_history(Arc::new(snap(f64::from(k), 10)));
        }
        assert_eq!(r.history.len(), 8);
        r.push_history(Arc::new(snap(9.0, 10)));
        // Moitié ancienne (indices 0..4 : t = 1, 2, 3, 4) éclaircie d'un sur deux : 1 et 3 restent ; puis 5..8 et 9.
        let kept: Vec<f64> = r.history.iter().map(|s| s.t_tdb_s).collect();
        assert_eq!(kept, vec![1.0, 3.0, 5.0, 6.0, 7.0, 8.0, 9.0]);
        assert!(r.history.len() <= 8);
    }

    #[test]
    fn hard_cap_evicts_history_then_recent_and_never_the_anchor_or_events() {
        let each = size(10_000);
        let policy = SnapshotPolicy {
            hard_cap_bytes: size(1000) + 3 * each + 5 * each,
            ..SnapshotPolicy::default()
        };
        let mut r = ring(policy);
        for k in 1..=3 {
            r.record_event(snap(f64::from(k), 10_000));
        }
        for k in 0..60 {
            tick(&mut r, 10.0 + f64::from(k), 10_000);
        }
        let s = r.stats();
        assert!(
            s.bytes <= policy.hard_cap_bytes,
            "{} > {}",
            s.bytes,
            policy.hard_cap_bytes
        );
        assert_eq!(s.count_by_class[0], 1);
        assert_eq!(s.count_by_class[1], 3);
        assert_eq!(s.count_by_class[3], 0, "l'historique cède d'abord");
        assert!(s.count_by_class[2] <= 5 && s.count_by_class[2] >= 1);
        // Plafond plus bas que l'ancre et les événements : eux seuls restent.
        let tiny = SnapshotPolicy {
            hard_cap_bytes: 1,
            ..SnapshotPolicy::default()
        };
        let mut r = ring(tiny);
        r.record_event(snap(1.0, 10_000));
        tick(&mut r, 2.0, 10_000);
        let s = r.stats();
        assert_eq!(s.count_by_class, [1, 1, 0, 0]);
    }

    #[test]
    fn candidates_are_the_snapshots_at_or_before_the_date_newest_first() {
        let mut r = ring(SnapshotPolicy::default());
        r.record_event(snap(5.0, 10));
        for k in 0..30 {
            tick(&mut r, 10.0 + f64::from(k), 10);
        }
        let times: Vec<f64> = r
            .candidates_before(20.5)
            .iter()
            .map(|s| s.t_tdb_s)
            .collect();
        assert_eq!(times.first(), Some(&20.0));
        assert_eq!(times.last(), Some(&0.0), "l'ancre en dernier recours");
        assert!(times.windows(2).all(|w| w[0] >= w[1]));
        assert!(times.iter().all(|t| *t <= 20.5));
        // Un snapshot promu n'est proposé qu'une fois.
        let mut unique = times.clone();
        unique.dedup();
        assert_eq!(unique, times);
        assert!(r.candidates_before(-1.0).is_empty());
    }

    #[test]
    fn truncate_after_drops_the_future_and_keeps_the_anchor() {
        let mut r = ring(SnapshotPolicy::default());
        r.record_event(snap(5.0, 10));
        r.record_event(snap(50.0, 10));
        for k in 0..30 {
            tick(&mut r, 10.0 + f64::from(k), 10);
        }
        r.truncate_after(20.5);
        assert!(r.times_tdb_s().iter().all(|(_, t)| *t <= 20.5));
        assert_eq!(r.stats().count_by_class[0], 1);
        r.truncate_after(-5.0);
        assert_eq!(r.stats().count_by_class, [1, 0, 0, 0]);
    }

    #[test]
    fn non_positive_compute_never_triggers_a_snapshot() {
        let mut r = ring(SnapshotPolicy::default());
        assert_eq!(
            r.due(0.0),
            Due {
                recent: false,
                history: false
            }
        );
        assert_eq!(
            r.due(0.5),
            Due {
                recent: false,
                history: false
            }
        );
        assert_eq!(
            r.due(0.5),
            Due {
                recent: true,
                history: false
            }
        );
    }
}
