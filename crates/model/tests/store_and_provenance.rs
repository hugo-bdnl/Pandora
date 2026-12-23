//! Lot P7 : magasin immuable, registre de catégories, provenance (ADR-0011, ADR-0012 ; ENF-24, CA-53 volet noyau).
//! Les catégories de ce fichier sont définies ici, hors du noyau : le noyau n'en connaît aucune (ENF-25).

use std::collections::BTreeMap;
use std::sync::Arc;

use pandora_model::{
    BadgeKind, Category, CategoryId, CategoryRegistry, DerivedInput, DynamicsRole, EventId,
    MessageKey, ModelError, ModelId, Object, ObjectId, ObjectStore, Original, PropertyKey,
    PropertySpec, Provenance, Quantity, QuantityRef, RegionId, RenderHint, Source, SourceId,
    SourceTable, StateVector, Unit,
};

const MASS: &str = "mass";
const RADIUS: &str = "radius";

struct Rock {
    specs: Vec<PropertySpec>,
}

impl Rock {
    fn new() -> Self {
        Self {
            specs: vec![
                PropertySpec {
                    key: PropertyKey::new(MASS),
                    unit: Unit::Kg,
                    required: true,
                    editable: true,
                    min_si: 0.0,
                    max_si: 1.0e60,
                },
                PropertySpec {
                    key: PropertyKey::new(RADIUS),
                    unit: Unit::M,
                    required: false,
                    editable: true,
                    min_si: 0.0,
                    max_si: 1.0e30,
                },
            ],
        }
    }
}

impl Category for Rock {
    fn id(&self) -> CategoryId {
        CategoryId::new("rock")
    }
    fn label(&self) -> MessageKey {
        MessageKey::from_static("category-rock")
    }
    fn properties(&self) -> &[PropertySpec] {
        &self.specs
    }
    fn dynamics_role(&self) -> DynamicsRole {
        DynamicsRole::Massive
    }
    fn render_hint(&self, _object: &Object) -> RenderHint {
        RenderHint::Sphere { texture: None }
    }
}

fn registry() -> CategoryRegistry {
    CategoryRegistry::new()
        .register(Arc::new(Rock::new()))
        .unwrap()
}

fn real(source: u32) -> Provenance {
    Provenance::Real {
        source: SourceId(source),
    }
}

fn quantity(value_si: f64, unit: Unit, provenance: Provenance) -> Quantity {
    Quantity {
        value_si,
        unit,
        provenance,
    }
}

fn rock(id: u64, mass_kg: f64) -> Object {
    let mut properties = BTreeMap::new();
    properties.insert(PropertyKey::new(MASS), quantity(mass_kg, Unit::Kg, real(1)));
    properties.insert(PropertyKey::new(RADIUS), quantity(6.0e6, Unit::M, real(1)));
    Object {
        id: ObjectId(id),
        category: CategoryId::new("rock"),
        name: format!("rock-{id}"),
        horizons_id: None,
        region: RegionId(0),
        provenance: real(1),
        state_provenance: real(2),
        properties,
    }
}

fn sources() -> SourceTable {
    SourceTable::from_sources([
        Source {
            id: SourceId(1),
            citation: "c1".into(),
            url: "u1".into(),
            retrieved_utc: "2026-10-27".into(),
            licence: "l1".into(),
        },
        Source {
            id: SourceId(2),
            citation: "c2".into(),
            url: "u2".into(),
            retrieved_utc: "2026-10-27".into(),
            licence: "l2".into(),
        },
    ])
    .unwrap()
}

// ---------------------------------------------------------------- provenance

