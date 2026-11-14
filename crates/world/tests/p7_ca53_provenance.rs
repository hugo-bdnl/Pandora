//! Lot P7, CA-53 (volet noyau) : critères d'ENF-24 et d'EF-44. Chaque objet, chaque grandeur et chaque état de la
//! scène de référence porte une provenance consultable (badge) ; la valeur d'origine d'une grandeur modifiée reste
//! consultable avec sa source ; une annulation (retour au magasin antérieur) restaure provenance et valeur d'origine,
//! vérifié par comparaison des valeurs sérialisées (ADR-0012). L'affichage FR/EN des badges est le lot U2 ; le
//! chemin par événement (EF-16 puis EF-15) est le lot P5.

mod support;

use std::sync::Arc;

use pandora_model::{
    BadgeKind, EventId, Fidelity, ModelId, ObjectId, ObjectStore, Original, PropertyKey,
    Provenance, Quantity, Region, RegionId, SourceId, StateVector, Unit,
};
use pandora_world::region::RegionPropagator;
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::world::{RegionSlot, World, WorldConfig};
use support::{DriftNBody, SRC_EPHEMERIS, object, real, registry, sources, state};

const EARTH: ObjectId = ObjectId(1);

/// Scène de référence de test : Soleil, Terre (réels), un corps créé, un débris estimé, une valeur dérivée.
fn reference_world() -> World {
    reference_world_with(None)
}

/// `broken_gm_source` : remplace la source du GM de la Terre (cas négatif : source absente de la table).
fn reference_world_with(broken_gm_source: Option<SourceId>) -> World {
    let reg = registry();
    let mut created = object(10, "planet", "Spawned", 0, 1.0e13, 1.0e5);
    created.provenance = Provenance::Created { event: EventId(1) };
    created.state_provenance = Provenance::Created { event: EventId(1) };
    for q in created.properties.values_mut() {
        q.provenance = Provenance::Created { event: EventId(1) };
    }
    let mut debris = object(11, "planet", "Debris", 0, 1.0e3, 10.0);
    debris.provenance = Provenance::Estimated {
        model: ModelId("impact-debris".into()),
    };
    for q in debris.properties.values_mut() {
        q.provenance = Provenance::Estimated {
            model: ModelId("impact-debris".into()),
        };
    }
    let mut earth = object(1, "planet", "Earth", 0, 3.986_004_418e14, 6.371e6);
    // Rayon dérivé d'une masse et d'une densité : entrées citées.
    earth.properties.insert(
        PropertyKey::new("radius"),
        Quantity {
            value_si: 6.371e6,
            unit: Unit::M,
            provenance: Provenance::Derived {
                model: ModelId("radius-constant-density".into()),
                inputs: vec![pandora_model::DerivedInput::Quantity(
                    pandora_model::QuantityRef {
                        object: EARTH,
                        key: PropertyKey::new("gm"),
                    },
                )],
            },
        },
    );
    if let Some(source) = broken_gm_source {
        earth
            .properties
            .get_mut(&PropertyKey::new("gm"))
            .unwrap()
            .provenance = Provenance::Real { source };
    }
    let store = ObjectStore::empty()
        .with_object(object(0, "star", "Sun", 0, 1.327e20, 6.957e8), &reg)
        .unwrap()
        .with_object(earth, &reg)
        .unwrap()
        .with_object(created, &reg)
        .unwrap()
        .with_object(debris, &reg)
        .unwrap();
    let states = vec![
        state([0.0; 3], [0.0; 3]),
        state([1.496e11, 0.0, 0.0], [0.0, 2.978e4, 0.0]),
        state([2.0e11, 0.0, 0.0], [0.0, 2.0e4, 0.0]),
        state([1.0e11, 1.0e9, 0.0], [0.0, 3.0e4, 0.0]),
    ];
    let slot = RegionSlot {
        region: Region {
            id: RegionId(0),
            name: "solar-system".into(),
            origin: pandora_model::galactic::solar_system_origin(),
            fidelity: Fidelity::NBody,
            primary: Some(ObjectId(0)),
        },
        propagator: Box::new(DriftNBody::new(0.0, states)) as Box<dyn RegionPropagator>,
        locals: vec![ObjectId(0), EARTH, ObjectId(10), ObjectId(11)],
    };
    World::from_parts(
        reg,
        store,
        vec![slot],
        0.0,
        WorldConfig {
            snapshot_policy: SnapshotPolicy::default(),
            threads: 1,
        },
    )
    .unwrap()
}

