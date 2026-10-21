//! Journal de phase (CA-13) : appels posés en R0 par `shell`, corps rempli en T-E3 (cause de l'arrêt par chien de
//! garde). R0 : ne retient que la dernière phase annoncée.

use std::sync::Mutex;

static LAST_PHASE: Mutex<&'static str> = Mutex::new("startup");

/// Annonce la phase en cours (`startup`, `frame`, `finish`...).
pub fn enter(phase: &'static str) {
    if let Ok(mut last) = LAST_PHASE.lock() {
        *last = phase;
    }
}

/// Dernière phase annoncée (champ `lastPhase` de `run.json`).
pub fn last() -> &'static str {
    LAST_PHASE.lock().map_or("unknown", |p| *p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_phase_is_remembered() {
        enter("frame");
        assert_eq!(last(), "frame");
    }
}
