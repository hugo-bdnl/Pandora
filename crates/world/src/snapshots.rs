//! Snapshots (ADR-0015), lot P4.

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
    pub bytes: usize,
    pub count_by_class: [usize; 4],
    pub last_replay_wall_s: f64,
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
