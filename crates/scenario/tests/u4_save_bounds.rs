//! Revue U4, point 3 : bornes du journal d'une partie et contrôle en temps linéaire (ADR-0014 `MAX_EVENTS`, ADR-0027
//! point 7).
//!
//! Avant : `MAX_EVENTS` n'était pas appliqué à l'en-tête d'une partie, `statuses`, `creations` et `store` n'avaient
//! aucune borne, et chaque statut ou création cherchait son événement par un parcours linéaire du journal (quadratique).
//! Un en-tête de 16 Mo pouvait porter plus de 100 000 événements traités.
//!
//! | Test | Critère |
//! |---|---|
//! | `a_journal_over_the_bound_is_refused_without_a_quadratic_scan` | 60 000 événements, tous traités, un statut chacun, lus par `parse_save` : refus `save-invalid` en moins de 2 s (le parcours quadratique prenait plusieurs secondes) |
//! | `the_bound_itself_is_accepted_and_round_trips` | `MAX_EVENTS` événements traités et leurs statuts : écrits, relus, mêmes octets |
//! | `one_event_over_the_bound_is_refused_on_write_and_on_read` | `MAX_EVENTS + 1` : refus à l'écriture (`to_bytes`) et à la lecture |
//! | `statuses_creations_and_store_are_bounded` | plus de `MAX_EVENTS` statuts, plus de `MAX_SAVE_OBJECTS` créations ou objets : refus nommant la liste |

use std::time::{Duration, Instant};

use pandora_coords::UniversePos;
use pandora_coords::glam::DVec3;
use pandora_events::{EventEnvelope, EventKind, EventOrigin};
use pandora_model::{
    CategoryId, EventId, Fidelity, Object, ObjectId, PropertyKey, Provenance, Quantity, Region,
    RegionId, SourceId, Unit,
};
use pandora_scenario::save::{
    MAX_SAVE_EVENTS, MAX_SAVE_OBJECTS, SAVE_FORMAT_ID, SAVE_VERSION, SaveCreation, SaveError,
    SaveEventKey, SaveEventStatus, SaveFile, SaveHeader, SaveOrigin, SaveSection, SaveStatus,
    parse_save, to_bytes,
};
use pandora_scenario::{MAX_EVENTS, Settings};

const SECTION: [u8; 8] = [7; 8];

fn region() -> Region {
    Region {
        id: RegionId(0),
        name: "region-0".into(),
        origin: UniversePos {
            cell: [0; 3],
            offset_m: DVec3::ZERO,
        },
        fidelity: Fidelity::NBody,
        primary: None,
    }
}

fn object(id: u64) -> Object {
    let real = Provenance::Real {
        source: SourceId(1),
    };
    Object {
        id: ObjectId(id),
        category: CategoryId::new("star"),
        name: String::new(),
        horizons_id: None,
        region: RegionId(0),
        provenance: real.clone(),
        state_provenance: real.clone(),
        properties: [(
            PropertyKey::new("gm"),
            Quantity {
                value_si: 1.0,
                unit: Unit::M3PerS2,
                provenance: real,
            },
        )]
        .into_iter()
        .collect(),
    }
}

fn event(i: u64) -> EventEnvelope {
    EventEnvelope {
        id: EventId(i),
        seq: i,
        epoch_tdb_s: i as f64,
        kind: EventKind("k".into()),
        schema_version: 1,
        origin: EventOrigin::User,
        payload: serde_json::Value::Null,
    }
}

/// Une partie valide à `n_events` événements de l'utilisateur, tous traités (curseur sur le dernier), un statut
/// `Applied` chacun, un seul objet.
fn file_with_events(n_events: u64) -> SaveFile {
    let header = SaveHeader {
        format: SAVE_FORMAT_ID.to_owned(),
        version: SAVE_VERSION,
        app_version: "0.0.0".into(),
        build_id: String::new(),
        present_tdb_s: n_events as f64 + 10.0,
        origin: SaveOrigin {
            t0_tdb_s: 0.0,
            regions: vec![region()],
        },
        data_digests: Vec::new(),
        test_mass_set: None,
        settings: Settings {
            solar_1pn: true,
            warp_s_per_s: 1.0,
            paused: true,
        },
        view: None,
        grid_epoch_tdb_s: 0.0,
        applied: (n_events > 0).then(|| SaveEventKey {
            epoch_tdb_s: (n_events - 1) as f64,
            seq: n_events - 1,
        }),
        next_event_id: n_events,
        next_seq: n_events,
        next_runtime_object_id: 1,
        next_simulation_seq: 0,
        next_region_id: None,
        regions: vec![region()],
        locals: vec![vec![ObjectId(0)]],
        store: vec![object(0)],
        events: (0..n_events).map(event).collect(),
        statuses: (0..n_events)
            .map(|i| SaveEventStatus {
                event: EventId(i),
                status: SaveStatus::Applied,
            })
            .collect(),
        creations: Vec::new(),
        sections: vec![SaveSection::describe(RegionId(0), "nbody", 1, &SECTION)],
    };
    SaveFile {
        header,
        sections: vec![SECTION.to_vec()],
    }
}

