//! Lot P8f : fichier de démo EF-30 `data/scenarios/demo-meteor-moon.pandora.json` (plan-p8.md § 2.6 et § P8f).
//!
//! | Test | Critère |
//! |---|---|
//! | `p8f_demo_file_parses_with_one_user_event` | f1 : version 1, `t0` = 820 497 600, jeu `full`, un `spawn-body` visé, 0 `Simulation`, `build_id` vide |
//! | `p8f_demo_file_roundtrips_on_the_sample` | f2 : jeu `sample` en mémoire, deux imports, 0,1 an, un impact, hachages égaux entre eux et à la lecture directe |
//! | `p8f_import_size_indicative` | mesure indicative § 6.4 (`#[ignore]`, release) : `parse` d'un fichier de 10 000 événements et de 5 Mo, `from_envelopes`, `with_event_log`, médiane de 5 |
//! | `p8f_demo_file_matches_its_regeneration_on_the_full_set` | f3 (`#[ignore]`, jeu complet) : octets du fichier = sortie de la commande `scenario export --neutral-build` ; import sans avertissement |
//!
//! Le fichier est produit par la commande, jamais édité à la main :
//! `pandora-sim scenario export --script crates/world/tests/fixtures/demo-meteor-moon.json --testmasses full
//! --neutral-build --out data/scenarios/demo-meteor-moon.pandora.json`.
//! f3 refait en processus ce que fait `scenario_cmd::export` (monde à T0, entrées saisies à T0, `to_scenario` avec les
//! réglages de la CLI, `write_file`) : `world` ne dépend pas de `sim-cli`.

mod p8b_common;

use std::path::PathBuf;
use std::sync::Arc;

use p8b_common::*;
use pandora_data::testmasses::{TestMassSet, load_index_of};
use pandora_events::EventOrigin;
use pandora_model::galactic::solar_system_origin;
use pandora_scenario::{
    CURRENT_VERSION, ImportWarning, Scenario, Settings, TestMassSetName, write_file,
};
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::{ScenarioMeta, SolarBuild, World, WorldConfig};

const DEMO_T0_TDB_S: f64 = 820_497_600.0;

fn demo_file() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../data/scenarios/demo-meteor-moon.pandora.json")
}

fn read_demo() -> (Scenario, Vec<ImportWarning>) {
    pandora_scenario::read_file(&demo_file(), &registries(), &limits()).expect("lecture de la démo")
}

/// f1
#[test]
#[ignore = "lot 3f : démo à régénérer"]
fn p8f_demo_file_parses_with_one_user_event() {
    let (s, warnings) = read_demo();
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(s.version, CURRENT_VERSION);
    assert_eq!(s.t0_tdb_s, DEMO_T0_TDB_S);
    assert_eq!(s.present_tdb_s, DEMO_T0_TDB_S);
    assert_eq!(s.test_mass_set, Some(TestMassSetName::Full));
    assert!(s.build_id.is_empty(), "fichier lié à aucun build");
    assert_eq!(s.events.len(), 1);
    let e = &s.events[0];
    assert_eq!(e.kind.0, "spawn-body");
    assert_eq!(e.origin, EventOrigin::User);
    assert_eq!(e.payload["trajectory"]["frame"], "aimed", "visée");
    assert_eq!(e.payload["trajectory"]["target"], 4);
    let simulation = s
        .events
        .iter()
        .filter(|e| e.origin == EventOrigin::Simulation)
        .count();
    assert_eq!(
        simulation, 0,
        "aucun impact écrit : il est détecté au rejeu"
    );
}

/// Fichiers lus par le monde d'E1.2 (lot 1a) que le fichier de démo, écrit en E1.1, ne liste pas : leur empreinte est
/// signalée comme différente jusqu'à la régénération du scénario (lot 1g, qui exige le jeu complet de masses-tests).
const E12_SUBSYSTEM_FILES: [&str; 3] = [
    "data/bodies/subsystems.json",
    "data/ephemeris-subsystems/2025.json",
    "data/ephemeris-subsystems/2026.json",
];