#[test]
fn badge_matches_variant() {
    let q = quantity(1.0, Unit::Kg, real(1));
    let cases = [
        (real(1), BadgeKind::Real),
        (
            Provenance::Derived {
                model: ModelId("m".into()),
                inputs: vec![],
            },
            BadgeKind::Derived,
        ),
        (
            Provenance::Generated {
                generator: "g".into(),
                version: 1,
                seed: 7,
            },
            BadgeKind::Generated,
        ),
        (
            Provenance::Created { event: EventId(3) },
            BadgeKind::Created,
        ),
        (
            Provenance::Modified {
                event: EventId(4),
                original: Arc::new(Original::Quantity(q)),
                rule: None,
            },
            BadgeKind::Modified,
        ),
        (
            Provenance::Estimated {
                model: ModelId("m".into()),
            },
            BadgeKind::Estimated,
        ),
        (
            Provenance::Speculative {
                model: ModelId("m".into()),
                reason: MessageKey::from_static("reason"),
            },
            BadgeKind::Speculative,
        ),
    ];
    for (p, badge) in cases {
        assert_eq!(p.badge(), badge);
    }
}

#[test]
fn origin_is_none_without_modification() {
    assert!(real(1).origin().is_none());
    assert!(Provenance::Created { event: EventId(1) }.origin().is_none());
}

#[test]
fn origin_is_the_first_value_of_a_modification_chain() {
    let q0 = quantity(5.97e24, Unit::Kg, real(1));
    let q1 = quantity(
        1.0e25,
        Unit::Kg,
        Provenance::Modified {
            event: EventId(1),
            original: Arc::new(Original::Quantity(q0.clone())),
            rule: None,
        },
    );
    let q2 = quantity(
        2.0e25,
        Unit::Kg,
        Provenance::Modified {
            event: EventId(2),
            original: Arc::new(Original::Quantity(q1)),
            rule: None,
        },
    );
    assert_eq!(q2.provenance.badge(), BadgeKind::Modified);
    assert_eq!(q2.provenance.origin(), Some(&Original::Quantity(q0)));
}

#[test]
fn origin_follows_a_state_chain() {
    let s0 = StateVector {
        position_m: [1.0, 2.0, 3.0],
        velocity_m_per_s: [4.0, 5.0, 6.0],
    };
    let first = Original::State {
        state: s0,
        epoch_tdb_s: 10.0,
        provenance: Box::new(real(2)),
    };
    let p1 = Provenance::Modified {
        event: EventId(1),
        original: Arc::new(first.clone()),
        rule: None,
    };
    let second = Original::State {
        state: StateVector {
            position_m: [9.0; 3],
            velocity_m_per_s: [0.0; 3],
        },
        epoch_tdb_s: 20.0,
        provenance: Box::new(p1),
    };
    let p2 = Provenance::Modified {
        event: EventId(2),
        original: Arc::new(second),
        rule: None,
    };
    assert_eq!(p2.origin(), Some(&first));
}

#[test]
fn completeness_needs_known_sources_and_non_empty_names() {
    let table = sources();
    assert!(real(1).is_complete(&table));
    assert!(!real(99).is_complete(&table));
    assert!(
        !Provenance::Generated {
            generator: String::new(),
            version: 1,
            seed: 0
        }
        .is_complete(&table)
    );
    assert!(
        Provenance::Generated {
            generator: "procgen-test".into(),
            version: 1,
            seed: 0
        }
        .is_complete(&table)
    );
    assert!(
        !Provenance::Derived {
            model: ModelId(String::new()),
            inputs: vec![]
        }
        .is_complete(&table)
    );
    assert!(
        Provenance::Derived {
            model: ModelId("radius-constant-density".into()),
            inputs: vec![DerivedInput::Quantity(QuantityRef {
                object: ObjectId(1),
                key: PropertyKey::new(MASS)
            })],
        }
        .is_complete(&table)
    );
    // Une modification dont la valeur d'origine est incomplète est incomplète.
    let bad = quantity(1.0, Unit::Kg, real(99));
    let modified = Provenance::Modified {
        event: EventId(1),
        original: Arc::new(Original::Quantity(bad)),
        rule: None,
    };
    assert!(!modified.is_complete(&table));
}

fn derived_from_source_state(source: u32, epoch_tdb_s: f64) -> Provenance {
    Provenance::Derived {
        model: ModelId("ias15-nbody".into()),
        inputs: vec![DerivedInput::SourceState {
            object: ObjectId(1),
            epoch_tdb_s,
            source: SourceId(source),
        }],
    }
}

