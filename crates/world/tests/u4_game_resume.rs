//! Lot U4j (ADR-0027, A-38 à A-40, A-43) : partie instantanée du monde.
//!
//! | Test | Critère du plan |
//! |---|---|
//! | `j1_resume_is_bit_identical_for_any_thread_count` | reprise D7 bit-identique, 1, 2 et 5 fils |
//! | `j2_save_load_save_is_idempotent` | partie -> monde -> partie : mêmes octets |
//! | `j3_historical_events_are_visible_but_not_cancellable` | `history_until`, `world-event-historical` |
//! | `j3b_an_event_applied_exactly_at_the_saved_date_is_historical` | EF-31b, D82 (U4c(7)) : borne d'historique incluse |
//! | `j4_saving_never_touches_the_live_world` | `game_source` et `into_world` en lecture seule |
//! | `j5_game_source_of_an_earlier_date_resumes_after_advance` | capture antérieure avancée = capture directe |
//! | `j6_host_save_and_load_round_trip` | `SaveGame` puis `LoadGame` par l'hôte |
//! | `j6b_host_save_at_the_date_of_an_applied_event_makes_it_historical` | U4c(7) par `host/save.rs` : `SaveGame` à la date d'un événement appliqué |
//! | `j7_host_refused_load_leaves_state_intact` | un refus ne change rien |

mod p8b_common;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use p8b_common::*;
use pandora_scenario::Settings;
use pandora_scenario::save::{SaveFile, parse_save, read_save, to_bytes, write_save};
use pandora_world::host::{HostCommand, HostHandle, HostNotice, ScenarioConfig, spawn};
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::{EventStatus, GameMeta, World, WorldError};

const TIMEOUT: Duration = Duration::from_secs(600);

fn game_meta() -> GameMeta {
    GameMeta {
        app_version: "0.0.0-test".to_owned(),
        build_id: "test-build".to_owned(),
        settings: Settings {
            solar_1pn: true,
            warp_s_per_s: 86_400.0,
            paused: true,
        },
        view: None,
    }
}

/// Monde de l'échantillon, script CA-23 saisi puis joué jusqu'à `t0 + years` : des événements traités, des passés.
fn played_world(env: &Env, threads: usize, years_after_t0: f64) -> World {
    let mut w = env.world(threads);
    play(&mut w, &load_script(&ca23_path()), years_after_t0);
    w
}

/// Comme `played_world` avec la démo (un impact à 10 jours) : plus court, pour les tests de l'hôte.
fn demo_world(env: &Env) -> World {
    let mut w = env.world(2);
    play(&mut w, &load_script(&demo_path()), 0.1);
    w
}

fn load(env: &Env, file: &SaveFile, threads: usize) -> World {
    let build = env.build(threads, SnapshotPolicy::default());
    World::from_game(registries(), &build, file, &[])
        .expect("chargement")
        .0
}

fn through_disk(file: &SaveFile, name: &str) -> SaveFile {
    let path = std::env::temp_dir().join(format!(
        "pandora-u4j-{}-{name}.pandora-save",
        std::process::id()
    ));
    write_save(&path, file).expect("écriture");
    let back = read_save(&path).expect("relecture");
    let _ = std::fs::remove_file(&path);
    back
}

#[test]
fn j1_resume_is_bit_identical_for_any_thread_count() {
    let env = Env::load();
    let mut live = played_world(&env, 2, 1.2);
    let file = through_disk(&live.to_game(&game_meta()).expect("partie"), "j1");
    let saved_hash = live.state_hash();
    advance(&mut live, years(1.5));
    let reference = live.state_hash();
    println!("D7 a la sauvegarde {saved_hash:02x?}\nD7 apres reprise    {reference:02x?}");
    for threads in [1, 2, 5] {
        let mut resumed = load(&env, &file, threads);
        assert_eq!(
            resumed.state_hash(),
            saved_hash,
            "{threads} fils : à la charge"
        );
        advance(&mut resumed, years(1.5));
        assert_eq!(
            resumed.state_hash(),
            reference,
            "{threads} fils : après reprise"
        );
        assert_same_world(&live, &resumed, &format!("{threads} fils"));
    }
}

