//! Lot U4f (CA-72 volet interface, ENF-19, ligne SUIVIS « Revue P8 ») : fuzz du chargement par l'HÔTE RÉEL, scénario
//! (`Import`) et partie (`LoadGame`). Plan U4 § 6.2.
//!
//! | Test | Critère |
//! |---|---|
//! | `f0_mutations_are_deterministic` | même graine, mêmes octets, pour les deux générateurs |
//! | `f0_witness_the_state_check_detects_a_change` | témoin : un changement de vitesse est vu par la comparaison d'état |
//! | `f0_game_corpus_is_refused_with_its_keys_and_leaves_the_host_intact` | corpus fixe de parties : clés attendues, état intact |
//! | `f0_the_last_minute_is_closed_by_the_end_clock_not_by_a_late_entry` | cas de bord de la comptabilité : dernière entrée avant 600,0 s, fin après ; une campagne trop courte ou endormie reste refusée |
//! | `f1_u4_host_load_fuzz_smoke` | corpus fixes puis 300 scénarios et 300 parties mutés (graine fixe), au moins 5 acceptés par format : 0 `Fatal`, état intact après chaque refus, présentateur jamais bloqué plus de 1 s |
//! | `f2_u4_host_load_fuzz_ten_minutes` | `#[ignore]` : campagne CA-72 (durée `PANDORA_FUZZ_SECONDS`, graine `PANDORA_FUZZ_SEED`) |
//! | `f1s_a_single_format_campaign_sends_only_its_own_format` | lot 1g (CA-143) : campagne courte d'un seul format, l'autre n'est jamais envoyé |
//! | `f2s_scenario_only_ten_minutes`, `f2g_game_only_ten_minutes` | `#[ignore]` : CA-143, 10 minutes du scénario seul, puis 10 minutes de la partie seule |
//! | `f3_a_mutated_but_valid_file_replaces_the_world_completely` | scénario et partie mutés mais valides : `state_hash` égal à `World::from_scenario` (rejoué à la date) ou `World::from_game` directs, et différent de l'ancien monde |
//!
//! Générateur du scénario : celui de P8e (`p8e_fuzz/*`, par `#[path]`, non modifié). Générateur de la partie :
//! `u4_fuzz/game_mutate.rs`. Sorties : `PANDORA_FUZZ_OUT_DIR` (défaut : dossier temporaire), résumé `.md` et `.csv`.
//!
//! Campagne CA-143 (lot 1g), un format à la fois, durée `PANDORA_FUZZ_SECONDS` (défaut 600) :
//! `PANDORA_FUZZ_SEED=3 cargo nextest run -p pandora-world --locked --run-ignored ignored-only
//! -E 'test(f2s_scenario_only_ten_minutes) | test(f2g_game_only_ten_minutes)' --no-capture`
//!
//! Campagne CA-72, profil release (plan § 6.2) :
//! `PANDORA_FUZZ_SEED=3 PANDORA_FUZZ_SECONDS=600 cargo nextest run -p pandora-world --release --locked
//! --run-ignored ignored-only -E 'test(u4_host_load_fuzz_ten_minutes)' --no-capture`
#![allow(clippy::too_many_lines)]

use std::time::Duration;

use pandora_scenario::save::{SAVE_VERSION, SaveFile, read_save};
use pandora_scenario::{Scenario, Settings, read_file};
use pandora_world::host::{HostCommand, HostNotice};
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::{GameMeta, World};
use serde_json::{Value, json};

#[path = "u4_fuzz/campaign.rs"]
mod campaign;
#[allow(dead_code)]
#[path = "p8e_fuzz/corpus.rs"]
mod corpus;
#[allow(dead_code)]
#[path = "p8e_fuzz/ctx.rs"]
mod ctx;
#[path = "u4_fuzz/game_mutate.rs"]
mod game_mutate;
#[path = "u4_fuzz/harness.rs"]
mod harness;
#[allow(dead_code)]
#[path = "p8e_fuzz/mutate.rs"]
mod mutate;
mod p8b_common;
#[allow(dead_code)]
#[path = "p8e_fuzz/campaign.rs"]
mod p8e_campaign;

use campaign::{Formats, Limit, run_campaign, run_campaign_for, shortfalls_for, write_outputs};
use game_mutate::{GameSeed, Rng, mutated_game, with_header_edit};
use harness::{Format, Rig};
use p8b_common::{Env, advance, demo_path, import, limits, load_script, play, registries};

