//! Lot P5a : les types d'événements `modify-body` et `remove-body` et les registres livrés (`builtin()`).
//!
//! | Test | Exigence |
//! |---|---|
//! | `modify_body_on_a_test_mass_emits_set_state_then_set_property` | ADR-0022 point 1 : `SetState` et `SetProperty` seulement |
//! | `a_changed_property_keeps_the_previous_quantity_as_its_original` | ENF-24 : valeur d'origine dans la provenance |
//! | `a_massive_or_unknown_target_is_refused` | ADR-0022 : types limités aux masses-tests |
//! | `payloads_are_checked_at_submit_and_at_apply` | forme, finitude, doublons, champs inconnus |
//! | `apply_is_pure` | ADR-0005 : même entrée, même sortie |
//! | `remove_body_emits_remove_object` | `RemoveObject` d'une masse-test |
//! | `migrate_accepts_only_the_current_version` | `UnsupportedVersion` sinon |

use std::collections::BTreeMap;

use pandora_content::builtin;
use pandora_events::{Change, EventContext, EventError, EventKind, Registries, StateLookup};
use pandora_model::{
    CategoryId, EventId, Object, ObjectId, ObjectStore, PropertyKey, Provenance, Quantity,
    RegionId, StateVector, Unit,
};
use serde_json::json;

const TEST_MASS: ObjectId = ObjectId(100);
const PLANET: ObjectId = ObjectId(1);

struct NoStates;

impl StateLookup for NoStates {
    fn state(&self, _: ObjectId) -> Option<StateVector> {
        None
    }
}

fn object(id: ObjectId, category: &str, properties: BTreeMap<PropertyKey, Quantity>) -> Object {
    Object {
        id,
        category: CategoryId::new(category),
        name: format!("o{}", id.0),
        horizons_id: None,
        region: RegionId(0),
        provenance: Provenance::Created { event: EventId(0) },
        state_provenance: Provenance::Created { event: EventId(0) },
        properties,
    }
}

