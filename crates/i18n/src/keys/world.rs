//! Clés de messages de `world` (lot P7, complétées par U2a). Textes : `locales/{en,fr}/errors-world.ftl`. Les variantes de
//! `WorldError` qui enveloppent l'erreur d'un autre crate rendent la clé de cette erreur (`message_key` de `sim`,
//! `model`, ...) ; les autres clés, avec les arguments de leur `message_args` ou de la notice qui les porte, sont ici.
//! Les arguments `*_tdb_s` sont des secondes TDB (`{:e}`) : `ui` les présente en date UTC.

/// Arguments : `t_tdb_s` (date UTC une fois présentée par `ui`, sinon secondes TDB).
pub const OUT_OF_RANGE: &str = "world-out-of-range";
pub const CHANNEL: &str = "world-channel";
/// TX-29 : commande refusée pendant une avance.
pub const ADVANCE_IN_PROGRESS: &str = "world-advance-in-progress";
/// Arguments : `t_tdb_s`, `present_tdb_s`.
pub const ADVANCE_NOT_FUTURE: &str = "world-advance-not-future";
/// TX-30. Arguments : `t_tdb_s` (date atteinte).
pub const ADVANCE_STOPPED: &str = "world-advance-stopped";
/// TX-31 : retour à l'intérieur d'une avance longue.
pub const ADVANCE_INSIDE: &str = "world-advance-inside";
/// TX-32. Arguments : `t_tdb_s` (fin de l'avance effacée).
pub const ADVANCE_ERASED: &str = "world-advance-erased";
/// Arguments : `t_tdb_s`, `anchor_tdb_s`.
pub const REWIND_BEFORE_ANCHOR: &str = "world-rewind-before-anchor";
/// Arguments : `t_tdb_s`, `time_tdb_s`.
pub const REWIND_TO_FUTURE: &str = "world-rewind-to-future";
pub const JUMP_WITH_TEST_MASSES: &str = "world-jump-with-test-masses";
/// Arguments : `applied_events`, `pending_events`, `runtime_objects`, `created_regions`, `target_tdb_s`.
pub const JUMP_DROPS_RUNTIME_OBJECTS: &str = "world-jump-drops-runtime-objects";
/// Notice `Info` d'un saut confirmé qui a perdu des changements (A-25) ; le refus garde la clé ci-dessus.
/// Arguments : `applied_events`, `pending_events`, `runtime_objects`, `created_regions`, `target_tdb_s`.
pub const JUMP_CHANGES_DROPPED: &str = "world-jump-changes-dropped";
/// Arguments : `event`.
pub const EVENT_NOT_FOUND: &str = "world-event-not-found";
/// Arguments : `event`.
pub const EVENT_NOT_CANCELLABLE: &str = "world-event-not-cancellable";
/// Arguments : `epoch_tdb_s`, `anchor_tdb_s`.
pub const EVENT_BEFORE_ANCHOR: &str = "world-event-before-anchor";
/// Arguments : `event`.
pub const IMPACT_FAILED: &str = "world-impact-failed";
/// Arguments : `event`.
pub const SIMULATION_EVENT_IMPORTED: &str = "world-simulation-event-imported";
/// Arguments : `object`.
pub const EVENT_REMOVES_PRIMARY: &str = "world-event-removes-primary";
/// Arguments : `object`.
pub const EVENT_REMOVES_LAST_MASSIVE: &str = "world-event-removes-last-massive";
/// Arguments : `region`.
pub const FIDELITY_UNKNOWN_REGION: &str = "world-fidelity-unknown-region";
/// Arguments : `region`, `level`.
pub const FIDELITY_UNCHANGED: &str = "world-fidelity-unchanged";
pub const FIDELITY_NOT_ALONE: &str = "world-fidelity-not-alone";
/// Arguments : `region`.
pub const FIDELITY_NO_PRIMARY: &str = "world-fidelity-no-primary";
/// Arguments : `object`.
pub const FIDELITY_UNBOUND_ORBIT: &str = "world-fidelity-unbound-orbit";
/// Arguments : `region`.
pub const FIDELITY_NO_MASSIVE_BODY: &str = "world-fidelity-no-massive-body";
/// Arguments : `object`.
pub const FIDELITY_STATIC_OBJECT: &str = "world-fidelity-static-object";
/// Arguments : `object`.
pub const FIDELITY_PRIMARY_NOT_FIRST: &str = "world-fidelity-primary-not-first";
pub const SCENARIO_UNSUPPORTED: &str = "world-scenario-unsupported";
/// Arguments : `what` (`regions`, `solar-1pn` ou `test-mass-set`).
pub const SCENARIO_MISMATCH: &str = "world-scenario-mismatch";
pub const EVENTS_UNAVAILABLE: &str = "world-events-unavailable";
pub const REPLAY_STOPPED: &str = "world-replay-stopped";
/// Arguments : `event`.
pub const EVENT_MASSIVE_UNSUPPORTED: &str = "world-event-massive-unsupported";
/// Arguments : `epoch_tdb_s`, `present_tdb_s`.
pub const EVENT_BEFORE_PRESENT: &str = "world-event-before-present";
/// Arguments : `object`, `cause` (clé du message de l'erreur), puis les arguments de cette erreur.
pub const PUBLISH_OBJECT_OMITTED: &str = "world-publish-object-omitted";
/// Arguments : `cause` (clé du message de l'erreur), puis les arguments de cette erreur.
pub const PUBLISH_FAILED: &str = "world-publish-failed";

