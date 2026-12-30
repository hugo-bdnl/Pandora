//! Charge utile de `long-advance` (ADR-0033 § 3) : refus à la saisie comme à l'application, version inconnue refusée. L'effet
//! de l'avance sur le monde est dans `world/tests/e22_long_advance.rs`.

use pandora_content::builtin;
use pandora_content::events::long_advance::{KIND, LongAdvance, SCHEMA_VERSION};
use pandora_events::{Change, EventContext, EventError, EventType, Registries, StateLookup};
use pandora_model::{EventId, ObjectId, ObjectStore, RegionId, StateVector};
use serde_json::{Value, json};

const NOW_TDB_S: f64 = 10.0;

struct NoStates;

impl StateLookup for NoStates {
    fn state(&self, _: ObjectId) -> Option<StateVector> {
        None
    }
}

fn ctx<'a>(registries: &'a Registries, objects: &'a ObjectStore) -> EventContext<'a> {
    EventContext {
        t_tdb_s: NOW_TDB_S,
        event: EventId(9),
        objects,
        states: &NoStates,
        categories: &registries.categories,
        first_runtime_object_id: 1 << 32,
        known_message_keys: &[],
    }
}

fn payload(until_tdb_s: f64) -> Value {
    json!({ "until_tdb_s": until_tdb_s, "follow_moons": true })
}

#[test]
fn a_valid_advance_suspends_the_solar_system_until_its_end() {
    let (registries, objects) = (builtin().unwrap(), ObjectStore::empty());
    let ctx = ctx(&registries, &objects);
    LongAdvance.validate(&payload(20.0), &ctx).expect("valide");
    let out = LongAdvance.apply(&payload(20.0), &ctx).expect("appliquée");
    assert_eq!(
        out.changes,
        [Change::Suspend {
            region: RegionId(0),
            until_tdb_s: 20.0,
            follow_moons: true,
        }]
    );
    assert!(LongAdvance.created_object_ids(&payload(20.0)).is_empty());
}

#[test]
fn a_bad_payload_is_refused_at_validate_and_at_apply() {
    let (registries, objects) = (builtin().unwrap(), ObjectStore::empty());
    let ctx = ctx(&registries, &objects);
    let bad = [
        payload(NOW_TDB_S),
        payload(NOW_TDB_S - 1.0),
        json!({ "until_tdb_s": 20.0 }),
        json!({ "until_tdb_s": "20", "follow_moons": true }),
        json!({ "until_tdb_s": 20.0, "follow_moons": true, "extra": 1 }),
    ];
    for p in bad {
        let refused = |r: Result<(), EventError>| matches!(r, Err(EventError::InvalidPayload(_)));
        assert!(refused(LongAdvance.validate(&p, &ctx)), "saisie : {p}");
        assert!(
            refused(LongAdvance.apply(&p, &ctx).map(|_| ())),
            "application : {p}"
        );
    }
}

#[test]
fn only_the_current_schema_version_is_accepted() {
    assert_eq!(LongAdvance.kind().0, KIND);
    assert_eq!(LongAdvance.schema_version(), SCHEMA_VERSION);
    let p = payload(20.0);
    assert_eq!(
        LongAdvance.migrate(SCHEMA_VERSION, p.clone()),
        Ok(p.clone())
    );
    assert!(matches!(
        LongAdvance.migrate(SCHEMA_VERSION + 1, p),
        Err(EventError::UnsupportedVersion { version, .. }) if version == SCHEMA_VERSION + 1
    ));
}