const SMOKE_SEED: u64 = 0x0123_4567_89AB_CDEF;
const SMOKE_MUTATED: u64 = 300;
const MIN_ACCEPTED: u64 = 5;

fn env_u64(name: &str, default: u64) -> u64 {
    std::env::var(name)
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(default)
}

// ------------------------------------------------------------------------------------------------ f0

#[test]
fn f0_mutations_are_deterministic() {
    let rig = Rig::new("f0-det");
    let seed = GameSeed::new(rig.reference_bytes.clone());
    let games = |s: u64| {
        let mut rng = Rng(s);
        (0..200)
            .map(|_| mutated_game(&mut rng, &seed))
            .collect::<Vec<_>>()
    };
    assert_eq!(games(7), games(7));
    assert_ne!(games(7), games(8));
    let seeds = mutate::seeds();
    let scenarios = |s: u64| {
        let mut rng = mutate::Rng(s);
        (0..200)
            .map(|_| mutate::mutated_entry(&mut rng, &seeds))
            .collect::<Vec<_>>()
    };
    assert_eq!(scenarios(7), scenarios(7));
    assert_ne!(scenarios(7), scenarios(8));
    rig.finish();
}

/// Témoin : la comparaison d'état voit un changement (sinon « état intact » ne prouverait rien).
#[test]
fn f0_witness_the_state_check_detects_a_change() {
    let rig = Rig::new("f0-witness");
    assert_eq!(harness::observe(&rig.host), rig.baseline, "base stable");
    rig.host.send(HostCommand::SetWarp(7.0)).unwrap();
    std::thread::sleep(Duration::from_millis(100));
    assert_ne!(harness::observe(&rig.host), rig.baseline, "vitesse changée");
    rig.host
        .send(HostCommand::SetWarp(f64::from_bits(rig.baseline.warp_bits)))
        .unwrap();
    rig.host.send(HostCommand::Pause(false)).unwrap();
    std::thread::sleep(Duration::from_millis(300));
    assert_ne!(harness::observe(&rig.host), rig.baseline, "monde avancé");
    rig.host.send(HostCommand::Pause(true)).unwrap();
    rig.finish();
}

#[test]
fn f0_game_corpus_is_refused_with_its_keys_and_leaves_the_host_intact() {
    let rig = Rig::new("f0-corpus");
    let seed = GameSeed::new(rig.reference_bytes.clone());
    for case in game_mutate::corpus(&seed) {
        let outcome = rig
            .submit(Format::Game, &case.bytes, case.name)
            .unwrap_or_else(|e| panic!("{} : {e}", case.name));
        assert_eq!(
            outcome.accepted, case.valid,
            "{} : {}",
            case.name, outcome.key
        );
        let expected = match case.name {
            "truncated-empty" | "truncated-signature" | "bad-signature" => Some("save-signature"),
            "truncated-prefix" => Some("save-invalid"),
            "container-version-99" | "header-version-99" | "container-version-3" => {
                Some("save-version-unsupported")
            }
            "container-version-1-pre-moons" | "header-version-1-pre-moons" => {
                Some("save-pre-moons")
            }
            "over-32-mb" | "header-length-huge" => Some("save-too-large"),
            "wrong-section-sha" | "trailing-byte" | "truncated-half" | "truncated-last-byte" => {
                Some("save-section")
            }
            _ => None,
        };
        if let Some(key) = expected {
            assert_eq!(outcome.key, key, "{}", case.name);
        }
        println!(
            "{:<22} {:<28} {:>8.1} ms",
            case.name,
            outcome.key,
            harness_ms(outcome.took)
        );
    }
    rig.finish();
}