#[test]
fn j2_save_load_save_is_idempotent() {
    let env = Env::load();
    let live = played_world(&env, 2, 1.2);
    let first = through_disk(&live.to_game(&game_meta()).expect("partie"), "j2");
    let resumed = load(&env, &first, 2);
    let second = resumed.to_game(&game_meta()).expect("seconde partie");
    assert_eq!(
        to_bytes(&first).unwrap(),
        to_bytes(&second).unwrap(),
        "mêmes octets"
    );
}

#[test]
fn j3_historical_events_are_visible_but_not_cancellable() {
    let env = Env::load();
    let mut live = played_world(&env, 2, 1.2);
    // Un événement futur, au journal mais pas encore traité.
    let entries = load_script(&ca23_path());
    let future = live
        .submit(
            kind(&entries[0].kind),
            years(1.4),
            entries[0].payload.clone(),
        )
        .expect("événement futur");
    let processed: Vec<_> = user_events(&live)
        .iter()
        .filter(|e| !matches!(live.event_status(e.id), None | Some(EventStatus::Pending)))
        .map(|e| e.id)
        .collect();
    assert!(
        !processed.is_empty(),
        "des événements traités avant la sauvegarde"
    );
    let file = through_disk(&live.to_game(&game_meta()).expect("partie"), "j3");
    let mut resumed = load(&env, &file, 2);
    assert!(resumed.history_until().is_some());
    assert!(
        live.history_until().is_none(),
        "le monde vivant garde sa propre ancre"
    );
    for id in &processed {
        assert!(resumed.event_log().get(*id).is_some(), "visible");
        match resumed.cancel(*id) {
            Err(WorldError::EventHistorical(e)) => assert_eq!(e, *id),
            other => panic!("annulation historique attendue : {other:?}"),
        }
    }
    resumed.cancel(future).expect("un événement futur s'annule");
}

#[test]
fn j3b_an_event_applied_exactly_at_the_saved_date_is_historical() {
    let env = Env::load();
    let mut live = env.world(2);
    let entries = load_script(&ca23_path());
    let epoch = years(0.3);
    let id = live
        .submit(kind(&entries[0].kind), epoch, entries[0].payload.clone())
        .expect("saisie");
    advance(&mut live, epoch);
    assert_eq!(
        live.time_tdb_s(),
        epoch,
        "le monde est exactement à la date de l'événement"
    );
    assert!(
        !matches!(live.event_status(id), None | Some(EventStatus::Pending)),
        "l'événement est traité à sa date"
    );
    let file = through_disk(&live.to_game(&game_meta()).expect("partie"), "j3b");
    let mut resumed = load(&env, &file, 2);
    assert!(
        resumed.history_until().is_some(),
        "la limite d'historique inclut l'événement de la date enregistrée"
    );
    assert!(resumed.event_log().get(id).is_some(), "visible");
    match resumed.cancel(id) {
        Err(WorldError::EventHistorical(e)) => assert_eq!(e, id),
        other => panic!("annulation historique attendue : {other:?}"),
    }
}