#[test]
fn source_state_input_is_complete_only_with_a_known_source_and_a_finite_epoch() {
    let table = sources();
    assert!(derived_from_source_state(1, 8.0e8).is_complete(&table));
    assert!(!derived_from_source_state(99, 8.0e8).is_complete(&table));
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(
            !derived_from_source_state(1, bad).is_complete(&table),
            "{bad}"
        );
    }
    // Une entrée incomplète parmi des entrées complètes suffit à rendre l'ensemble incomplet.
    let mixed = Provenance::Derived {
        model: ModelId("ias15-nbody".into()),
        inputs: vec![
            DerivedInput::Quantity(QuantityRef {
                object: ObjectId(1),
                key: PropertyKey::new(MASS),
            }),
            DerivedInput::SourceState {
                object: ObjectId(1),
                epoch_tdb_s: f64::NAN,
                source: SourceId(1),
            },
        ],
    };
    assert!(!mixed.is_complete(&table));

    // `provenance_gaps` liste l'état sous la clé `state`, et seulement lui.
    let reg = registry();
    let mut o = rock(3, 1.0e24);
    o.state_provenance = derived_from_source_state(1, 8.0e8);
    let good = ObjectStore::empty().with_object(o.clone(), &reg).unwrap();
    assert!(good.provenance_gaps(&table).is_empty());
    for bad in [
        derived_from_source_state(99, 8.0e8),
        derived_from_source_state(1, f64::NAN),
    ] {
        o.state_provenance = bad;
        let store = ObjectStore::empty().with_object(o.clone(), &reg).unwrap();
        assert_eq!(
            store.provenance_gaps(&table),
            vec![(ObjectId(3), Some(PropertyKey::new("state")))]
        );
    }
}

#[test]
fn the_serialized_provenance_distinguishes_two_epochs() {
    // `pandora-model` n'a pas de dépendance de développement (graphe de `pandora-lab`) : le texte `Debug` des `f64`
    // est exact à l'aller-retour, il sépare donc deux époques comme le ferait la forme sérialisée.
    let text = |p: &Provenance| format!("{p:?}");
    let a = derived_from_source_state(1, 8.0e8);
    let b = derived_from_source_state(1, 8.0e8 + 86_400.0);
    assert_ne!(text(&a), text(&b));
    assert_eq!(text(&a), text(&derived_from_source_state(1, 8.0e8)));
}

// ------------------------------------------------------------------ registre

#[test]
fn registry_refuses_a_duplicate_category() {
    let err = match registry().register(Arc::new(Rock::new())) {
        Err(e) => e,
        Ok(_) => panic!("doublon accepté"),
    };
    assert_eq!(err, ModelError::DuplicateCategory(CategoryId::new("rock")));
}

#[test]
fn registry_finds_registered_categories_only() {
    let reg = registry();
    assert!(reg.get(&CategoryId::new("rock")).is_some());
    assert!(reg.get(&CategoryId::new("galaxy")).is_none());
    assert_eq!(reg.iter().count(), 1);
}

#[test]
fn default_validate_checks_every_property_spec() {
    let reg = registry();
    let cat = reg.get(&CategoryId::new("rock")).unwrap();
    assert_eq!(cat.validate(&rock(1, 1.0e24)), Ok(()));

    let mut o = rock(1, 1.0e24);
    o.properties.remove(&PropertyKey::new(MASS));
    assert_eq!(
        cat.validate(&o),
        Err(ModelError::MissingProperty(PropertyKey::new(MASS)))
    );

    let mut o = rock(1, 1.0e24);
    o.properties.remove(&PropertyKey::new(RADIUS)); // facultative
    assert_eq!(cat.validate(&o), Ok(()));

    for bad in [f64::NAN, f64::INFINITY] {
        assert_eq!(
            cat.validate(&rock(1, bad)),
            Err(ModelError::NonFinite(PropertyKey::new(MASS)))
        );
    }
    assert_eq!(
        cat.validate(&rock(1, -1.0)),
        Err(ModelError::OutOfRange {
            key: PropertyKey::new(MASS),
            value_si: -1.0
        })
    );
    assert_eq!(
        cat.validate(&rock(1, 2.0e60)),
        Err(ModelError::OutOfRange {
            key: PropertyKey::new(MASS),
            value_si: 2.0e60
        })
    );

    let mut o = rock(1, 1.0e24);
    o.properties.get_mut(&PropertyKey::new(MASS)).unwrap().unit = Unit::M;
    assert_eq!(
        cat.validate(&o),
        Err(ModelError::UnitMismatch(PropertyKey::new(MASS)))
    );

    let mut o = rock(1, 1.0e24);
    o.category = CategoryId::new("other");
    assert_eq!(
        cat.validate(&o),
        Err(ModelError::UnknownCategory(CategoryId::new("other")))
    );
}