/// Comptabilité (campagne f2, graine 3) : la dernière entrée d'un format finit à 599 s, la boucle s'arrête à 600,0 s.
/// Avant le correctif la minute 10 restait ouverte (« 9 minutes complètes au lieu de 10 »).
#[test]
fn f0_the_last_minute_is_closed_by_the_end_clock_not_by_a_late_entry() {
    use p8e_campaign::{MinuteTracker, Stats};
    let stats = |minutes: Vec<(u64, Duration)>| Stats {
        minutes,
        ..Stats::default()
    };
    let took = Duration::from_millis(5);
    // 100 entrées par minute, la dernière entrée finit à 599 s.
    let tracker = || {
        let mut t = MinuteTracker::default();
        for entry in 1..=1000_u64 {
            t.observe(entry, took, (entry - 1) * 599 / 999);
        }
        t
    };
    // Témoin : l'ancienne fin (`finish` seul) ne compte que 9 minutes complètes.
    let old = stats(tracker().finish(1000));
    assert_eq!(
        p8e_campaign::compute_shortfall(&old, 600).as_deref(),
        Some("9 minutes complètes enregistrées au lieu de 10")
    );
    // Horloge de fin à 600,0 s : 10 minutes complètes plus la partielle vide, toutes les entrées conservées.
    let sealed = campaign::seal_minutes(tracker(), 1000, Duration::from_secs(600));
    assert_eq!(sealed.len(), 11);
    assert_eq!(sealed.iter().map(|(n, _)| n).sum::<u64>(), 1000);
    assert_eq!(sealed[10].0, 0, "minute partielle vide");
    assert_eq!(p8e_campaign::compute_shortfall(&stats(sealed), 600), None);
    // Honnêteté : une horloge de fin à 599,9 s ne ferme pas la minute 10.
    let early = campaign::seal_minutes(tracker(), 1000, Duration::from_millis(599_900));
    assert_eq!(
        p8e_campaign::compute_shortfall(&stats(early), 600).as_deref(),
        Some("9 minutes complètes enregistrées au lieu de 10")
    );
    // Honnêteté : une minute creuse (veille) reste refusée après la fermeture finale.
    let mut asleep = MinuteTracker::default();
    for entry in 1..=500_u64 {
        asleep.observe(entry, took, (entry - 1) * 419 / 499);
    }
    let sealed = campaign::seal_minutes(asleep, 500, Duration::from_secs(600));
    let why = p8e_campaign::compute_shortfall(&stats(sealed), 600).expect("veille refusée");
    assert!(why.contains("calcul interrompu"), "{why}");
}

fn harness_ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

// ------------------------------------------------------------------------------------------------ f1, f2

fn print_report(report: &campaign::Report, label: &str, seed: u64, seconds: u64) {
    let md = write_outputs(report, seed, seconds, label);
    eprintln!("{md}");
}

fn assert_report(report: &campaign::Report, seconds: u64) {
    assert_report_for(report, seconds, Formats::Both);
}

fn assert_report_for(report: &campaign::Report, seconds: u64, formats: Formats) {
    assert_eq!(report.violation, None, "violation");
    assert!(
        report.presenter_max <= harness::SLOW_LIMIT,
        "{:?}",
        report.presenter_max
    );
    let scenario = matches!(formats, Formats::Both | Formats::Only(Format::Scenario));
    let game = matches!(formats, Formats::Both | Formats::Only(Format::Game));
    let served = [
        ("scénario", &report.scenario, scenario),
        ("partie", &report.game, game),
    ];
    for (name, stats, _) in served.iter().filter(|(_, _, on)| *on) {
        assert!(
            stats.accepted >= MIN_ACCEPTED,
            "{name} : {} acceptées, {:?}",
            stats.accepted,
            stats.keys
        );
        assert!(
            stats.keys.len() > 3,
            "{name} : trop peu de clés atteintes {:?}",
            stats.keys
        );
    }
    assert!(
        !scenario || report.scenario_mutated_accepted >= 1,
        "aucun scénario muté accepté"
    );
    assert!(
        !game || report.game_mutated_accepted >= MIN_ACCEPTED,
        "{} parties mutées acceptées",
        report.game_mutated_accepted
    );
    assert_eq!(
        shortfalls_for(report, seconds, formats),
        Vec::<String>::new(),
        "calcul interrompu ?"
    );
}

#[test]
fn f1_u4_host_load_fuzz_smoke() {
    let rig = Rig::new("f1");
    let report = run_campaign(&rig, SMOKE_SEED, &Limit::Mutated(SMOKE_MUTATED));
    rig.finish();
    print_report(&report, "smoke", SMOKE_SEED, 0);
    assert!(report.scenario.entries >= SMOKE_MUTATED && report.game.entries >= SMOKE_MUTATED);
    assert_report(&report, 0);
}