/// Le monde a dépassé la date enregistrée : la capture antérieure est le snapshot d'avant l'événement de cette date
/// (`snapshot_event_boundary`, curseur avant l'événement). La partie doit pourtant tenir cet événement pour traité.
#[test]
fn j3c_an_event_applied_exactly_at_an_earlier_saved_date_is_historical() {
    let env = Env::load();
    let mut live = env.world(2);
    let entries = load_script(&ca23_path());
    let epoch = years(0.3);
    let id = live
        .submit(kind(&entries[0].kind), epoch, entries[0].payload.clone())
        .expect("saisie");
    advance(&mut live, years(0.5));
    let source = live.game_source(epoch).expect("capture à la date");
    // La route de l'hôte (`SaveGame`) : monde temporaire à la capture, avancé à la date présentée, puis `to_game`.
    let build = env.build(2, SnapshotPolicy::default());
    let mut temp = source
        .into_world(registries(), &build, &game_meta())
        .expect("monde temporaire");
    temp.advance_to(epoch).expect("événements de la date");
    let file = temp.to_game(&game_meta()).expect("partie");
    let mut resumed = load(&env, &file, 2);
    assert_eq!(resumed.time_tdb_s(), epoch);
    assert!(
        resumed.history_until().is_some(),
        "la limite d'historique inclut l'événement de la date enregistrée"
    );
    match resumed.cancel(id) {
        Err(WorldError::EventHistorical(e)) => assert_eq!(e, id),
        other => panic!("annulation historique attendue : {other:?}"),
    }
}

/// Une partie légitime portant un eps très petit (1e-20, bien en deçà du 1e-9 du produit) reste lisible : le rejeu de
/// `restore` tient dans son budget de pas (`RESTORE_REPLAY_MAX_STEPS`). Section `nbody-ias15`, octets 33 à 41 : `eps`.
#[test]
fn j3d_a_game_with_a_tiny_but_legitimate_eps_still_loads() {
    use pandora_scenario::save::SaveSection;
    let env = Env::load();
    let live = demo_world(&env);
    let mut file = live.to_game(&game_meta()).expect("partie");
    file.sections[0][33..41].copy_from_slice(&1.0e-20_f64.to_le_bytes());
    let old = file.header.sections[0].clone();
    file.header.sections[0] = SaveSection::describe(
        pandora_model::RegionId(old.region.0),
        &old.codec,
        old.codec_version,
        &file.sections[0],
    );
    let begun = Instant::now();
    let build = env.build(2, SnapshotPolicy::default());
    World::from_game(registries(), &build, &file, &[]).expect("eps 1e-20 lisible");
    println!("chargement eps 1e-20 : {:?}", begun.elapsed());
}

#[test]
fn j4_saving_never_touches_the_live_world() {
    let env = Env::load();
    let live = played_world(&env, 2, 1.2);
    let (hash, time, events) = (live.state_hash(), live.time_tdb_s(), live.event_log().len());
    let source = live.game_source(live.time_tdb_s()).expect("capture");
    let build = env.build(2, SnapshotPolicy::default());
    let _temp = source
        .into_world(registries(), &build, &game_meta())
        .expect("monde temporaire");
    assert_eq!(live.state_hash(), hash);
    assert_eq!(live.time_tdb_s(), time);
    assert_eq!(live.event_log().len(), events);
}

#[test]
fn j5_game_source_of_an_earlier_date_resumes_after_advance() {
    let env = Env::load();
    let mut live = played_world(&env, 2, 1.2);
    let direct = live.to_game(&game_meta()).expect("partie directe");
    let present = live.time_tdb_s();
    advance(&mut live, present + 40.0 * 86_400.0);
    let source = live.game_source(present).expect("capture antérieure");
    assert!(source.snapshot_tdb_s() <= present);
    let build = env.build(2, SnapshotPolicy::default());
    let mut temp = source
        .into_world(registries(), &build, &game_meta())
        .expect("monde temporaire");
    advance(&mut temp, present);
    let rebuilt = temp.to_game(&game_meta()).expect("partie reconstruite");
    assert_eq!(rebuilt.header.present_tdb_s, direct.header.present_tdb_s);
    assert_eq!(
        load(&env, &rebuilt, 2).state_hash(),
        load(&env, &direct, 2).state_hash(),
        "même état D7"
    );
}

// ------------------------------------------------------------------------------------------------- hôte

fn start(env: Env) -> HostHandle {
    let world = demo_world(&env);
    let host = spawn(world, env.root, Arc::new(env.ds)).expect("hôte");
    host.set_scenario_config(ScenarioConfig {
        app_version: "0.0.0-test".to_owned(),
        build_id: "test-build".to_owned(),
        ..ScenarioConfig::default()
    });
    host.send(HostCommand::Pause(true)).unwrap();
    settle(&host);
    host
}

