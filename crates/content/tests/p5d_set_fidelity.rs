//! Lot P5d, étape S2 : le type d'événement `set-fidelity` (plan-p5d.md § S2 ; ADR-0013 points 3 à 5, ENF-22).
//!
//! | Test | Critère |
//! |---|---|
//! | `the_builtin_registry_holds_the_three_event_types` | `builtin` compte 3 types |
//! | `set_fidelity_emits_exactly_one_change_for_each_level` | un seul `Change::SetFidelity`, aucun objet créé |
//! | `the_payload_uses_the_serde_form_of_fidelity` | `"NBody"`, `"Analytic"`, `"Frozen"` |
//! | `a_malformed_payload_is_refused_at_validate_and_at_apply` | champ manquant, niveau inconnu, région non entière |
//! | `apply_is_pure_and_migrate_is_the_identity_in_version_1` | ADR-0005 ; `UnsupportedVersion` sinon |

use std::collections::BTreeSet;

use pandora_content::builtin;
use pandora_content::events::SetFidelity;
use pandora_events::{
    Change, EventContext, EventError, EventKind, EventRegistry, EventType, Registries, StateLookup,
};
use pandora_model::{EventId, Fidelity, ObjectId, ObjectStore, RegionId, StateVector};
use serde_json::json;

struct NoStates;

impl StateLookup for NoStates {
    fn state(&self, _: ObjectId) -> Option<StateVector> {
        None
    }
}

fn kind() -> EventKind {
    EventKind("set-fidelity".to_owned())
}

fn ctx<'a>(registries: &'a Registries, objects: &'a ObjectStore) -> EventContext<'a> {
    EventContext {
        t_tdb_s: 10.0,
        event: EventId(9),
        objects,
        states: &NoStates,
        categories: &registries.categories,
        first_runtime_object_id: 1 << 32,
        known_message_keys: &[],
    }
}

#[test]
fn the_builtin_registry_holds_the_eleven_event_types() {
    let r = builtin().unwrap();
    let kinds: BTreeSet<String> = r.events.kinds().map(|k| k.0.clone()).collect();
    assert_eq!(
        kinds,
        [
            "create-body",
            "create-system",
            "disruption",
            "impact",
            "long-advance",
            "modify-body",
            "remove-body",
            "set-fidelity",
            "spawn-body",
            "supernova",
            "tidal-warning",
        ]
        .map(str::to_owned)
        .into_iter()
        .collect()
    );
    let t = r.events.get(&kind()).expect("set-fidelity enregistré");
    assert_eq!(t.kind(), kind());
    assert_eq!(t.schema_version(), 1);
    // Un second enregistrement du même type est refusé (une ligne par type).
    assert!(matches!(
        EventRegistry::new()
            .register(std::sync::Arc::new(SetFidelity))
            .and_then(|e| e.register(std::sync::Arc::new(SetFidelity))),
        Err(EventError::DuplicateKind(_))
    ));
}

#[test]
fn set_fidelity_emits_exactly_one_change_for_each_level() {
    let r = builtin().unwrap();
    let store = ObjectStore::empty();
    let t = r.events.get(&kind()).unwrap();
    for (name, level) in [
        ("NBody", Fidelity::NBody),
        ("Analytic", Fidelity::Analytic),
        ("Frozen", Fidelity::Frozen),
    ] {
        let payload = json!({ "region": 7, "level": name });
        t.validate(&payload, &ctx(&r, &store)).unwrap();
        let outcome = t.apply(&payload, &ctx(&r, &store)).unwrap();
        assert_eq!(
            outcome.changes,
            vec![Change::SetFidelity {
                region: RegionId(7),
                level
            }]
        );
        assert!(outcome.report.is_none());
        assert!(
            t.created_object_ids(&payload).is_empty(),
            "aucun objet créé"
        );
    }
}

#[test]
fn the_payload_uses_the_serde_form_of_fidelity() {
    // Le niveau est écrit tel que `serde_json` écrit `Fidelity` : l'aller-retour est exact.
    for level in [Fidelity::NBody, Fidelity::Analytic, Fidelity::Frozen] {
        let written = serde_json::to_value(level).unwrap();
        let payload = json!({ "region": 0, "level": written });
        let outcome = SetFidelity
            .apply(&payload, &ctx(&builtin().unwrap(), &ObjectStore::empty()))
            .unwrap();
        assert_eq!(
            outcome.changes,
            vec![Change::SetFidelity {
                region: RegionId(0),
                level
            }]
        );
    }
    assert_eq!(
        serde_json::to_value(Fidelity::Analytic).unwrap(),
        json!("Analytic")
    );
}

#[test]
fn a_malformed_payload_is_refused_at_validate_and_at_apply() {
    let r = builtin().unwrap();
    let store = ObjectStore::empty();
    let t = r.events.get(&kind()).unwrap();
    let cases = [
        ("niveau manquant", json!({ "region": 1 })),
        ("région manquante", json!({ "level": "Frozen" })),
        ("niveau inconnu", json!({ "region": 1, "level": "Quantum" })),
        (
            "niveau en minuscules",
            json!({ "region": 1, "level": "frozen" }),
        ),
        ("niveau non textuel", json!({ "region": 1, "level": 2 })),
        (
            "région fractionnaire",
            json!({ "region": 1.5, "level": "NBody" }),
        ),
        ("région négative", json!({ "region": -1, "level": "NBody" })),
        (
            "région textuelle",
            json!({ "region": "1", "level": "NBody" }),
        ),
        (
            "région hors de u32",
            json!({ "region": 4_294_967_296_u64, "level": "NBody" }),
        ),
        (
            "champ inconnu",
            json!({ "region": 1, "level": "NBody", "force": true }),
        ),
        ("charge utile non objet", json!([1, "NBody"])),
        ("charge utile nulle", json!(null)),
    ];
    for (name, payload) in cases {
        assert!(
            matches!(
                t.validate(&payload, &ctx(&r, &store)),
                Err(EventError::InvalidPayload(_))
            ),
            "validate : {name}"
        );
        assert!(
            matches!(
                t.apply(&payload, &ctx(&r, &store)),
                Err(EventError::InvalidPayload(_))
            ),
            "apply : {name}"
        );
    }
}

#[test]
fn apply_is_pure_and_migrate_is_the_identity_in_version_1() {
    let r = builtin().unwrap();
    let store = ObjectStore::empty();
    let t = r.events.get(&kind()).unwrap();
    let payload = json!({ "region": 3, "level": "Analytic" });
    let first = t.apply(&payload, &ctx(&r, &store)).unwrap();
    let second = t.apply(&payload, &ctx(&r, &store)).unwrap();
    assert_eq!(first, second);
    assert_eq!(t.migrate(1, payload.clone()).unwrap(), payload);
    for version in [0, 2, 9] {
        assert!(matches!(
            t.migrate(version, payload.clone()),
            Err(EventError::UnsupportedVersion { version: v, .. }) if v == version
        ));
    }
}
