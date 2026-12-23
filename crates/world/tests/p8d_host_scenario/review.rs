//! Revue du lot P8 (M1, m1, d9) : tests de l'hôte et de `from_scenario` ; aides de `p8d_host_scenario.rs` (module parent).
//!
//! | Test | Critère |
//! |---|---|
//! | `extreme_identifiers_are_refused_by_the_host_and_the_world_is_intact` | M1 : `seq`, `EventId`, `ObjectId` créé hors borne : refus, monde intact |
//! | `a_file_at_the_identifier_limit_survives_an_impact_and_further_submissions` | M1 : fichier à la borne, impact, saisie ensuite refusée (`scenario-limit-exceeded`), jamais `Fatal` |
//! | `from_scenario_and_with_event_log_refuse_extreme_identifiers` | M1 : défense en profondeur (les deux sont publics) |
//! | `from_scenario_refuses_an_event_type_missing_from_the_registries` | d9 : type inconnu refusé sans dépendre de `parse` |
//! | `an_interrupted_import_announces_no_skipped_event` | m1 : aucun `EventSkipped` d'un monde jamais installé |
//! | `a_completed_import_announces_skipped_events_before_imported` | m1 : les `EventSkipped` du rejeu précèdent `Imported` |
//! | `imported_survives_a_flood_of_skipped_events` | audit 2026-12-08 (2) : 300 événements ignorés n'évincent pas `Imported` de la file de notices |

use super::*;

/// Le fichier de la démo (un `spawn-body` visé, objet créé 2^32) exporté à `t0` : rien à rejouer à l'import.
fn demo_scenario() -> Scenario {
    let mut w = Env::load().world(2);
    submit_all_at_t0(&mut w, &load_script(&demo_path()));
    w.to_scenario(&meta(t0())).expect("export")
}

/// Le fichier de la démo dont l'événement 0 est modifié comme document JSON (corruptions que le type interdit).
fn demo_edited(name: &str, edit: impl FnOnce(&mut Value)) -> TempFile {
    edited(&demo_scenario(), name, |d| edit(&mut d["events"][0]))
}

type JsonEdit = Box<dyn FnOnce(&mut Value)>;

#[test]
fn extreme_identifiers_are_refused_by_the_host_and_the_world_is_intact() {
    let host = start_with_one_event(None);
    let before = snapshot(&host);
    let max = MAX_USER_IDENTIFIER;
    let cases: [(&str, &str, JsonEdit); 4] = [
        (
            "event-seq",
            "m1-seq",
            Box::new(|e| e["seq"] = json!(1_u64 << 63)),
        ),
        ("event-id", "m1-id", Box::new(|e| e["id"] = json!(u64::MAX))),
        (
            "object-id",
            "m1-object",
            Box::new(|e| e["payload"]["object"] = json!(u64::MAX)),
        ),
        (
            "event-seq",
            "m1-bound",
            Box::new(move |e| e["seq"] = json!(max)),
        ),
    ];
    for (what, name, edit) in cases {
        let refusal = (
            name,
            demo_edited(name, edit),
            "scenario-limit-exceeded",
            Some(("what", what)),
        );
        assert_refused(&host, &refusal, &before);
    }
    host.stop().unwrap();
}

fn is_fatal(n: &HostNotice) -> bool {
    matches!(n, HostNotice::Fatal { .. })
}