fn settle(host: &HostHandle) {
    let begun = Instant::now();
    let mut last = f64::NAN;
    loop {
        assert!(begun.elapsed() < TIMEOUT, "l'hôte ne se stabilise pas");
        std::thread::sleep(Duration::from_millis(30));
        let time = host.time_tdb_s();
        if host.clock().is_paused() && time == last {
            return;
        }
        last = time;
    }
}

fn next_outcome(host: &HostHandle) -> HostNotice {
    let begun = Instant::now();
    loop {
        assert!(begun.elapsed() < TIMEOUT, "aucune notice");
        for n in host.notices() {
            if !matches!(n, HostNotice::Progress { .. }) {
                return n;
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn temp_path(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "pandora-u4j-host-{}-{name}.pandora-save",
        std::process::id()
    ))
}

#[test]
fn j6_host_save_and_load_round_trip() {
    let host = start(Env::load());
    let path = temp_path("j6");
    // Le monde peut avoir pris de l'avance avant la pause : reprise à la date présentée d'abord (d93_save_load_hash.rs).
    if host.time_tdb_s() != host.present_tdb_s().0 {
        let norm = temp_path("j6-present");
        host.send(HostCommand::SaveGame {
            path: norm.clone(),
            view: None,
        })
        .unwrap();
        assert!(matches!(next_outcome(&host), HostNotice::GameSaved(_)));
        host.send(HostCommand::LoadGame(norm.clone())).unwrap();
        assert!(matches!(next_outcome(&host), HostNotice::GameLoaded(_)));
        settle(&host);
        let _ = std::fs::remove_file(&norm);
    }
    let (hash, present) = (host.state_hash(), host.present_tdb_s().0);
    host.send(HostCommand::SaveGame {
        path: path.clone(),
        view: None,
    })
    .unwrap();
    assert!(matches!(next_outcome(&host), HostNotice::GameSaved(p) if p == path));
    assert_eq!(host.state_hash(), hash, "le monde vivant est intact");
    let size = std::fs::metadata(&path).expect("fichier").len();
    println!("taille de la partie (échantillon, 18 masses-tests) : {size} octets");
    // Le monde diverge, puis la partie le ramène à la date enregistrée.
    host.send(HostCommand::SetWarp(86_400.0)).unwrap();
    host.send(HostCommand::Pause(false)).unwrap();
    let begun = Instant::now();
    while host.present_tdb_s().0 < present + 5.0 * 86_400.0 {
        assert!(begun.elapsed() < TIMEOUT, "l'horloge n'avance pas");
        std::thread::sleep(Duration::from_millis(20));
    }
    host.send(HostCommand::Pause(true)).unwrap();
    settle(&host);
    assert_ne!(host.state_hash(), hash);
    host.send(HostCommand::LoadGame(path.clone())).unwrap();
    assert!(matches!(next_outcome(&host), HostNotice::GameLoaded(_)));
    settle(&host);
    assert_eq!(host.state_hash(), hash, "D7 identique après chargement");
    assert_eq!(host.present_tdb_s().0, present);
    assert!(host.history_until().is_some());
    let _ = std::fs::remove_file(&path);
    host.stop().unwrap();
}

/// U4c(7) par l'hôte : horloge en pause à la date `E`, monde en avance sur elle, événement saisi exactement à `E`
/// (appliqué dans le monde vivant), `SaveGame` puis `LoadGame` : l'événement est historique, `Cancel` refusé.
#[test]
fn j6b_host_save_at_the_date_of_an_applied_event_makes_it_historical() {
    let env = Env::load();
    let world = demo_world(&env);
    let target = tm_ids_of(&world)[0];
    let host = spawn(world, env.root, Arc::new(env.ds)).expect("hôte");
    host.set_scenario_config(ScenarioConfig {
        app_version: "0.0.0-test".to_owned(),
        build_id: "test-build".to_owned(),
        ..ScenarioConfig::default()
    });
    // Le monde produit en avance de l'horloge : en marche un instant, puis en pause avec le monde en avance.
    host.send(HostCommand::SetWarp(86_400.0)).unwrap();
    host.send(HostCommand::Pause(false)).unwrap();
    let begun = Instant::now();
    let start_tdb_s = host.present_tdb_s().0;
    while host.present_tdb_s().0 < start_tdb_s + 2.0 * 86_400.0 {
        assert!(begun.elapsed() < TIMEOUT, "l'horloge n'avance pas");
        std::thread::sleep(Duration::from_millis(20));
    }
    host.send(HostCommand::Pause(true)).unwrap();
    settle(&host);
    let epoch = host.present_tdb_s().0;
    assert!(
        host.time_tdb_s() > epoch,
        "précondition : le monde est en avance sur la date présentée"
    );
    host.send(HostCommand::Submit {
        kind: kind("modify-body"),
        epoch_tdb_s: epoch,
        payload: serde_json::json!({
            "object": target.0,
            "properties": [{ "key": "mass", "value_si": 1.0e3, "unit": "Kg" }]
        }),
    })
    .unwrap();
    let begun = Instant::now();
    let id = loop {
        assert!(begun.elapsed() < TIMEOUT, "l'événement n'apparaît pas");
        if let Some(e) = host.events().log.iter().find(|e| e.epoch_tdb_s == epoch) {
            break e.id;
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    settle(&host);
    assert_eq!(host.present_tdb_s().0, epoch);
    let _ = host.notices();
    let path = temp_path("j6b");
    host.send(HostCommand::SaveGame {
        path: path.clone(),
        view: None,
    })
    .unwrap();
    assert!(matches!(next_outcome(&host), HostNotice::GameSaved(p) if p == path));
    let saved = read_save(&path).expect("relecture");
    assert!(
        saved.header.applied.is_some(),
        "la partie tient l'événement de la date pour traité"
    );
    host.send(HostCommand::LoadGame(path.clone())).unwrap();
    loop {
        match next_outcome(&host) {
            HostNotice::GameLoaded(_) => break,
            HostNotice::EventApplied(_) | HostNotice::Report(..) => {}
            other => panic!("chargement : {other:?}"),
        }
    }
    settle(&host);
    assert!(host.history_until().is_some(), "limite d'historique posée");
    host.send(HostCommand::Cancel(id)).unwrap();
    match next_outcome(&host) {
        HostNotice::Rejected { key, .. } => assert_eq!(&*key.0, "world-event-historical"),
        other => panic!("annulation historique attendue : {other:?}"),
    }
    let _ = std::fs::remove_file(&path);
    host.stop().unwrap();
}

fn tm_ids_of(w: &World) -> Vec<pandora_model::ObjectId> {
    w.objects()
        .iter()
        .filter(|o| o.category.0 == "test_mass")
        .map(|o| o.id)
        .collect()
}

#[test]
fn j7_host_refused_load_leaves_state_intact() {
    let host = start(Env::load());
    let path = temp_path("j7");
    host.send(HostCommand::SaveGame {
        path: path.clone(),
        view: None,
    })
    .unwrap();
    assert!(matches!(next_outcome(&host), HostNotice::GameSaved(_)));
    let mut bytes = std::fs::read(&path).unwrap();
    let last = bytes.len() - 1;
    bytes[last] ^= 0xff;
    assert!(parse_save(&bytes).is_err());
    std::fs::write(&path, &bytes).unwrap();
    let (hash, time, events) = (host.state_hash(), host.time_tdb_s(), host.event_log().len());
    host.send(HostCommand::LoadGame(path.clone())).unwrap();
    assert!(matches!(next_outcome(&host), HostNotice::Rejected { .. }));
    assert_eq!(host.state_hash(), hash);
    assert_eq!(host.time_tdb_s(), time);
    assert_eq!(host.event_log().len(), events);
    let _ = std::fs::remove_file(&path);
    host.stop().unwrap();
}