fn world(registries: &Registries) -> ObjectStore {
    let gm = Quantity {
        value_si: 1.0e14,
        unit: Unit::M3PerS2,
        provenance: Provenance::Created { event: EventId(0) },
    };
    let mass = Quantity {
        value_si: 5.0e11,
        unit: Unit::Kg,
        provenance: Provenance::Created { event: EventId(0) },
    };
    ObjectStore::empty()
        .with_object(
            object(
                PLANET,
                "planet",
                BTreeMap::from([(PropertyKey::new("gm"), gm)]),
            ),
            &registries.categories,
        )
        .unwrap()
        .with_object(
            object(
                TEST_MASS,
                "test_mass",
                BTreeMap::from([(PropertyKey::new("mass"), mass)]),
            ),
            &registries.categories,
        )
        .unwrap()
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

fn kind(k: &str) -> EventKind {
    EventKind(k.to_owned())
}

fn state_json() -> serde_json::Value {
    json!({ "position_m": [1.0, 2.0, 3.0], "velocity_m_per_s": [4.0, 5.0, 6.0] })
}

#[test]
fn modify_body_on_a_test_mass_emits_set_state_then_set_property() {
    let r = builtin().unwrap();
    let store = world(&r);
    let payload = json!({
        "object": TEST_MASS.0,
        "state": state_json(),
        "properties": [{ "key": "radius", "value_si": 250.0, "unit": "M" }],
    });
    let t = r.events.get(&kind("modify-body")).unwrap();
    t.validate(&payload, &ctx(&r, &store)).unwrap();
    let outcome = t.apply(&payload, &ctx(&r, &store)).unwrap();
    assert_eq!(outcome.changes.len(), 2);
    assert!(matches!(
        &outcome.changes[0],
        Change::SetState { id, state } if *id == TEST_MASS && state.position_m == [1.0, 2.0, 3.0]
    ));
    // Grandeur nouvelle : créée par l'événement.
    match &outcome.changes[1] {
        Change::SetProperty { id, key, quantity } => {
            assert_eq!((*id, key.0.as_str()), (TEST_MASS, "radius"));
            assert_eq!(quantity.value_si, 250.0);
            assert_eq!(
                quantity.provenance,
                Provenance::Created { event: EventId(9) }
            );
        }
        other => panic!("SetProperty attendu : {other:?}"),
    }
    assert!(outcome.report.is_none());
}

#[test]
fn a_changed_property_keeps_the_previous_quantity_as_its_original() {
    let r = builtin().unwrap();
    let store = world(&r);
    let payload = json!({
        "object": TEST_MASS.0,
        "properties": [{ "key": "mass", "value_si": 2.0e12, "unit": "Kg" }],
    });
    let t = r.events.get(&kind("modify-body")).unwrap();
    let outcome = t.apply(&payload, &ctx(&r, &store)).unwrap();
    let Change::SetProperty { quantity, .. } = &outcome.changes[0] else {
        panic!("SetProperty attendu");
    };
    let Provenance::Modified { event, .. } = &quantity.provenance else {
        panic!("Modified attendu : {:?}", quantity.provenance);
    };
    assert_eq!(*event, EventId(9));
    let origin = quantity.provenance.origin().expect("valeur d'origine");
    match origin {
        pandora_model::Original::Quantity(q) => assert_eq!(q.value_si, 5.0e11),
        other @ pandora_model::Original::State { .. } => panic!("grandeur attendue : {other:?}"),
    }
    // Une autre unité que celle de la grandeur existante est refusée.
    let bad = json!({
        "object": TEST_MASS.0,
        "properties": [{ "key": "mass", "value_si": 2.0e12, "unit": "M" }],
    });
    assert!(matches!(
        t.apply(&bad, &ctx(&r, &store)),
        Err(EventError::Model(pandora_model::ModelError::UnitMismatch(
            _
        )))
    ));
}

#[test]
fn a_massive_or_unknown_target_is_refused() {
    let r = builtin().unwrap();
    let store = world(&r);
    for k in ["modify-body", "remove-body"] {
        let t = r.events.get(&kind(k)).unwrap();
        let massive = json!({ "object": PLANET.0, "state": state_json() });
        let massive = if k == "remove-body" {
            json!({ "object": PLANET.0 })
        } else {
            massive
        };
        assert_eq!(
            t.apply(&massive, &ctx(&r, &store)).unwrap_err(),
            EventError::NotATestMass(PLANET),
            "{k}"
        );
        let unknown = if k == "remove-body" {
            json!({ "object": 777 })
        } else {
            json!({ "object": 777, "state": state_json() })
        };
        assert!(
            matches!(
                t.apply(&unknown, &ctx(&r, &store)),
                Err(EventError::Model(pandora_model::ModelError::UnknownObject(
                    ObjectId(777)
                )))
            ),
            "{k}"
        );
    }
}

#[test]
fn payloads_are_checked_at_submit_and_at_apply() {
    let r = builtin().unwrap();
    let store = world(&r);
    let t = r.events.get(&kind("modify-body")).unwrap();
    let invalid = [
        json!({ "object": TEST_MASS.0 }),
        json!({ "object": TEST_MASS.0, "state": { "position_m": [1.0, 2.0], "velocity_m_per_s": [0.0, 0.0, 0.0] } }),
        json!({ "object": TEST_MASS.0, "extra": 1, "state": state_json() }),
        json!({ "object": TEST_MASS.0, "properties": [
            { "key": "mass", "value_si": 1.0, "unit": "Kg" },
            { "key": "mass", "value_si": 2.0, "unit": "Kg" }] }),
        json!({ "object": TEST_MASS.0, "properties": [{ "key": "mass", "value_si": 1.0, "unit": "Parsec" }] }),
        json!("pas un objet"),
    ];
    for payload in &invalid {
        assert!(
            matches!(
                t.validate(payload, &ctx(&r, &store)),
                Err(EventError::InvalidPayload(_))
            ),
            "{payload}"
        );
        assert!(t.apply(payload, &ctx(&r, &store)).is_err(), "{payload}");
    }
    // La cible n'est contrôlée qu'à l'application : elle peut apparaître par un événement antérieur du journal.
    let later = json!({ "object": 12345, "state": state_json() });
    t.validate(&later, &ctx(&r, &store)).unwrap();
    let remove = r.events.get(&kind("remove-body")).unwrap();
    remove
        .validate(&json!({ "object": 12345 }), &ctx(&r, &store))
        .unwrap();
    assert!(
        remove
            .validate(&json!({ "object": 1, "x": 2 }), &ctx(&r, &store))
            .is_err()
    );
}

#[test]
fn apply_is_pure() {
    let r = builtin().unwrap();
    let store = world(&r);
    let payload = json!({
        "object": TEST_MASS.0,
        "state": state_json(),
        "properties": [{ "key": "mass", "value_si": 2.0e12, "unit": "Kg" }],
    });
    let t = r.events.get(&kind("modify-body")).unwrap();
    let a = t.apply(&payload, &ctx(&r, &store)).unwrap();
    let b = t.apply(&payload, &ctx(&r, &store)).unwrap();
    assert_eq!(a, b);
    // Le magasin du contexte n'a pas bougé.
    assert_eq!(
        store.get(TEST_MASS).unwrap().properties[&PropertyKey::new("mass")].value_si,
        5.0e11
    );
}

#[test]
fn remove_body_emits_remove_object() {
    let r = builtin().unwrap();
    let store = world(&r);
    let t = r.events.get(&kind("remove-body")).unwrap();
    let outcome = t
        .apply(&json!({ "object": TEST_MASS.0 }), &ctx(&r, &store))
        .unwrap();
    assert_eq!(
        outcome.changes,
        vec![Change::RemoveObject { id: TEST_MASS }]
    );
}

#[test]
fn migrate_accepts_only_the_current_version() {
    let r = builtin().unwrap();
    for k in ["modify-body", "remove-body"] {
        let t = r.events.get(&kind(k)).unwrap();
        assert_eq!(t.schema_version(), 1);
        let payload = json!({ "object": 1 });
        assert_eq!(t.migrate(1, payload.clone()).unwrap(), payload);
        assert!(matches!(
            t.migrate(0, payload),
            Err(EventError::UnsupportedVersion { version: 0, .. })
        ));
    }
}

#[test]
fn physical_bounds_are_refused_at_submit_and_accepted_inside() {
    let r = builtin().unwrap();
    let store = world(&r);
    let t = r.events.get(&kind("modify-body")).unwrap();
    let state = |p: [f64; 3], v: [f64; 3]| json!({ "object": TEST_MASS.0, "state": { "position_m": p, "velocity_m_per_s": v } });
    let prop = |key: &str, value: f64, unit: &str| json!({ "object": TEST_MASS.0, "properties": [{ "key": key, "value_si": value, "unit": unit }] });
    let c = 299_792_458.0;
    let refused = [
        ("position 1e300", state([1.0e300, 0.0, 0.0], [0.0; 3])),
        ("position 1e16", state([1.0e16, 0.0, 0.0], [0.0; 3])),
        (
            "vitesse 0,1 c",
            state([1.0e11, 0.0, 0.0], [0.1 * c, 0.0, 0.0]),
        ),
        ("masse 0", prop("mass", 0.0, "Kg")),
        ("masse négative", prop("mass", -1.0, "Kg")),
        ("masse 1e34", prop("mass", 1.0e34, "Kg")),
        ("rayon 0", prop("radius", 0.0, "M")),
        ("rayon 1e13", prop("radius", 1.0e13, "M")),
        ("gm négatif", prop("gm", -1.0, "M3PerS2")),
        // Grandeur NOUVELLE avec la mauvaise unité (le cas qui passait sans contrôle).
        ("rayon en kg", prop("radius", 100.0, "Kg")),
        ("clé réservée", prop("state", 1.0, "Dimensionless")),
        ("clé hors liste", prop("albedo", 0.3, "Dimensionless")),
    ];
    for (name, payload) in refused {
        assert!(
            t.validate(&payload, &ctx(&r, &store)).is_err(),
            "{name} : validate"
        );
        assert!(
            t.apply(&payload, &ctx(&r, &store)).is_err(),
            "{name} : apply"
        );
    }
    // Masse au-dessus de 1e16 kg : acceptée (aucune gravité, D55), sous la borne de 1e33 kg.
    for ok in [
        prop("mass", 1.0e20, "Kg"),
        prop("mass", 1.0e33, "Kg"),
        prop("radius", 1.0e12, "M"),
        prop("gm", 0.0, "M3PerS2"),
        state([1.0e15, 0.0, 0.0], [0.0, 0.09 * c, 0.0]),
    ] {
        t.validate(&ok, &ctx(&r, &store)).unwrap();
        t.apply(&ok, &ctx(&r, &store)).unwrap();
    }
    assert!(matches!(
        t.validate(&prop("mass", f64::MAX, "Kg"), &ctx(&r, &store)),
        Err(EventError::OutOfBounds { .. })
    ));
}
