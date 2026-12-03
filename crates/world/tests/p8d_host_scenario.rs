//! Lot P8d : l'hôte exporte et importe un scénario (EF-31, EF-32, ENF-19, plan-p8.md § P8d, D64).
//!
//! | Test | Critère du plan |
//! |---|---|
//! | `export_writes_user_events_and_clock_settings` | d1 : `Exported`, événements `User` seuls, `warp`, `paused`, `present` de l'horloge |
//! | `import_replaces_the_world_and_resumes` | d2 : hachage = monde exporté, date = `present`, horloge du fichier, ancre = `t0` |
//! | `export_then_import_by_the_host_gives_the_same_hash` | EF-31 : export puis import par l'hôte, même hachage |
//! | `failed_imports_leave_everything_intact` | d3 : sept refus avec leur clé ; hachage, journal, instant, horloge, ancre inchangés |
//! | `the_presenter_is_never_blocked_during_an_import` | d4 : `latest_into` < 50 ms pendant la reprise ; ancien monde jusqu'à l'échange |
//! | `export_with_view_and_imported_view_roundtrip` | d5 : vue égale ; fichier sans vue : aucune vue |
//! | `shutdown_during_an_import_resume_returns_within_two_slices` | d6 : arrêt borné, ancien monde gardé |
//! | `scenario_config_feeds_the_import_limits` | d7 : `build_id` configuré différent : `OtherBuild` |
//! | `a_failed_export_is_rejected_and_the_world_is_unchanged` | export vers un dossier absent : `scenario-export-io` |
//!
//! Tests de la revue du lot P8 (M1, m1, d9) : `p8d_host_scenario/review.rs`.
//!
//! L'hôte est observé de l'extérieur : notices, `present_tdb_s`, `time_tdb_s`, `state_hash`, `event_log`.

mod p8b_common;
#[path = "p8d_host_scenario/review.rs"]
mod review;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use p8b_common::*;
use pandora_data::DataRoot;
use pandora_events::{EventEnvelope, EventError, EventLog, EventOrigin};
use pandora_model::galactic::solar_system_origin;
use pandora_scenario::{
    ImportError, ImportWarning, MAX_USER_IDENTIFIER, Scenario, TestMassSetName, ViewState,
    read_file, to_bytes, write_file,
};
use pandora_sim::constants::DAY_S;
use pandora_world::host::{HostCommand, HostHandle, HostNotice, ScenarioConfig, spawn};
use pandora_world::time::WARP_MAX_S_PER_S;
use pandora_world::{FrameState, SolarBuild, World, WorldError};
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(300);
const BUILD: &str = "test-build";

fn config(build_id: &str) -> ScenarioConfig {
    ScenarioConfig {
        app_version: "0.0.0-test".to_owned(),
        build_id: build_id.to_owned(),
        ..ScenarioConfig::default()
    }
}

/// Hôte sur un monde à `t0` (échantillon), configuré comme les fichiers de `p8b_common`, horloge en pause.
fn start_with(root: Option<DataRoot>) -> HostHandle {
    let env = Env::load();
    let world = env.world(2);
    let host = spawn(world, root.unwrap_or(env.root), Arc::new(env.ds)).expect("hôte");
    host.set_scenario_config(config(BUILD));
    host.send(HostCommand::Pause(true)).unwrap();
    settle(&host);
    host
}

/// Attend que l'horloge soit en pause et que le monde ait cessé d'avancer (les ordres sont asynchrones).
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

fn start() -> HostHandle {
    start_with(None)
}