/// f2
#[test]
#[ignore = "lot 3f : démo à régénérer"]
fn p8f_demo_file_roundtrips_on_the_sample() {
    let env = Env::load();
    let (mut scenario, _) = read_demo();
    scenario.test_mass_set = Some(TestMassSetName::Sample);

    let (mut a, warnings_a) = import(&env, &scenario, 2);
    let (mut b, warnings_b) = import(&env, &scenario, 6);
    for warnings in [&warnings_a, &warnings_b] {
        let mut paths: Vec<&str> = warnings
            .iter()
            .map(|w| match w {
                ImportWarning::DataDigestMismatch { path } => path.as_str(),
                other => panic!("avertissement inattendu : {other:?}"),
            })
            .collect();
        paths.sort_unstable();
        assert!(
            !paths.is_empty()
                && paths
                    .iter()
                    .all(|p| p.contains("testmasses/") || E12_SUBSYSTEM_FILES.contains(p)),
            "seuls les fichiers de masses-tests et de sous-systèmes d'E1.2 diffèrent : {paths:?}"
        );
        // Écart au plan (« exactement testmasses/full/* ») : la comparaison par chemin est symétrique, donc les deux
        // fichiers du jeu complet (absents du monde) ET les deux de l'échantillon (absents du fichier) sont signalés.
        assert_eq!(
            paths,
            [
                "data/bodies/subsystems.json",
                "data/ephemeris-subsystems/2025.json",
                "data/ephemeris-subsystems/2026.json",
                "data/testmasses/2026.bin",
                "data/testmasses/full/2026.bin",
                "data/testmasses/full/index.json",
                "data/testmasses/index.json"
            ]
        );
    }
    assert_eq!(warnings_a, warnings_b);

    let reports_a = advance(&mut a, years(0.1)).reports;
    let reports_b = advance(&mut b, years(0.1)).reports;
    assert_eq!(simulation_events(&a, "impact").len(), 1, "un impact");
    assert_same_world(&a, &b, "f2 deux imports");
    assert_eq!(
        simulation_signatures(&a, &reports_a),
        simulation_signatures(&b, &reports_b)
    );

    // Exécution directe, comme `pandora-sim events --script <démo> --years 0.1`.
    let mut direct = env.world(2);
    let played = play(&mut direct, &load_script(&demo_path()), 0.1);
    assert_eq!(simulation_events(&direct, "impact").len(), 1);
    assert_same_world(&direct, &a, "f2 import contre exécution directe");
    assert_eq!(
        simulation_signatures(&direct, &played.reports),
        simulation_signatures(&a, &reports_a)
    );
    println!("f2 hachage {}", pandora_sim::to_hex(a.state_hash()));
}

/// f3
#[test]
#[ignore = "jeu complet : cargo nextest run -p pandora-world --locked --release --run-ignored ignored-only -E 'test(p8f_demo_file_matches)'"]
fn p8f_demo_file_matches_its_regeneration_on_the_full_set() {
    let env = Env::load();
    let full = Arc::new(
        load_index_of(&env.root, &env.ds.sources, TestMassSet::Full).expect("jeu complet"),
    );
    let build = SolarBuild {
        root: &env.root,
        ds: &env.ds,
        test_masses: Some(Arc::clone(&full)),
        origin: solar_system_origin(),
        cfg: WorldConfig {
            snapshot_policy: SnapshotPolicy::default(),
            threads: 6,
        },
    };
    let mut world =
        World::new_solar(registries(), &build, DEMO_T0_TDB_S, &mut |_| {}).expect("monde");
    submit_all_at_t0(&mut world, &load_script(&demo_path()));
    let meta = ScenarioMeta {
        app_version: env!("CARGO_PKG_VERSION").to_owned(),
        build_id: String::new(),
        present_tdb_s: DEMO_T0_TDB_S,
        settings: Settings {
            solar_1pn: true,
            warp_s_per_s: 1.0,
            paused: true,
        },
        view: None,
    };
    let regenerated = TempFile::new("f3");
    write_file(&regenerated.0, &world.to_scenario(&meta).expect("export")).expect("écriture");
    let (committed, fresh) = (
        std::fs::read(demo_file()).expect("fichier versionné"),
        std::fs::read(&regenerated.0).expect("régénération"),
    );
    assert!(
        committed == fresh,
        "le fichier de démo est périmé : le régénérer par la commande de l'en-tête"
    );

    let (scenario, warnings) = read_demo();
    let (imported, import_warnings) =
        World::from_scenario(registries(), &build, &scenario, &mut |_| {}).expect("import");
    assert!(
        warnings.is_empty() && import_warnings.is_empty(),
        "{warnings:?} {import_warnings:?}"
    );
    assert_eq!(imported.time_tdb_s(), DEMO_T0_TDB_S);
}