/// Valeurs du panneau d'un objet (EF-10), chaque ligne dérivée de la valeur réelle du magasin : le badge n'est rendu
/// que si la provenance de la `Quantity` (ou de l'état renvoyé par le monde) est complète ; sinon `None`.
fn panel(world: &World, id: ObjectId) -> Vec<(String, Option<BadgeKind>)> {
    let table = sources();
    let object = world.objects().get(id).unwrap();
    let mut rows: Vec<(String, Option<BadgeKind>)> = object
        .properties
        .iter()
        .map(|(key, q)| {
            let badge = q
                .provenance
                .is_complete(&table)
                .then(|| q.provenance.badge());
            (key.0.clone(), badge)
        })
        .collect();
    let selected = world.state_of(id).unwrap();
    let anchor = selected
        .provenance
        .is_complete(&table)
        .then(|| selected.provenance.badge());
    rows.push(("state-anchor".into(), anchor));
    // L'état courant est calculé par le modèle de la région : badge « dérivé » si le modèle est nommé.
    let now = (!selected.model.0.is_empty()).then(|| {
        Provenance::Derived {
            model: selected.model,
            inputs: Vec::new(),
        }
        .badge()
    });
    rows.push(("state-now".into(), now));
    rows
}

#[test]
fn a_value_without_a_complete_provenance_turns_the_check_red() {
    // Cas négatif : source du GM de la Terre absente de la table -> `provenance_gaps` non vide, ligne sans badge.
    let world = reference_world_with(Some(SourceId(99)));
    let gaps = world.objects().provenance_gaps(&sources());
    assert_eq!(gaps, vec![(EARTH, Some(PropertyKey::new("gm")))]);
    let rows = panel(&world, EARTH);
    assert!(
        rows.iter()
            .any(|(name, badge)| name == "gm" && badge.is_none())
    );
    assert_eq!(rows.iter().filter(|(_, b)| b.is_none()).count(), 1);
}

#[test]
fn every_object_quantity_and_state_of_the_reference_scene_has_a_usable_provenance() {
    let world = reference_world();
    assert!(world.objects().provenance_gaps(&sources()).is_empty());
    let mut rows = 0;
    for o in world.objects().iter() {
        for (name, badge) in panel(&world, o.id) {
            assert!(badge.is_some(), "objet {} : `{name}` sans badge", o.id.0);
            rows += 1;
        }
    }
    // 4 objets x (2 grandeurs + 2 états).
    assert_eq!(rows, 16);
}

#[test]
fn the_panel_shows_the_expected_badge_for_each_kind_of_value() {
    let world = reference_world();
    let badges = |id| -> Vec<BadgeKind> {
        panel(&world, id)
            .into_iter()
            .filter_map(|(_, b)| b)
            .collect()
    };
    // Terre : gm réel, rayon dérivé, état à l'ancre réel, état courant dérivé.
    assert_eq!(
        badges(EARTH),
        [
            BadgeKind::Real,
            BadgeKind::Derived,
            BadgeKind::Real,
            BadgeKind::Derived
        ]
    );
    // Corps apparu : créé ; débris : estimé.
    assert!(
        badges(ObjectId(10))[..3]
            .iter()
            .all(|b| *b == BadgeKind::Created)
    );
    assert!(
        badges(ObjectId(11))[..2]
            .iter()
            .all(|b| *b == BadgeKind::Estimated)
    );
}

#[test]
fn the_source_of_a_real_value_is_consultable() {
    let world = reference_world();
    let table = sources();
    let gm = &world.objects().get(EARTH).unwrap().properties[&PropertyKey::new("gm")];
    let Provenance::Real { source } = gm.provenance else {
        panic!("GM de la Terre : provenance réelle attendue")
    };
    let record = table.get(source).expect("source consultable");
    assert!(!record.citation.is_empty() && !record.url.is_empty() && !record.licence.is_empty());
}