#[test]
fn a_file_at_the_identifier_limit_survives_an_impact_and_further_submissions() {
    let last = MAX_USER_IDENTIFIER - 1;
    let file = demo_edited("m1-limit", |e| {
        e["id"] = json!(last);
        e["seq"] = json!(last);
        e["payload"]["object"] = json!(last);
    });
    let host = start();
    let mut seen = import_and_wait(&host, &file.0);
    assert!(rejection(&seen).is_none(), "{seen:?}");
    assert!(is_imported_in(&seen), "{seen:?}");
    // Le météore apparaît à T0 + 10 j, l'impact a lieu à T0 + 20 j : on dépasse l'impact.
    host.send(HostCommand::SetWarp(1.0e6)).unwrap();
    host.send(HostCommand::Pause(false)).unwrap();
    let begun = Instant::now();
    while host.time_tdb_s() < t0() + 25.0 * DAY_S {
        assert!(begun.elapsed() < TIMEOUT, "le monde n'avance pas");
        seen.extend(host.notices());
        std::thread::sleep(Duration::from_millis(5));
    }
    host.send(HostCommand::Pause(true)).unwrap();
    settle(&host);
    seen.extend(host.notices());
    assert!(!seen.iter().any(is_fatal), "{seen:?}");
    assert!(sim_count(&host.event_log()) >= 1, "impact attendu");
    // Les compteurs sont à 2^62 (identifiant importé à 2^62 - 1) : une saisie après l'impact est refusée proprement
    // (`LimitExceeded`, notice `Rejected`), jamais `Fatal`, et le journal de l'utilisateur ne change pas.
    let script = load_script(&ca23_path());
    host.send(HostCommand::Submit {
        kind: kind(&script[0].kind),
        epoch_tdb_s: host.time_tdb_s() + 5.0 * DAY_S,
        payload: script[0].payload.clone(),
    })
    .unwrap();
    let begun = Instant::now();
    let mut refused = None;
    while refused.is_none() {
        assert!(
            begun.elapsed() < TIMEOUT,
            "aucune réponse à la saisie : {seen:?}"
        );
        seen.extend(host.notices());
        refused = rejection(&seen);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(
        refused.map(|r| r.0).as_deref(),
        Some("scenario-limit-exceeded"),
        "{seen:?}"
    );
    assert!(!seen.iter().any(is_fatal), "{seen:?}");
    assert_eq!(user_of(&host.event_log()).len(), 1, "journal inchangé");
    host.stop().unwrap();
}

/// La borne des fichiers reste sous la bande des `seq` de simulation (ADR-0023).
const _: () = assert!(MAX_USER_IDENTIFIER <= pandora_world::SIMULATION_SEQ_BASE);

type Imported = Result<(World, Vec<ImportWarning>), WorldError>;

fn try_import(env: &Env, s: &Scenario) -> Imported {
    let build: SolarBuild<'_> = env.build(2, pandora_world::snapshots::SnapshotPolicy::default());
    World::from_scenario(registries(), &build, s, &mut |_| {})
}

fn limit_exceeded(e: Imported, what: &str) {
    match e {
        Err(WorldError::Scenario(ImportError::LimitExceeded { what: w, .. })) => {
            assert_eq!(w, what);
        }
        other => panic!(
            "LimitExceeded({what}) attendu : {:?}",
            other.map(|(_, w)| w)
        ),
    }
}

type EnvelopeEdit = fn(&mut EventEnvelope);

#[test]
fn from_scenario_and_with_event_log_refuse_extreme_identifiers() {
    let env = Env::load();
    let good = demo_scenario();
    assert!(try_import(&env, &good).is_ok());
    let edits: [(&str, EnvelopeEdit); 3] = [
        ("event-seq", |e| e.seq = 1 << 63),
        ("event-id", |e| e.id = pandora_model::EventId(u64::MAX)),
        ("object-id", |e| e.payload["object"] = json!(u64::MAX)),
    ];
    for (what, edit) in edits {
        let mut s = good.clone();
        edit(&mut s.events[0]);
        limit_exceeded(try_import(&env, &s), what);
        // `with_event_log` est public : même refus sur un monde neuf, sans passer par `from_scenario`.
        let log = EventLog::from_envelopes(s.events.clone()).expect("journal");
        let world = env.world(2).with_event_log(log);
        limit_exceeded(world.map(|w| (w, Vec::new())), what);
    }
}

#[test]
fn from_scenario_refuses_an_event_type_missing_from_the_registries() {
    let env = Env::load();
    let mut s = demo_scenario();
    s.events[0].kind = kind("no-such-type");
    match try_import(&env, &s) {
        Err(WorldError::Event(EventError::UnknownKind(k))) => assert_eq!(k.0, "no-such-type"),
        other => panic!("UnknownKind attendu : {:?}", other.map(|(_, w)| w)),
    }
}

/// Fichier dont un événement porte sur un objet inconnu : il est ignoré (`Skipped`) à son époque, T0 + 1 j, dès la
/// première tranche du rejeu. La date enregistrée est `present_tdb_s`.
fn file_with_a_skipped_event(present_tdb_s: f64, name: &str) -> TempFile {
    file_with_skipped_events(1, present_tdb_s, name)
}

/// Comme `file_with_a_skipped_event`, avec `count` événements ignorés.
fn file_with_skipped_events(count: usize, present_tdb_s: f64, name: &str) -> TempFile {
    let mut w = Env::load().world(2);
    for _ in 0..count {
        w.submit(
            kind("modify-body"),
            t0() + DAY_S,
            json!({
                "object": 987_654_321_u64,
                "state": {
                    "position_m": [2.0e11, 1.0e11, 6.0e10],
                    "velocity_m_per_s": [-5.0e3, 2.5e4, 1.0e3],
                },
            }),
        )
        .expect("saisie");
    }
    let mut m = meta(present_tdb_s);
    m.settings.paused = true;
    write(&w.to_scenario(&m).unwrap(), name)
}

#[test]
fn a_completed_import_announces_skipped_events_before_imported() {
    let file = file_with_a_skipped_event(t0() + 3.0 * DAY_S, "m1-completed");
    let host = start();
    let seen = import_and_wait(&host, &file.0);
    let position = |pred: &dyn Fn(&HostNotice) -> bool| seen.iter().position(pred);
    let imported = position(&is_imported).unwrap_or_else(|| panic!("{seen:?}"));
    let skipped = position(&|n| matches!(n, HostNotice::EventSkipped { .. }))
        .unwrap_or_else(|| panic!("{seen:?}"));
    assert!(skipped < imported, "{seen:?}");
    host.stop().unwrap();
}

/// Audit 2026-12-08 (2) : `Imported` ferme le flux de fichier ; 300 `EventSkipped` poussés après lui l'évinçaient de la
/// file bornée à 256 notices. Poussés avant, ils ne l'évincent pas : `Imported` suit tous les `EventSkipped` rendus.
#[test]
fn imported_survives_a_flood_of_skipped_events() {
    let file = file_with_skipped_events(300, t0() + 3.0 * DAY_S, "audit-flood");
    let host = start();
    let seen = import_and_wait(&host, &file.0);
    let imported = seen
        .iter()
        .position(is_imported)
        .unwrap_or_else(|| panic!("Imported évincée : {} notices", seen.len()));
    let last_skipped = seen
        .iter()
        .rposition(|n| matches!(n, HostNotice::EventSkipped { .. }));
    assert!(last_skipped.is_some_and(|i| i < imported), "{seen:?}");
    host.stop().unwrap();
}

#[test]
fn an_interrupted_import_announces_no_skipped_event() {
    let file = file_with_a_skipped_event(years(45.0), "m1-skipped");
    let mut host = start();
    host.send(HostCommand::Import(file.0.clone())).unwrap();
    let mut seen = Vec::new();
    wait_for(
        &host,
        &mut seen,
        &|n| matches!(n, HostNotice::Progress { replay_fraction } if *replay_fraction > 0.5 && *replay_fraction < 1.0),
    );
    host.shutdown().unwrap();
    seen.extend(host.notices());
    assert!(!seen.iter().any(is_imported), "{seen:?}");
    assert_eq!(
        rejection(&seen).map(|r| r.0).as_deref(),
        Some("world-replay-stopped"),
        "{seen:?}"
    );
    assert!(
        !seen
            .iter()
            .any(|n| matches!(n, HostNotice::EventSkipped { .. })),
        "notice d'un monde jamais installé : {seen:?}"
    );
}