fn median_ms(mut samples: Vec<f64>) -> f64 {
    samples.sort_by(f64::total_cmp);
    samples[samples.len() / 2]
}

/// Médiane de 5 exécutions de `f`, en millisecondes.
fn timed_median_ms(mut f: impl FnMut()) -> f64 {
    median_ms(
        (0..5)
            .map(|_| {
                let start = std::time::Instant::now();
                f();
                start.elapsed().as_secs_f64() * 1e3
            })
            .collect(),
    )
}

/// Mesure indicative du plan § 6.4 : chaque opération rend en moins d'une seconde (repère, pas un critère de test).
#[test]
#[ignore = "mesure en release : cargo nextest run -p pandora-world --locked --release --run-ignored ignored-only -E 'test(p8f_import_size_indicative)' --no-capture"]
fn p8f_import_size_indicative() {
    use pandora_events::{EventEnvelope, EventLog};
    use pandora_model::EventId;
    let env = Env::load();
    let mut scenario = env.world(2).to_scenario(&meta(t0())).expect("export");
    scenario.events = (0..10_000_u64)
        .map(|i| EventEnvelope {
            id: EventId(i + 1),
            seq: i + 1,
            epoch_tdb_s: t0() + (i + 1) as f64 * 600.0,
            kind: kind("modify-body"),
            schema_version: 1,
            origin: EventOrigin::User,
            payload: serde_json::json!({"object": 12, "properties": [{"key": "mass", "value_si": 1.0e20 + i as f64, "unit": "Kg"}]}),
        })
        .collect();
    let bytes = pandora_scenario::to_bytes(&scenario).expect("octets");
    let mut padded = bytes.clone();
    padded.resize(pandora_scenario::MAX_BYTES as usize, b' ');
    let (reg, lim) = (registries(), limits());
    let parse_events =
        timed_median_ms(|| drop(pandora_scenario::parse(&bytes, &reg, &lim).expect("parse")));
    let parse_5mb =
        timed_median_ms(|| drop(pandora_scenario::parse(&padded, &reg, &lim).expect("parse 5 Mo")));
    let envelopes = timed_median_ms(|| {
        drop(EventLog::from_envelopes(scenario.events.clone()).expect("journal"))
    });
    let import = timed_median_ms(|| drop(import(&env, &scenario, 2)));
    let log = EventLog::from_envelopes(scenario.events.clone()).expect("journal");
    let mut worlds: Vec<World> = (0..5).map(|_| env.world(2)).collect();
    let with_log = median_ms(
        worlds
            .drain(..)
            .map(|world| {
                let start = std::time::Instant::now();
                drop(world.with_event_log(log.clone()).expect("journal"));
                start.elapsed().as_secs_f64() * 1e3
            })
            .collect(),
    );
    println!(
        "b12 fichier de 10 000 événements : {} octets ; fichier rempli : {} octets",
        bytes.len(),
        padded.len()
    );
    println!("b12 parse (10 000 événements) : {parse_events:.3} ms");
    println!("b12 parse (5 Mo) : {parse_5mb:.3} ms");
    println!("b12 EventLog::from_envelopes (10 000) : {envelopes:.3} ms");
    println!("b12 World::with_event_log (10 000, monde déjà construit) : {with_log:.3} ms");
    println!("b12 World::from_scenario (construction + 10 000 événements) : {import:.3} ms");
    for ms in [parse_events, parse_5mb, envelopes, import, with_log] {
        assert!(ms < 1000.0, "{ms} ms");
    }
}