// -------------------------------------------------------------------- magasin

#[test]
fn store_is_immutable_and_iterates_in_object_id_order() {
    let reg = registry();
    let empty = ObjectStore::empty();
    let s1 = empty.with_object(rock(30, 3.0e24), &reg).unwrap();
    let s2 = s1.with_object(rock(10, 1.0e24), &reg).unwrap();
    let s3 = s2.with_object(rock(20, 2.0e24), &reg).unwrap();
    assert_eq!(empty.iter().count(), 0);
    assert_eq!(s1.iter().count(), 1);
    assert_eq!(s2.iter().map(|o| o.id.0).collect::<Vec<_>>(), [10, 30]);
    assert_eq!(s3.iter().map(|o| o.id.0).collect::<Vec<_>>(), [10, 20, 30]);
    assert!(s3.get(ObjectId(20)).is_some());
    assert!(s2.get(ObjectId(20)).is_none());
}

#[test]
fn store_refuses_duplicates_unknown_categories_and_invalid_objects() {
    let reg = registry();
    let s = ObjectStore::empty()
        .with_object(rock(1, 1.0e24), &reg)
        .unwrap();
    assert_eq!(
        s.with_object(rock(1, 2.0e24), &reg).unwrap_err(),
        ModelError::DuplicateObject(ObjectId(1))
    );
    let mut alien = rock(2, 1.0e24);
    alien.category = CategoryId::new("galaxy");
    assert_eq!(
        s.with_object(alien, &reg).unwrap_err(),
        ModelError::UnknownCategory(CategoryId::new("galaxy"))
    );
    assert_eq!(
        s.with_object(rock(3, f64::NAN), &reg).unwrap_err(),
        ModelError::NonFinite(PropertyKey::new(MASS))
    );
    assert_eq!(s.iter().count(), 1);
}

#[test]
fn bulk_insertion_is_atomic_and_equivalent_to_repeated_insertion() {
    let reg = registry();
    let batch = || (0..100).rev().map(|id| rock(id, 1.0e24));
    let bulk = ObjectStore::empty().with_objects(batch(), &reg).unwrap();
    let one_by_one = batch().fold(ObjectStore::empty(), |s, o| s.with_object(o, &reg).unwrap());
    assert_eq!(
        bulk.iter().cloned().collect::<Vec<_>>(),
        one_by_one.iter().cloned().collect::<Vec<_>>()
    );
    assert_eq!(bulk.next_id(), one_by_one.next_id());
    // Atomique : un objet invalide ou un doublon (y compris dans le lot) n'ajoute rien.
    let mut with_bad = batch().collect::<Vec<_>>();
    with_bad.push(rock(500, f64::NAN));
    assert!(bulk.with_objects(with_bad, &reg).is_err());
    assert_eq!(
        ObjectStore::empty()
            .with_objects([rock(1, 1.0), rock(1, 2.0)], &reg)
            .unwrap_err(),
        ModelError::DuplicateObject(ObjectId(1))
    );
    assert_eq!(bulk.iter().count(), 100);
}