#[test]
#[ignore = "campagne de 10 minutes (CA-72, ENF-19) ; voir la commande en tête du fichier"]
fn f2_u4_host_load_fuzz_ten_minutes() {
    let (seed, seconds) = (
        env_u64("PANDORA_FUZZ_SEED", 3),
        env_u64("PANDORA_FUZZ_SECONDS", 600),
    );
    let rig = Rig::new("f2");
    let report = run_campaign(&rig, seed, &Limit::Time(Duration::from_secs(seconds)));
    rig.finish();
    print_report(&report, "ten-minutes", seed, seconds);
    assert!(report.elapsed >= Duration::from_secs(seconds));
    assert_report(&report, seconds);
}

#[test]
fn f1s_a_single_format_campaign_sends_only_its_own_format() {
    let rig = Rig::new("f1s");
    for formats in [Formats::Only(Format::Scenario), Formats::Only(Format::Game)] {
        let report = run_campaign_for(&rig, SMOKE_SEED, &Limit::Mutated(40), formats);
        assert_eq!(report.violation, None);
        let (own, other) = match formats {
            Formats::Only(Format::Scenario) => (&report.scenario, &report.game),
            _ => (&report.game, &report.scenario),
        };
        assert!(own.entries >= 40, "{formats:?} : {} entrées", own.entries);
        assert_eq!(other.entries, 0, "{formats:?} : l'autre format est envoyé");
    }
    rig.finish();
}

/// CA-143 : une campagne d'un seul format pendant toute la durée.
fn single_format_campaign(formats: Formats, label: &str) {
    let (seed, seconds) = (
        env_u64("PANDORA_FUZZ_SEED", 3),
        env_u64("PANDORA_FUZZ_SECONDS", 600),
    );
    let rig = Rig::new(label);
    let report = run_campaign_for(
        &rig,
        seed,
        &Limit::Time(Duration::from_secs(seconds)),
        formats,
    );
    rig.finish();
    print_report(&report, label, seed, seconds);
    assert!(report.elapsed >= Duration::from_secs(seconds));
    assert_report_for(&report, seconds, formats);
}

#[test]
#[ignore = "campagne de 10 minutes (CA-143, ENF-19) ; voir la commande en tête du fichier"]
fn f2s_scenario_only_ten_minutes() {
    single_format_campaign(Formats::Only(Format::Scenario), "scenario-only-ten-minutes");
}

#[test]
#[ignore = "campagne de 10 minutes (CA-143, ENF-19) ; voir la commande en tête du fichier"]
fn f2g_game_only_ten_minutes() {
    single_format_campaign(Formats::Only(Format::Game), "game-only-ten-minutes");
}

// ------------------------------------------------------------------------------------------------ f3

fn parse_scenario(bytes: &[u8], name: &str) -> Scenario {
    let path = std::env::temp_dir().join(format!(
        "pandora-u4f-{}-{name}.pandora.json",
        std::process::id()
    ));
    std::fs::write(&path, bytes).unwrap();
    let read = read_file(&path, &registries(), &limits());
    let _ = std::fs::remove_file(&path);
    read.expect("scénario valide").0
}

/// Un monde différent de celui de l'hôte : la démo jouée 0,05 an seulement.
fn other_world(env: &Env) -> World {
    let mut w = env.world(2);
    play(&mut w, &load_script(&demo_path()), 0.05);
    w
}