#[test]
fn modification_then_undo_restores_provenance_and_original_value() {
    let world = reference_world();
    let reg = registry();
    let table = sources();
    let before = world.objects().clone();
    let serialized = |store: &ObjectStore| -> Vec<String> {
        store
            .iter()
            .map(|o| serde_json::to_string(o).unwrap())
            .collect()
    };
    let key = PropertyKey::new("gm");

    // EF-16 sur la masse (ici GM) de la Terre, puis sur son état.
    let original = before.get(EARTH).unwrap().properties[&key].clone();
    let modified = Quantity {
        value_si: original.value_si * 2.0,
        unit: Unit::M3PerS2,
        provenance: Provenance::Modified {
            event: EventId(7),
            original: Arc::new(Original::Quantity(original.clone())),
            rule: None,
        },
    };
    let after_mass = before
        .with_property(EARTH, key.clone(), modified, &reg)
        .unwrap();
    let old_state = StateVector {
        position_m: [1.496e11, 0.0, 0.0],
        velocity_m_per_s: [0.0, 2.978e4, 0.0],
    };
    let after_state = after_mass
        .with_state_provenance(
            EARTH,
            Provenance::Modified {
                event: EventId(8),
                original: Arc::new(Original::State {
                    state: old_state,
                    epoch_tdb_s: 0.0,
                    provenance: Box::new(Provenance::Real {
                        source: SRC_EPHEMERIS,
                    }),
                }),
                rule: None,
            },
        )
        .unwrap();

    // Après modification : badge « modifié », valeur et source d'origine consultables.
    let q = &after_state.get(EARTH).unwrap().properties[&key];
    assert_eq!(q.provenance.badge(), BadgeKind::Modified);
    let Some(Original::Quantity(first)) = q.provenance.origin() else {
        panic!("valeur d'origine absente")
    };
    assert_eq!(first.value_si, original.value_si);
    let Provenance::Real { source } = first.provenance else {
        panic!("source d'origine absente")
    };
    assert!(
        table.get(source).is_some(),
        "la source de la valeur d'origine reste consultable"
    );
    let st = &after_state.get(EARTH).unwrap().state_provenance;
    assert_eq!(st.badge(), BadgeKind::Modified);
    assert!(
        matches!(st.origin(), Some(Original::State { state, epoch_tdb_s, .. }) if *state == old_state && *epoch_tdb_s == 0.0)
    );
    assert!(
        after_state.provenance_gaps(&table).is_empty(),
        "une provenance modifiée reste complète"
    );
    assert_ne!(serialized(&after_state), serialized(&before));

    // Annulation (EF-15) : le magasin d'avant restitue exactement les valeurs sérialisées.
    assert_eq!(serialized(&before), serialized(world.objects()));
    let undone_by_value = after_state
        .with_property(EARTH, key.clone(), original, &reg)
        .unwrap()
        .with_state_provenance(
            EARTH,
            Provenance::Real {
                source: SRC_EPHEMERIS,
            },
        )
        .unwrap();
    assert_eq!(serialized(&undone_by_value), serialized(&before));
    // Le monde, lui, n'a jamais été modifié : provenance et valeur d'origine toujours en place.
    assert_eq!(
        world.objects().get(EARTH).unwrap().properties[&key].provenance,
        real(SRC_EPHEMERIS)
    );
}

#[test]
fn a_rule_round_trips_and_an_absent_rule_is_not_serialized() {
    // ADR-0024 : une valeur saisie garde ses octets d'avant l'ADR (CA-53 compare des provenances sérialisées).
    let original = Quantity {
        value_si: 6.371e6,
        unit: Unit::M,
        provenance: real(SRC_EPHEMERIS),
    };
    let modified = |rule: Option<Box<Provenance>>| Provenance::Modified {
        event: EventId(7),
        original: Arc::new(Original::Quantity(original.clone())),
        rule,
    };
    let typed = modified(None);
    let json = serde_json::to_string(&typed).unwrap();
    assert!(!json.contains("rule"), "{json}");
    assert_eq!(serde_json::from_str::<Provenance>(&json).unwrap(), typed);
    let law = modified(Some(Box::new(Provenance::Estimated {
        model: ModelId("radius-constant-density".into()),
    })));
    let json = serde_json::to_string(&law).unwrap();
    assert!(json.contains("rule"), "{json}");
    assert_eq!(serde_json::from_str::<Provenance>(&json).unwrap(), law);
}