/// Réponse de l'hôte à `SaveGame` et `LoadGame` tant que U4j n'est pas livré (A-38) : aucun argument.
pub const COMMAND_UNAVAILABLE: &str = "world-command-unavailable";
/// Arguments : `event`. `cancel` d'un événement de clé <= `history_until` (A-40, ADR-0027 point 10).
pub const EVENT_HISTORICAL: &str = "world-event-historical";
/// Arguments : `what` (`locals`, `counters`, `regions` ou `test-mass-set`).
pub const SAVE_MISMATCH: &str = "world-save-mismatch";
/// Arguments : `object`.
pub const SAVE_PROVENANCE: &str = "world-save-provenance";
/// Arguments : `event`.
pub const SAVE_SIMULATION_EVENT: &str = "world-save-simulation-event";
pub const SAVE_HALTED: &str = "world-save-halted";

/// Arguments : `max`.
pub const TOO_MANY_REGIONS: &str = "world-too-many-regions";

pub const ALL: &[&str] = &[
    OUT_OF_RANGE,
    CHANNEL,
    ADVANCE_IN_PROGRESS,
    ADVANCE_NOT_FUTURE,
    ADVANCE_STOPPED,
    ADVANCE_INSIDE,
    ADVANCE_ERASED,
    REWIND_BEFORE_ANCHOR,
    REWIND_TO_FUTURE,
    JUMP_WITH_TEST_MASSES,
    JUMP_DROPS_RUNTIME_OBJECTS,
    JUMP_CHANGES_DROPPED,
    EVENT_NOT_FOUND,
    EVENT_NOT_CANCELLABLE,
    EVENT_BEFORE_ANCHOR,
    IMPACT_FAILED,
    SIMULATION_EVENT_IMPORTED,
    EVENT_REMOVES_PRIMARY,
    EVENT_REMOVES_LAST_MASSIVE,
    FIDELITY_UNKNOWN_REGION,
    FIDELITY_UNCHANGED,
    FIDELITY_NOT_ALONE,
    FIDELITY_NO_PRIMARY,
    FIDELITY_UNBOUND_ORBIT,
    FIDELITY_NO_MASSIVE_BODY,
    FIDELITY_STATIC_OBJECT,
    FIDELITY_PRIMARY_NOT_FIRST,
    SCENARIO_UNSUPPORTED,
    SCENARIO_MISMATCH,
    EVENTS_UNAVAILABLE,
    REPLAY_STOPPED,
    EVENT_MASSIVE_UNSUPPORTED,
    TOO_MANY_REGIONS,
    EVENT_BEFORE_PRESENT,
    PUBLISH_OBJECT_OMITTED,
    PUBLISH_FAILED,
    COMMAND_UNAVAILABLE,
    EVENT_HISTORICAL,
    SAVE_MISMATCH,
    SAVE_PROVENANCE,
    SAVE_SIMULATION_EVENT,
    SAVE_HALTED,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_unique_and_prefixed() {
        assert!(ALL.iter().all(|k| k.starts_with("world-")));
        assert_eq!(ALL.len(), 42);
        let mut sorted = ALL.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), ALL.len());
    }
}