/// Fichier assemblé à part, sans aucun contrôle (le test lit ce que `to_bytes` refuserait d'écrire).
fn raw_bytes(file: &SaveFile) -> Vec<u8> {
    let json = serde_json::to_vec(&file.header).expect("json");
    let mut out = b"PNDRSAVE".to_vec();
    out.extend_from_slice(&SAVE_VERSION.to_le_bytes());
    out.extend_from_slice(&(json.len() as u32).to_le_bytes());
    out.extend_from_slice(&json);
    out.extend_from_slice(&SECTION);
    out
}

fn invalid_detail(r: Result<impl Sized, SaveError>) -> String {
    match r {
        Err(SaveError::Invalid(detail)) => detail,
        Err(other) => panic!("save-invalid attendu : {other:?}"),
        Ok(_) => panic!("refus attendu"),
    }
}

#[test]
fn a_journal_over_the_bound_is_refused_without_a_quadratic_scan() {
    let file = file_with_events(60_000);
    let bytes = raw_bytes(&file);
    assert!(
        (bytes.len() as u64) < pandora_scenario::save::MAX_SAVE_HEADER_BYTES,
        "l'en-tête tient sous 16 Mo : le refus vient de la borne du journal ({} octets)",
        bytes.len()
    );
    let begun = Instant::now();
    let detail = invalid_detail(parse_save(&bytes));
    let took = begun.elapsed();
    println!("60 000 événements : refus en {took:?} ({detail})");
    assert!(detail.contains("events"), "{detail}");
    assert!(took < Duration::from_secs(2), "{took:?}");
}

#[test]
fn the_bound_itself_is_accepted_and_round_trips() {
    let file = file_with_events(MAX_EVENTS as u64);
    let bytes = to_bytes(&file).expect("MAX_EVENTS événements");
    let begun = Instant::now();
    let read = parse_save(&bytes).expect("relecture");
    assert!(
        begun.elapsed() < Duration::from_secs(2),
        "{:?}",
        begun.elapsed()
    );
    assert_eq!(to_bytes(&read).expect("réécriture"), bytes);
}

#[test]
fn one_event_over_the_bound_is_refused_on_write_and_on_read() {
    let file = file_with_events(MAX_EVENTS as u64 + 1);
    assert!(invalid_detail(to_bytes(&file)).contains("events"));
    assert!(invalid_detail(parse_save(&raw_bytes(&file))).contains("events"));
}

#[test]
fn statuses_creations_and_store_are_bounded() {
    // Plus de statuts que le journal ne peut contenir d'événements.
    let mut file = file_with_events(1);
    file.header.statuses = (0..=MAX_SAVE_EVENTS as u64)
        .map(|i| SaveEventStatus {
            event: EventId(i),
            status: SaveStatus::Applied,
        })
        .collect();
    assert!(invalid_detail(to_bytes(&file)).contains("statuses"));

    // Plus de créations que le magasin ne peut contenir d'objets.
    let mut file = file_with_events(1);
    file.header.creations = (0..=MAX_SAVE_OBJECTS as u64)
        .map(|i| SaveCreation {
            object: ObjectId(i),
            event: EventId(0),
        })
        .collect();
    assert!(invalid_detail(to_bytes(&file)).contains("creations"));

    // Plus d'objets que la borne du magasin.
    let mut file = file_with_events(1);
    file.header.store = (0..=MAX_SAVE_OBJECTS as u64).map(object).collect();
    file.header.locals = vec![(0..=MAX_SAVE_OBJECTS as u64).map(ObjectId).collect()];
    file.header.next_runtime_object_id = MAX_SAVE_OBJECTS as u64 + 1;
    assert!(invalid_detail(to_bytes(&file)).contains("store"));
}

/// Une partie à un événement de l'utilisateur et `n` événements de simulation traités (impacts).
fn file_with_simulation_events(n: u64) -> SaveFile {
    let mut file = file_with_events(1);
    let h = &mut file.header;
    h.events.extend((0..n).map(|i| EventEnvelope {
        id: EventId(1 + i),
        seq: (1 << 63) + i,
        epoch_tdb_s: 1.0 + i as f64,
        origin: EventOrigin::Simulation,
        ..event(0)
    }));
    h.statuses.clear();
    h.next_event_id = 1 + n;
    h.next_simulation_seq = n;
    h.applied = Some(SaveEventKey {
        epoch_tdb_s: n as f64,
        seq: (1 << 63) + n - 1,
    });
    h.present_tdb_s = n as f64 + 10.0;
    file
}