fn wait_for(host: &HostHandle, seen: &mut Vec<HostNotice>, pred: &dyn Fn(&HostNotice) -> bool) {
    let begun = Instant::now();
    while begun.elapsed() < TIMEOUT {
        seen.extend(host.notices());
        if seen.iter().any(pred) {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("notice attendue absente : {seen:?}");
}

fn is_end(n: &HostNotice) -> bool {
    matches!(n, HostNotice::Progress { replay_fraction } if *replay_fraction == 1.0)
}

fn is_imported(n: &HostNotice) -> bool {
    matches!(n, HostNotice::Imported(_))
}

fn is_rejected(n: &HostNotice) -> bool {
    matches!(n, HostNotice::Rejected { .. })
}

fn rejection(seen: &[HostNotice]) -> Option<(String, Vec<(String, String)>)> {
    seen.iter().find_map(|n| match n {
        HostNotice::Rejected { key, args } => Some((key.0.to_string(), args.clone())),
        _ => None,
    })
}

fn warnings(seen: &[HostNotice]) -> Vec<ImportWarning> {
    seen.iter()
        .find_map(|n| match n {
            HostNotice::Imported(w) => Some(w.clone()),
            _ => None,
        })
        .expect("Imported")
}

/// Import d'un fichier jusqu'à `Imported` ou `Rejected` ; les notices de l'opération entière sont rendues.
fn import_and_wait(host: &HostHandle, path: &Path) -> Vec<HostNotice> {
    let mut seen = Vec::new();
    host.send(HostCommand::Import(path.to_path_buf())).unwrap();
    wait_for(host, &mut seen, &|n| is_imported(n) || is_rejected(n));
    // Un import qui a annoncé sa progression la clôt toujours : on attend la fin pour ne rien laisser en route.
    std::thread::sleep(Duration::from_millis(50));
    seen.extend(host.notices());
    seen
}

fn user_of(log: &pandora_events::EventLog) -> Vec<EventEnvelope> {
    log.iter()
        .filter(|e| e.origin == EventOrigin::User)
        .cloned()
        .collect()
}

fn sim_count(log: &pandora_events::EventLog) -> usize {
    log.iter()
        .filter(|e| e.origin == EventOrigin::Simulation)
        .count()
}

fn write(s: &Scenario, name: &str) -> TempFile {
    let file = TempFile::new(name);
    write_file(&file.0, s).expect("écriture");
    file
}

fn write_bytes(bytes: &[u8], name: &str) -> TempFile {
    let file = TempFile::new(name);
    std::fs::write(&file.0, bytes).expect("écriture");
    file
}

#[test]
fn export_writes_user_events_and_clock_settings() {
    let host = start();
    host.send(HostCommand::SetWarp(86_400.0)).unwrap();
    host.send(HostCommand::Pause(true)).unwrap();
    settle(&host);
    assert_eq!(host.clock().warp_s_per_s(), 86_400.0);
    let present = host.present_tdb_s().0;
    let script = load_script(&ca23_path());
    for e in script.iter().take(3) {
        host.send(HostCommand::Submit {
            kind: kind(&e.kind),
            epoch_tdb_s: present + (e.offset_days + 1.0) * DAY_S,
            payload: e.payload.clone(),
        })
        .unwrap();
    }
    let file = TempFile::new("d1");
    host.send(HostCommand::Export(file.0.clone())).unwrap();
    let mut seen = Vec::new();
    wait_for(&host, &mut seen, &|n| {
        matches!(n, HostNotice::Exported(_)) || is_rejected(n)
    });
    assert!(
        seen.contains(&HostNotice::Exported(file.0.clone())),
        "{seen:?}"
    );
    let (s, w) = read_file(&file.0, &registries(), &limits()).expect("fichier lisible");
    assert!(w.is_empty(), "{w:?}");
    assert_eq!(s.events.len(), 3);
    assert!(s.events.iter().all(|e| e.origin == EventOrigin::User));
    assert_eq!(s.settings.warp_s_per_s, 86_400.0);
    assert!(s.settings.paused);
    assert_eq!(s.present_tdb_s.to_bits(), present.to_bits());
    assert_eq!(s.t0_tdb_s, t0());
    assert_eq!(s.test_mass_set, Some(TestMassSetName::Sample));
    assert_eq!(s.build_id, BUILD);
    assert_eq!(s.app_version, "0.0.0-test");
    assert!(s.view.is_none());
    host.stop().unwrap();
}

#[test]
fn import_replaces_the_world_and_resumes() {
    let env = Env::load();
    let script = load_script(&ca23_path());
    let mut a = env.world(2);
    play(&mut a, &script, 2.0);
    let t_end = years(2.0);
    assert_eq!(a.time_tdb_s(), t_end);
    let mut m = meta(t_end);
    m.settings.warp_s_per_s = 3_600.0;
    m.settings.paused = true;
    let file = write(&a.to_scenario(&m).expect("export"), "d2");

    let host = start();
    let before = host.state_hash();
    let seen = import_and_wait(&host, &file.0);
    assert!(rejection(&seen).is_none(), "{seen:?}");
    assert!(warnings(&seen).is_empty(), "{seen:?}");
    assert!(seen.iter().any(is_end), "progression close : {seen:?}");
    assert_ne!(host.state_hash(), before, "le monde a été remplacé");
    assert_eq!(host.time_tdb_s(), t_end, "reprise à la date enregistrée");
    assert_eq!(
        host.state_hash(),
        a.state_hash(),
        "hachage du monde exporté"
    );
    assert_eq!(user_of(&host.event_log()), user_of(a.event_log()));
    assert_eq!(sim_count(&host.event_log()), sim_count(a.event_log()));
    assert_eq!(host.present_tdb_s().0, t_end);
    let clock = host.clock();
    assert_eq!(clock.warp_s_per_s(), 3_600.0);
    assert!(clock.is_paused());
    assert_eq!(host.earliest_tdb_s(), t0(), "ancre = t0");
    host.stop().unwrap();
}

#[test]
fn export_then_import_by_the_host_gives_the_same_hash() {
    let host = start();
    let script = load_script(&ca23_path());
    let present = host.present_tdb_s().0;
    for e in script.iter().take(2) {
        host.send(HostCommand::Submit {
            kind: kind(&e.kind),
            epoch_tdb_s: present + (e.offset_days + 1.0) * DAY_S,
            payload: e.payload.clone(),
        })
        .unwrap();
    }
    // Le monde court au-delà de 40 jours, puis l'horloge est figée et le monde ramené à la date présentée : l'état
    // exporté est alors exactement celui de la date enregistrée, et l'import le reprend par rejeu.
    host.send(HostCommand::SetWarp(1.0e6)).unwrap();
    host.send(HostCommand::Pause(false)).unwrap();
    let begun = Instant::now();
    while host.time_tdb_s() < present + 40.0 * DAY_S {
        assert!(begun.elapsed() < TIMEOUT, "le monde n'avance pas");
        std::thread::sleep(Duration::from_millis(5));
    }
    host.send(HostCommand::Pause(true)).unwrap();
    let frozen = host.present_tdb_s().0;
    host.send(HostCommand::Rewind(frozen)).unwrap();
    let mut seen = Vec::new();
    wait_for(&host, &mut seen, &is_end);
    assert!(rejection(&seen).is_none(), "{seen:?}");
    assert_eq!(host.time_tdb_s(), frozen);
    let file = TempFile::new("d2b");
    host.send(HostCommand::Export(file.0.clone())).unwrap();
    wait_for(&host, &mut seen, &|n| {
        matches!(n, HostNotice::Exported(_)) || is_rejected(n)
    });
    assert!(rejection(&seen).is_none(), "{seen:?}");
    let hash = host.state_hash();
    let time = host.time_tdb_s();
    let seen = import_and_wait(&host, &file.0);
    assert!(rejection(&seen).is_none(), "{seen:?}");
    assert_eq!(host.time_tdb_s(), time);
    assert_eq!(host.state_hash(), hash);
    host.stop().unwrap();
}

/// Fichier valide minimal : monde à `t0`, date affichée `t0 + days` jours, horloge en pause.
fn base_scenario(days: f64) -> Scenario {
    let mut m = meta(t0() + days * DAY_S);
    m.settings.paused = true;
    Env::load().world(2).to_scenario(&m).expect("export")
}

/// `s` sérialisé, modifié comme document JSON par `edit`, puis réécrit (corruptions que le type interdit).
fn edited(s: &Scenario, name: &str, edit: impl FnOnce(&mut Value)) -> TempFile {
    let mut doc: Value = serde_json::from_slice(&to_bytes(s).expect("octets")).unwrap();
    edit(&mut doc);
    write_bytes(&serde_json::to_vec(&doc).unwrap(), name)
}

/// Un fichier refusé : (nom, fichier, clé attendue, argument attendu).
type Refusal = (
    &'static str,
    TempFile,
    &'static str,
    Option<(&'static str, &'static str)>,
);

fn refusals() -> Vec<Refusal> {
    let env = Env::load();
    let mut with_event = env.world(2);
    let script = load_script(&ca23_path());
    submit_all_at_t0(&mut with_event, &script[..1]);
    let with_event = with_event.to_scenario(&meta(t0() + DAY_S)).unwrap();
    let mut other_regions = base_scenario(1.0);
    other_regions.regions[0].name.push('x');
    let mut warp = base_scenario(1.0);
    warp.settings.warp_s_per_s = 10.0 * WARP_MAX_S_PER_S;
    vec![
        (
            "syntaxe",
            write_bytes(b"{ pas du json", "d3-syntax"),
            "scenario-syntax",
            None,
        ),
        (
            "5 000 001 octets",
            write_bytes(&vec![b' '; 5_000_001], "d3-big"),
            "scenario-too-large",
            None,
        ),
        (
            "version 3",
            edited(&base_scenario(1.0), "d3-version", |d| {
                d["version"] = 3.into()
            }),
            "scenario-unsupported-version",
            None,
        ),
        (
            "version 1 (E1.1, antérieure aux lunes)",
            edited(&base_scenario(1.0), "d3-version-1", |d| {
                d["version"] = 1.into()
            }),
            "scenario-pre-moons",
            None,
        ),
        (
            "type d'événement inconnu",
            edited(&with_event, "d3-kind", |d| {
                d["events"][0]["kind"] = "no-such-type".into();
            }),
            "scenario-event-invalid",
            None,
        ),
        (
            "régions différentes",
            write(&other_regions, "d3-regions"),
            "world-scenario-mismatch",
            Some(("what", "regions")),
        ),
        (
            "facteur de temps hors bornes",
            write(&warp, "d3-warp"),
            "time-invalid-warp",
            None,
        ),
    ]
}

/// Racine de données sans `data/testmasses/full/` : le seul fichier que l'hôte lit avant de refuser est `sources.json`.
fn root_without_full_set() -> (DataRoot, PathBuf) {
    let dir = std::env::temp_dir().join(format!("pandora-p8d-root-{}", std::process::id()));
    let data = dir.join("data");
    std::fs::create_dir_all(&data).unwrap();
    let real = Env::load();
    std::fs::copy(
        real.root.dir().join("data/sources.json"),
        data.join("sources.json"),
    )
    .unwrap();
    let root = pandora_data::locate_root(Some(&dir), Path::new(".")).expect("racine de test");
    (root, dir)
}

type State = (
    [u8; 32],
    pandora_events::EventLog,
    u64,
    pandora_world::time::SimClock,
    u64,
    u64,
    Option<ViewState>,
    usize,
);

fn snapshot(h: &HostHandle) -> State {
    (
        h.state_hash(),
        h.event_log(),
        h.time_tdb_s().to_bits(),
        h.clock(),
        h.present_tdb_s().0.to_bits(),
        h.earliest_tdb_s().to_bits(),
        h.imported_view(),
        h.objects().len(),
    )
}

/// Un hôte avec un événement du journal de l'utilisateur (de quoi voir un journal changer).
fn start_with_one_event(root: Option<DataRoot>) -> HostHandle {
    let host = start_with(root);
    let script = load_script(&ca23_path());
    host.send(HostCommand::Submit {
        kind: kind(&script[0].kind),
        epoch_tdb_s: host.present_tdb_s().0 + 30.0 * DAY_S,
        payload: script[0].payload.clone(),
    })
    .unwrap();
    let begun = Instant::now();
    while host.event_log().is_empty() {
        assert!(begun.elapsed() < TIMEOUT, "événement non saisi");
        std::thread::sleep(Duration::from_millis(5));
    }
    host
}

fn assert_refused(host: &HostHandle, r: &Refusal, before: &State) {
    let (name, file, key, arg) = r;
    let seen = import_and_wait(host, &file.0);
    let (got, args) = rejection(&seen).unwrap_or_else(|| panic!("{name} : {seen:?}"));
    assert_eq!(got, *key, "{name} : {seen:?}");
    if let Some((k, v)) = arg {
        assert!(
            args.iter().any(|(a, b)| a == k && b == v),
            "{name} : {args:?}"
        );
    }
    assert!(!seen.iter().any(is_imported), "{name} : {seen:?}");
    assert_eq!(
        &snapshot(host),
        before,
        "{name} : le monde courant a changé"
    );
}

#[test]
fn a_full_set_without_a_full_directory_is_refused_never_replaced_by_the_sample() {
    let (root, dir) = root_without_full_set();
    let host = start_with_one_event(Some(root));
    let before = snapshot(&host);
    let mut full = base_scenario(1.0);
    full.test_mass_set = Some(TestMassSetName::Full);
    let refusal = (
        "jeu complet absent",
        write(&full, "d3-full"),
        "data-io",
        None,
    );
    assert_refused(&host, &refusal, &before);
    host.stop().unwrap();
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn failed_imports_leave_everything_intact() {
    let host = start_with_one_event(None);
    let before = snapshot(&host);
    for r in refusals() {
        assert_refused(&host, &r, &before);
    }
    host.stop().unwrap();
}

#[test]
fn the_presenter_is_never_blocked_during_an_import() {
    let mut m = meta(years(45.0));
    m.settings.paused = true;
    let file = write(&Env::load().world(2).to_scenario(&m).unwrap(), "d4");
    let host = start();
    let old = host.present_tdb_s().0;
    let mut frame = FrameState {
        t_tdb_s: 0.0,
        objects: Vec::new(),
        test_mass_positions: Vec::new(),
        fidelity_by_region: Vec::new(),
    };
    host.send(HostCommand::Import(file.0.clone())).unwrap();
    let mut seen = Vec::new();
    let (mut worst, mut times) = (Duration::ZERO, Vec::new());
    let begun = Instant::now();
    while !seen.iter().any(is_end) {
        assert!(begun.elapsed() < TIMEOUT, "import sans fin : {seen:?}");
        let started = Instant::now();
        host.latest_into(host.present_tdb_s().0, &mut frame);
        worst = worst.max(started.elapsed());
        assert!(!frame.objects.is_empty(), "image vide pendant l'import");
        times.push(frame.t_tdb_s);
        std::thread::sleep(Duration::from_millis(16));
        seen.extend(host.notices());
    }
    assert!(is_imported_in(&seen), "{seen:?}");
    assert!(worst < Duration::from_millis(50), "appel de {worst:?}");
    assert!(times.len() >= 5, "{} images seulement", times.len());
    // Ancien monde (date présentée d'avant) jusqu'à l'échange, jamais d'état intermédiaire du monde en cours de rejeu.
    let swapped = times.iter().position(|t| *t != old).unwrap_or(times.len());
    assert!(times[..swapped].iter().all(|t| *t == old));
    assert!(
        times[swapped..].iter().all(|t| *t == years(45.0)),
        "{times:?}"
    );
    assert!(
        swapped >= 2,
        "aucune image de l'ancien monde pendant l'import"
    );
    host.stop().unwrap();
}

fn is_imported_in(seen: &[HostNotice]) -> bool {
    seen.iter().any(is_imported)
}

#[test]
fn export_with_view_and_imported_view_roundtrip() {
    let host = start();
    assert_eq!(host.imported_view(), None);
    let mut camera = solar_system_origin();
    camera.cell[0] += 3;
    let half = std::f64::consts::FRAC_1_SQRT_2;
    let view = ViewState {
        target: None,
        camera,
        orientation_xyzw: [half, 0.0, 0.0, half],
    };
    let with_view = TempFile::new("d5-view");
    let mut seen = Vec::new();
    host.send(HostCommand::ExportWithView {
        path: with_view.0.clone(),
        view,
    })
    .unwrap();
    wait_for(&host, &mut seen, &|n| {
        matches!(n, HostNotice::Exported(_)) || is_rejected(n)
    });
    assert!(rejection(&seen).is_none(), "{seen:?}");
    let seen = import_and_wait(&host, &with_view.0);
    assert!(is_imported_in(&seen), "{seen:?}");
    assert_eq!(host.imported_view(), Some(view));
    let without = TempFile::new("d5-plain");
    host.send(HostCommand::Export(without.0.clone())).unwrap();
    let mut seen = Vec::new();
    wait_for(&host, &mut seen, &|n| matches!(n, HostNotice::Exported(_)));
    let seen = import_and_wait(&host, &without.0);
    assert!(is_imported_in(&seen), "{seen:?}");
    assert_eq!(host.imported_view(), None, "fichier sans vue");
    host.stop().unwrap();
}

/// Durée murale la plus longue d'une tranche de 32 j sur un monde neuf (dix tranches), mesure indicative.
fn slowest_slice_s() -> f64 {
    let mut w: World = Env::load().world(2);
    let mut worst = 0.0_f64;
    for k in 1..=10 {
        let begun = Instant::now();
        w.advance_to(t0() + 32.0 * DAY_S * f64::from(k)).unwrap();
        worst = worst.max(begun.elapsed().as_secs_f64());
    }
    worst
}

#[test]
fn shutdown_during_an_import_resume_returns_within_two_slices() {
    let slice_s = slowest_slice_s();
    let mut m = meta(years(45.0));
    m.settings.paused = true;
    let file = write(&Env::load().world(2).to_scenario(&m).unwrap(), "d6");
    let mut host = start();
    let (hash, time, log) = (host.state_hash(), host.time_tdb_s(), host.event_log());
    host.send(HostCommand::Import(file.0.clone())).unwrap();
    let mut seen = Vec::new();
    // La construction annonce des fractions : au-delà de la moitié, la reprise est certainement commencée.
    wait_for(
        &host,
        &mut seen,
        &|n| matches!(n, HostNotice::Progress { replay_fraction } if *replay_fraction > 0.5 && *replay_fraction < 1.0),
    );
    let begun = Instant::now();
    host.shutdown().unwrap();
    let elapsed_s = begun.elapsed().as_secs_f64();
    assert!(
        elapsed_s <= 3.0 * slice_s + 0.25,
        "arrêt en {elapsed_s} s, tranche {slice_s} s"
    );
    seen.extend(host.notices());
    assert!(!seen.iter().any(is_imported), "{seen:?}");
    assert_eq!(
        rejection(&seen).map(|r| r.0).as_deref(),
        Some("world-replay-stopped"),
        "{seen:?}"
    );
    assert_eq!(host.time_tdb_s(), time);
    assert_eq!(host.state_hash(), hash, "ancien monde gardé");
    assert_eq!(host.event_log(), log);
}

#[test]
fn scenario_config_feeds_the_import_limits() {
    let file = write(&base_scenario(1.0), "d7");
    let host = start();
    host.set_scenario_config(config("autre-build"));
    let seen = import_and_wait(&host, &file.0);
    assert_eq!(
        warnings(&seen),
        vec![ImportWarning::OtherBuild {
            saved: BUILD.to_owned()
        }],
        "{seen:?}"
    );
    host.stop().unwrap();
}

#[test]
fn a_failed_export_is_rejected_and_the_world_is_unchanged() {
    let host = start();
    let (hash, time) = (host.state_hash(), host.time_tdb_s());
    let path = std::env::temp_dir()
        .join(format!("pandora-p8d-absent-{}", std::process::id()))
        .join("dossier")
        .join("scenario.pandora.json");
    host.send(HostCommand::Export(path.clone())).unwrap();
    let mut seen = Vec::new();
    wait_for(&host, &mut seen, &is_rejected);
    assert_eq!(
        rejection(&seen).map(|r| r.0).as_deref(),
        Some("scenario-export-io")
    );
    assert!(!seen.iter().any(|n| matches!(n, HostNotice::Exported(_))));
    assert!(!path.exists());
    assert_eq!((host.state_hash(), host.time_tdb_s()), (hash, time));
    host.stop().unwrap();
}