#[test]
fn f3_a_mutated_but_valid_file_replaces_the_world_completely() {
    let rig = Rig::new("f3");
    let env = Env::load();

    // Scénario : export d'un autre monde, muté (métadonnée, réglage, masse de l'utilisateur), valide.
    let other = other_world(&env);
    let present = other.time_tdb_s();
    let exported = other
        .to_scenario(&p8b_common::meta(present))
        .expect("export");
    let mut doc: Value =
        serde_json::from_slice(&pandora_scenario::to_bytes(&exported).unwrap()).unwrap();
    doc["app_version"] = json!("mutated-9.9.9");
    doc["settings"]["warp_s_per_s"] = json!(3_600.0);
    doc["settings"]["paused"] = json!(true);
    let user = doc["events"]
        .as_array_mut()
        .and_then(|e| e.iter_mut().find(|e| e["origin"] == "User"))
        .expect("un événement de l'utilisateur");
    user["payload"]["mass_kg"] = json!(user["payload"]["mass_kg"].as_f64().unwrap() * 2.0);
    let bytes = serde_json::to_vec(&doc).unwrap();
    let scenario = parse_scenario(&bytes, "f3-s");
    let (mut direct, _) = import(&env, &scenario, 2);
    advance(&mut direct, scenario.present_tdb_s);
    let path = std::env::temp_dir().join(format!(
        "pandora-u4f-{}-f3.pandora.json",
        std::process::id()
    ));
    std::fs::write(&path, &bytes).unwrap();
    let notice = rig.send_and_wait(HostCommand::Import(path.clone()));
    let _ = std::fs::remove_file(&path);
    assert!(matches!(notice, HostNotice::Imported(_)), "{notice:?}");
    rig.settle();
    let hash = rig.host.state_hash();
    assert_eq!(
        hash,
        direct.state_hash(),
        "scénario muté : D7 égal à from_scenario direct, rejoué à la date"
    );
    assert_ne!(hash, rig.baseline.state_hash, "le monde a été remplacé");

    // Partie : un autre monde, en-tête muté, chargée par l'hôte.
    rig.restore();
    let other = other_world(&env);
    let game_meta = GameMeta {
        app_version: "0.0.0-fuzz".to_owned(),
        build_id: "fuzz-build".to_owned(),
        settings: Settings {
            solar_1pn: true,
            warp_s_per_s: 1.0,
            paused: true,
        },
        view: None,
    };
    let file = other.to_game(&game_meta).expect("partie");
    let original = pandora_scenario::save::to_bytes(&file).unwrap();
    let seed = GameSeed::new(original);
    let bytes = with_header_edit(&seed, |h| {
        h["app_version"] = json!("mutated-9.9.9");
        h["build_id"] = json!("another-build");
        h["settings"]["warp_s_per_s"] = json!(86_400.0);
    });
    let path = std::env::temp_dir().join(format!(
        "pandora-u4f-{}-f3.pandora-save",
        std::process::id()
    ));
    std::fs::write(&path, &bytes).unwrap();
    let parsed: SaveFile = read_save(&path).expect("partie mutée valide");
    assert_eq!(parsed.header.version, SAVE_VERSION);
    let build = env.build(2, SnapshotPolicy::default());
    let (direct, _) =
        World::from_game(registries(), &build, &parsed, harness_keys()).expect("direct");
    let notice = rig.send_and_wait(HostCommand::LoadGame(path.clone()));
    let _ = std::fs::remove_file(&path);
    assert!(matches!(notice, HostNotice::GameLoaded(_)), "{notice:?}");
    rig.settle();
    assert_eq!(
        rig.host.state_hash(),
        direct.state_hash(),
        "partie mutée : D7 égal à from_game direct"
    );
    assert_ne!(
        rig.host.state_hash(),
        rig.baseline.state_hash,
        "le monde a été remplacé"
    );
    rig.restore();
    rig.finish();
}

fn harness_keys() -> &'static [&'static str] {
    &[]
}

// ------------------------------------------------------------------------------------------------ f4

/// Trouvé par la campagne de 10 minutes (graine 3, entrée `game-m4286`) : `eps` de `Ias15Snapshot`
/// (section `nbody-ias15`, octets 33 à 41) décodé avec la seule condition `> 0`. Avec 1e-100, `World::from_game` ne rend
/// pas la main (1e-9 : 3 ms ; 1e-30 : 1,3 s ; le coût croît comme eps^(-1/7)). Attendu : refus
/// (`sim-invalid`) en moins de 10 s.
#[test]
fn f4_a_tiny_integrator_eps_does_not_hang_the_load() {
    use pandora_scenario::save::{SaveSection, parse_save};
    let rig = Rig::new("f4");
    let reference = rig.reference_bytes.clone();
    rig.finish();
    let mut file = parse_save(&reference).expect("référence");
    file.sections[0][33..41].copy_from_slice(&1.0e-100_f64.to_le_bytes());
    let old = file.header.sections[0].clone();
    file.header.sections[0] = SaveSection::describe(
        pandora_model::RegionId(old.region.0),
        &old.codec,
        old.codec_version,
        &file.sections[0],
    );
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let env = Env::load();
        let build = env.build(2, SnapshotPolicy::default());
        let refused = World::from_game(registries(), &build, &file, &[]).is_err();
        let _ = tx.send(refused);
    });
    match rx.recv_timeout(Duration::from_secs(10)) {
        Ok(refused) => assert!(refused, "un eps de 1e-100 doit être refusé"),
        Err(_) => panic!("World::from_game ne rend pas la main en 10 s (eps = 1e-100)"),
    }
}