/// Revue U4, Q1 : une partie riche en impacts (plus de `MAX_EVENTS` événements de simulation, un seul de
/// l'utilisateur) s'enregistre et se recharge ; `MAX_EVENTS` ne borne que les événements de l'utilisateur.
#[test]
fn a_game_with_many_simulation_events_saves_and_loads() {
    let n = MAX_EVENTS as u64 + 2_000;
    let file = file_with_simulation_events(n);
    let bytes = to_bytes(&file).expect("12 000 événements de simulation");
    let begun = Instant::now();
    let read = parse_save(&bytes).expect("rechargement");
    assert!(begun.elapsed() < Duration::from_secs(2));
    assert_eq!(read.header.events.len() as u64, n + 1);
    assert_eq!(to_bytes(&read).expect("réécriture"), bytes);
}

/// Au-delà de `MAX_SAVE_EVENTS`, l'écriture rend un refus (`save-invalid`, clé traduite), jamais une panique.
#[test]
fn the_journal_bound_gives_a_translated_refusal_on_write() {
    let file = file_with_simulation_events(MAX_SAVE_EVENTS as u64);
    let err = to_bytes(&file).expect_err("MAX_SAVE_EVENTS + 1 événements");
    assert_eq!(err.message_key(), "save-invalid");
    assert!(invalid_detail(Err::<(), _>(err)).contains("events"));
}

/// Lot 1a d'E1.2 : la valeur d'une entrée `SourceValue` d'une provenance `Derived` est contrôlée comme l'époque d'un
/// `SourceState` : une valeur non finie est refusée à l'écriture (`save-invalid`), jamais écrite.
#[test]
fn a_non_finite_source_value_in_a_provenance_is_refused() {
    use pandora_model::DerivedInput;
    let derived = |value_si: f64| Provenance::Derived {
        model: pandora_model::ModelId("effective-gm".into()),
        inputs: vec![DerivedInput::SourceValue {
            name: "folded:514".into(),
            value_si,
            unit: Unit::M3PerS2,
            source: SourceId(1),
        }],
    };
    let mut file = file_with_events(0);
    file.header.store[0].state_provenance = derived(1.0e8);
    to_bytes(&file).expect("valeur finie acceptée");
    for bad in [f64::NAN, f64::INFINITY] {
        let mut file = file_with_events(0);
        file.header.store[0].state_provenance = derived(bad);
        assert!(
            invalid_detail(to_bytes(&file)).contains("source_value"),
            "{bad}"
        );
        let mut file = file_with_events(0);
        let q = file.header.store[0].properties.values_mut().next().unwrap();
        q.provenance = derived(bad);
        assert!(
            invalid_detail(to_bytes(&file)).contains("source_value"),
            "{bad}"
        );
    }
}

/// Audit 2026-12-08 (3) : un compteur du monde au-delà de sa borne est refusé, à la lecture comme à l'écriture, jamais
/// écrêté. `next_event_id`, `next_seq` et `next_runtime_object_id` : borne inclusive 2^62 (un import à 2^62 - 1 les y
/// porte) ; `next_simulation_seq` : borne exclusive 2^62.
#[test]
fn a_counter_at_its_limit_is_refused() {
    const LIMIT: u64 = 1 << 62;
    type Set = fn(&mut SaveHeader, u64);
    // (nom, écriture, plus grande valeur permise)
    let counters: [(&str, Set, u64); 4] = [
        // Marge des identifiants d'événements de simulation : jusqu'à 2^63 (`SIMULATION_SEQ_BASE`).
        ("next_event_id", |h, v| h.next_event_id = v, 1 << 63),
        ("next_seq", |h, v| h.next_seq = v, LIMIT),
        (
            "next_runtime_object_id",
            |h, v| h.next_runtime_object_id = v,
            LIMIT,
        ),
        (
            "next_simulation_seq",
            |h, v| h.next_simulation_seq = v,
            LIMIT - 1,
        ),
    ];
    for (name, set, last) in counters {
        for ok in [last - 1, last] {
            let mut file = file_with_events(1);
            set(&mut file.header, ok);
            to_bytes(&file).unwrap_or_else(|e| panic!("{name} = {ok} : {e:?}"));
            parse_save(&raw_bytes(&file)).unwrap_or_else(|e| panic!("{name} = {ok} lu : {e:?}"));
        }
        for value in [last + 1, u64::MAX] {
            let mut file = file_with_events(1);
            set(&mut file.header, value);
            let detail = invalid_detail(parse_save(&raw_bytes(&file)));
            assert!(detail.contains(name), "{name} = {value} : {detail}");
            assert!(to_bytes(&file).is_err(), "{name} = {value} écrit");
        }
    }
}