#[test]
fn store_removes_objects_and_never_reuses_an_id() {
    let reg = registry();
    let s = ObjectStore::empty()
        .with_object(rock(0, 1.0e24), &reg)
        .unwrap()
        .with_object(rock(5, 1.0e24), &reg)
        .unwrap();
    assert_eq!(s.next_id(), ObjectId(6));
    let t = s.without(ObjectId(5)).unwrap();
    assert!(t.get(ObjectId(5)).is_none());
    assert_eq!(
        t.next_id(),
        ObjectId(6),
        "un id supprimé n'est pas réutilisé"
    );
    assert_eq!(
        t.without(ObjectId(5)).unwrap_err(),
        ModelError::UnknownObject(ObjectId(5))
    );
    assert!(
        s.get(ObjectId(5)).is_some(),
        "l'ancien magasin est inchangé"
    );
    assert_eq!(
        ObjectStore::empty().with_min_next_id(1 << 32).next_id(),
        ObjectId(1 << 32)
    );
    assert_eq!(
        s.with_min_next_id(2).next_id(),
        ObjectId(6),
        "le minimum ne fait jamais reculer"
    );
}

#[test]
fn with_property_validates_and_keeps_the_previous_store_intact() {
    let reg = registry();
    let s = ObjectStore::empty()
        .with_object(rock(1, 5.97e24), &reg)
        .unwrap();
    let key = PropertyKey::new(MASS);
    let bad = quantity(
        f64::NAN,
        Unit::Kg,
        Provenance::Created { event: EventId(1) },
    );
    assert_eq!(
        s.with_property(ObjectId(1), key.clone(), bad, &reg)
            .unwrap_err(),
        ModelError::NonFinite(key.clone())
    );
    assert_eq!(
        s.with_property(
            ObjectId(9),
            key.clone(),
            quantity(1.0, Unit::Kg, real(1)),
            &reg
        )
        .unwrap_err(),
        ModelError::UnknownObject(ObjectId(9))
    );
    assert_eq!(
        s.get(ObjectId(1)).unwrap().properties[&key].value_si,
        5.97e24
    );
}

#[test]
fn modification_keeps_the_original_and_the_old_store_restores_it() {
    // ENF-24 : provenance et valeur d'origine consultables ; un magasin antérieur les restitue.
    let reg = registry();
    let s0 = ObjectStore::empty()
        .with_object(rock(1, 5.97e24), &reg)
        .unwrap();
    let key = PropertyKey::new(MASS);
    let original = s0.get(ObjectId(1)).unwrap().properties[&key].clone();
    let modified = quantity(
        1.0e25,
        Unit::Kg,
        Provenance::Modified {
            event: EventId(7),
            original: Arc::new(Original::Quantity(original.clone())),
            rule: None,
        },
    );
    let s1 = s0
        .with_property(ObjectId(1), key.clone(), modified, &reg)
        .unwrap();

    let q1 = &s1.get(ObjectId(1)).unwrap().properties[&key];
    assert_eq!(q1.value_si, 1.0e25);
    assert_eq!(q1.provenance.badge(), BadgeKind::Modified);
    assert_eq!(
        q1.provenance.origin(),
        Some(&Original::Quantity(original.clone()))
    );
    // La propriété voisine garde sa provenance.
    assert_eq!(
        s1.get(ObjectId(1)).unwrap().properties[&PropertyKey::new(RADIUS)].provenance,
        real(1)
    );
    // Restauration : le magasin d'avant (copie d'Arc) porte encore la valeur et la provenance d'origine.
    assert_eq!(s0.get(ObjectId(1)).unwrap().properties[&key], original);
    // Annulation = retour à la valeur d'origine : objet égal à l'avant.
    let s2 = s1.with_property(ObjectId(1), key, original, &reg).unwrap();
    assert_eq!(s2.get(ObjectId(1)), s0.get(ObjectId(1)));
}