/// Second défaut (campagne de 10 minutes, graine 3, entrées `game-m4286`, puis `game-m8568` après exclusion du
/// n° 1) : un SEUL bit retourné dans l'exposant du `gm` du corps 2 de l'intégrateur massif (section `nbody-ias15`, octet
/// 157, bit 3), SHA-256 recalculé. Le décodeur l'accepte ; `restore` rejoue la région jusqu'à l'instant du monde
/// (`NBodyRegion::advance_inner`, `produce_until`) et le pas IAS15 ne termine plus. Même famille que f4 : le rejeu du
/// chargement n'avait aucun budget de pas. Attendu : refus en moins de 10 s.
#[test]
fn f5_a_corrupted_body_mass_does_not_hang_the_load() {
    use pandora_scenario::save::{SaveSection, parse_save};
    let rig = Rig::new("f5");
    let reference = rig.reference_bytes.clone();
    rig.finish();
    let mut file = parse_save(&reference).expect("référence");
    let before = file.sections[0][157];
    file.sections[0][157] ^= 0x08;
    assert_ne!(before, file.sections[0][157]);
    let old = file.header.sections[0].clone();
    file.header.sections[0] = SaveSection::describe(
        pandora_model::RegionId(old.region.0),
        &old.codec,
        old.codec_version,
        &file.sections[0],
    );
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let env = Env::load();
        let build = env.build(2, SnapshotPolicy::default());
        let refused = World::from_game(registries(), &build, &file, &[]).is_err();
        let _ = tx.send(refused);
    });
    match rx.recv_timeout(Duration::from_secs(10)) {
        Ok(refused) => assert!(refused, "un gm corrompu doit être refusé"),
        Err(_) => panic!("World::from_game ne rend pas la main en 10 s (gm[2] corrompu)"),
    }
}

/// Entrée `game-m10352` de la campagne CA-72 officielle (graine 3, 33 299 octets), jouée par l'hôte réel. Le « blocage »
/// de 5,5 h consigné alors n'était pas un défaut du chargement : la machine était en veille S3 (06:27:41 à 11:51:47) et
/// le chien de garde (`Instant`) a vu 5,4 h d'un coup au réveil. Témoin de non-régression : cette entrée est refusée
/// (`save-section`, JSON de l'en-tête incomplet) en moins de 2 s, état de l'hôte intact.
#[test]
fn f6_the_m10352_input_is_refused_quickly_by_the_host() {
    let bytes = include_bytes!("fixtures/u4-game-m10352.pandora-save");
    let rig = Rig::new("f6");
    let outcome = rig
        .submit(Format::Game, bytes, "m10352")
        .expect("entrée traitée sans violation");
    assert!(!outcome.accepted, "{}", outcome.key);
    assert!(outcome.took < Duration::from_secs(2), "{:?}", outcome.took);
    assert_eq!(
        harness::observe(&rig.host).state_hash,
        rig.baseline.state_hash
    );
    rig.finish();
}

/// Rejoue seule l'entrée de partie la plus lente d'une campagne (CA-143, lot 1g) : `PANDORA_FUZZ_REPLAY_INPUT` désigne le fichier
/// (`slowest-game-input.bin`), `PANDORA_FUZZ_REPLAY_TIMES` le nombre de passes (5 par défaut). Écrit la durée et l'issue de
/// chaque passe ; sans la variable, ne fait rien. Lancé à la main sur une machine au repos.
#[test]
#[ignore = "mesure manuelle : PANDORA_FUZZ_REPLAY_INPUT=<fichier>"]
fn f7_replay_the_slowest_game_input_alone() {
    let Some(path) = std::env::var_os("PANDORA_FUZZ_REPLAY_INPUT") else {
        eprintln!("PANDORA_FUZZ_REPLAY_INPUT absente : rien à rejouer");
        return;
    };
    let times: usize = std::env::var("PANDORA_FUZZ_REPLAY_TIMES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(5);
    let bytes = std::fs::read(&path).expect("entrée à rejouer");
    let rig = Rig::new("f7");
    for pass in 1..=times {
        let outcome = rig
            .submit(Format::Game, &bytes, "slowest")
            .expect("entrée traitée sans violation");
        eprintln!(
            "REPLAY pass {pass} : {:.1} ms ; acceptée : {} ; issue : {}",
            harness_ms(outcome.took),
            outcome.accepted,
            outcome.key
        );
    }
    rig.finish();
}
