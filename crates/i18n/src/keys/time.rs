//! Clés de messages du temps (`pandora-world::time::TimeError`, lot P4, enregistrées par U2a). Préfixe `time-`, distinct
//! de `world-`, d'où un module. Textes : `locales/{en,fr}/errors-time.ftl`.

/// Arguments : `reason` (`year`, `month`, `day`, `hour`, `minute`, `second`, `leap-second`, `not-finite`).
pub const INVALID_DATE: &str = "time-invalid-date";
/// Arguments : `year`.
pub const BEFORE_LEAP_TABLE: &str = "time-before-leap-table";
/// Arguments : `s_per_s`, `min_s_per_s`, `max_s_per_s`.
pub const INVALID_WARP: &str = "time-invalid-warp";

pub const ALL: &[&str] = &[INVALID_DATE, BEFORE_LEAP_TABLE, INVALID_WARP];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_unique_and_prefixed() {
        assert!(ALL.iter().all(|k| k.starts_with("time-")));
        assert_eq!(ALL.len(), 3);
        let mut sorted = ALL.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), ALL.len());
    }
}