#[test]
fn state_provenance_is_replaced_without_touching_the_properties() {
    let reg = registry();
    let s0 = ObjectStore::empty()
        .with_object(rock(1, 5.97e24), &reg)
        .unwrap();
    let state = StateVector {
        position_m: [1.0; 3],
        velocity_m_per_s: [2.0; 3],
    };
    let p = Provenance::Modified {
        event: EventId(3),
        original: Arc::new(Original::State {
            state,
            epoch_tdb_s: 5.0,
            provenance: Box::new(real(2)),
        }),
        rule: None,
    };
    let s1 = s0.with_state_provenance(ObjectId(1), p.clone()).unwrap();
    let (a, b) = (s0.get(ObjectId(1)).unwrap(), s1.get(ObjectId(1)).unwrap());
    assert_eq!(b.state_provenance, p);
    assert_eq!(a.properties, b.properties);
    assert_eq!(a.state_provenance, real(2));
    assert_eq!(
        s0.with_state_provenance(ObjectId(2), p).unwrap_err(),
        ModelError::UnknownObject(ObjectId(2))
    );
}

#[test]
fn provenance_gaps_lists_every_object_or_quantity_without_a_usable_provenance() {
    let reg = registry();
    let table = sources();
    let good = ObjectStore::empty()
        .with_object(rock(1, 1.0e24), &reg)
        .unwrap();
    assert!(good.provenance_gaps(&table).is_empty());

    let mut bad = rock(2, 1.0e24);
    bad.provenance = real(99);
    bad.properties
        .get_mut(&PropertyKey::new(RADIUS))
        .unwrap()
        .provenance = real(98);
    bad.state_provenance = Provenance::Generated {
        generator: String::new(),
        version: 0,
        seed: 0,
    };
    let store = good.with_object(bad, &reg).unwrap();
    assert_eq!(
        store.provenance_gaps(&table),
        vec![
            (ObjectId(2), None),
            (ObjectId(2), Some(PropertyKey::new(RADIUS))),
            // État dynamique : repéré par la clé spéciale `state`.
            (ObjectId(2), Some(PropertyKey::new("state"))),
        ]
    );
}

#[test]
fn source_table_refuses_a_duplicate_id_and_lists_in_id_order() {
    let mk = |id| Source {
        id: SourceId(id),
        citation: "c".into(),
        url: "u".into(),
        retrieved_utc: "2026-10-27".into(),
        licence: "l".into(),
    };
    assert_eq!(
        SourceTable::from_sources([mk(1), mk(1)]).unwrap_err(),
        SourceId(1)
    );
    let t = SourceTable::from_sources([mk(3), mk(1), mk(2)]).unwrap();
    assert_eq!(t.iter().map(|s| s.id.0).collect::<Vec<_>>(), [1, 2, 3]);
    assert!(t.get(SourceId(2)).is_some());
    assert!(t.get(SourceId(9)).is_none());
}

#[test]
fn error_messages_have_i18n_keys_and_arguments() {
    let err = ModelError::OutOfRange {
        key: PropertyKey::new(MASS),
        value_si: -1.0,
    };
    assert_eq!(err.message_key(), "model-out-of-range");
    let args = err.message_args();
    assert!(args.contains(&("key".to_string(), "mass".to_string())));
    assert!(args.iter().any(|(k, _)| k == "value"));
    assert_eq!(
        ModelError::UnknownObject(ObjectId(4)).message_key(),
        "model-unknown-object"
    );
}

#[test]
fn the_maximum_object_id_is_refused_because_its_successor_would_be_reused() {
    let reg = registry();
    let key = PropertyKey::new("id");
    let expected = ModelError::OutOfRange {
        key,
        value_si: u64::MAX as f64,
    };
    assert_eq!(
        ObjectStore::empty()
            .with_object(rock(u64::MAX, 1.0), &reg)
            .unwrap_err(),
        expected
    );
    assert_eq!(
        ObjectStore::empty()
            .with_objects([rock(u64::MAX, 1.0)], &reg)
            .unwrap_err(),
        expected
    );
    assert!(
        ObjectStore::empty()
            .with_object(rock(u64::MAX - 1, 1.0), &reg)
            .is_ok()
    );
}

// ------------------------------------------------------------------------------------------------ ADR-0024 (U2p)

fn radius_rule(model: &str) -> Provenance {
    Provenance::Derived {
        model: ModelId(model.into()),
        inputs: vec![DerivedInput::Quantity(QuantityRef {
            object: ObjectId(1),
            key: PropertyKey::new(MASS),
        })],
    }
}

fn modified_with(original: Quantity, rule: Option<Provenance>) -> Provenance {
    Provenance::Modified {
        event: EventId(5),
        original: Arc::new(Original::Quantity(original)),
        rule: rule.map(Box::new),
    }
}

#[test]
fn modified_is_complete_only_if_its_rule_is_complete() {
    let table = sources();
    let original = quantity(6.371e6, Unit::M, real(1));
    // Valeur saisie (`rule` absente) et loi complète : complète.
    assert!(modified_with(original.clone(), None).is_complete(&table));
    assert!(
        modified_with(
            original.clone(),
            Some(radius_rule("radius-constant-density"))
        )
        .is_complete(&table)
    );
    // Loi spéculative complète (modèle et motif nommés) : complète ; motif vide : incomplète.
    let speculative = |reason: &'static str| Provenance::Speculative {
        model: ModelId("stellar-eker-2018".into()),
        reason: MessageKey::from_static(reason),
    };
    assert!(
        modified_with(original.clone(), Some(speculative("provenance-reason-x")))
            .is_complete(&table)
    );
    assert!(!modified_with(original.clone(), Some(speculative(""))).is_complete(&table));
    // Loi incomplète (modèle vide, ou entrée d'état d'une source inconnue) : la modification l'est aussi.
    assert!(!modified_with(original.clone(), Some(radius_rule(""))).is_complete(&table));
    let unknown_source = Provenance::Derived {
        model: ModelId("m".into()),
        inputs: vec![DerivedInput::SourceState {
            object: ObjectId(1),
            epoch_tdb_s: 1.0,
            source: SourceId(99),
        }],
    };
    assert!(!modified_with(original, Some(unknown_source)).is_complete(&table));
    // Original incomplet, loi complète : incomplète (les deux conditions).
    let bad = quantity(1.0, Unit::M, real(99));
    assert!(!modified_with(bad, Some(radius_rule("radius-constant-density"))).is_complete(&table));
}

#[test]
fn the_rule_changes_neither_the_badge_nor_the_origin() {
    let original = quantity(6.371e6, Unit::M, real(1));
    let with_rule = modified_with(
        original.clone(),
        Some(radius_rule("radius-constant-density")),
    );
    let without = modified_with(original.clone(), None);
    assert_eq!(with_rule.badge(), BadgeKind::Modified);
    assert_eq!(with_rule.badge(), without.badge());
    assert_eq!(with_rule.origin(), Some(&Original::Quantity(original)));
    assert_eq!(with_rule.origin(), without.origin());
}

#[test]
fn a_new_modification_keeps_the_first_original_and_flattens_a_nested_chain() {
    let quantity = |value_si: f64, provenance: Provenance| Quantity {
        value_si,
        unit: Unit::M3PerS2,
        provenance,
    };
    let first = Original::Quantity(quantity(1.0, real(1)));
    // Chaîne imbriquée à deux niveaux, comme en enregistrait E1.2.
    let nested = |event: u64, value_si: f64, earlier: Provenance| Provenance::Modified {
        event: EventId(event),
        original: Arc::new(Original::Quantity(quantity(value_si, earlier))),
        rule: None,
    };
    let legacy = nested(2, 2.0, nested(1, 1.0, real(1)));
    assert_eq!(legacy.origin(), Some(&first));
    let next = Provenance::modified(EventId(3), Original::Quantity(quantity(3.0, legacy)), None);
    let Provenance::Modified {
        event, original, ..
    } = &next
    else {
        panic!("modifiée");
    };
    assert_eq!((*event, original.as_ref()), (EventId(3), &first));
    // Une valeur jamais modifiée est elle-même l'original.
    let once = Provenance::modified(EventId(1), first.clone(), Some(Box::new(real(2))));
    assert_eq!(once.origin(), Some(&first));
}
