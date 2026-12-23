//! Lot 1g d'E1.2 (EF-46 (1) et (3), CA-140 volet monde, CA-141) : chaque fichier d'E1.1 gardé comme jeu de test est refusé
//! avec le motif `save-pre-moons` ou `scenario-pre-moons`, sans plantage, l'état courant de l'hôte intact (hachage D7 et
//! état observable égaux avant et après). Un fichier écrit par E1.2 porte une version distincte et n'est jamais refusé comme
//! antérieur aux lunes.
//!
//! Fichiers de `tests/fixtures/e11/`, produits par le binaire d'E1.1 (tag `e1.1`, `aea07f0`) sur l'échantillon de 18
//! masses-tests, jamais regénérés par ce dépôt :
//! - `e11-demo-meteor-moon.pandora-save` : `pandora-sim game demo --set sample` (l'ancienne partie de démo) ;
//! - `e11-game-ca23.pandora-save` : partie à +45 j du script `ca23-p6-script.json` (11 événements de l'utilisateur) ;
//! - `e11-scenario-ca23.pandora.json` : `pandora-sim scenario export` du même script, présent à +30 j ;
//! - `e11-demo-meteor-moon.pandora.json` : copie du scénario de démo livré (`data/scenarios/`) avant sa régénération (le fichier livré est désormais celui d'E1.2).
//!
//! Les textes FR et EN des clés `save-pre-moons` et `scenario-pre-moons` sont testés par `crates/app/tests/e12_3f_pre_moons_ui.rs`.
//!
//! | Test | Contrôle |
//! |---|---|
//! | `every_e11_file_is_refused_as_pre_moons_by_the_readers` | `read_save` et `read_file` : `PreMoons(1)`, clé typée, sans panique |
//! | `every_e11_file_is_refused_by_the_host_and_leaves_it_intact` | hôte réel : refus avec la clé attendue, état observable égal à la base, présentateur jamais bloqué |
//! | `an_e12_game_and_an_e12_scenario_are_never_refused_as_pre_moons` | CA-141 : versions distinctes, rechargement accepté |

#[allow(dead_code)]
#[path = "u4_fuzz/game_mutate.rs"]
mod game_mutate;
#[allow(dead_code)]
#[path = "u4_fuzz/harness.rs"]
mod harness;
mod p8b_common;

use std::path::{Path, PathBuf};

use harness::{Format, Rig, observe};
use p8b_common::{Env, limits, meta, registries};
use pandora_scenario::save::{SAVE_VERSION, SaveError, parse_save, read_save};
use pandora_scenario::{CURRENT_VERSION, ImportError, Settings, parse, read_file};
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::{GameMeta, World};

const GAMES: [&str; 2] = [
    "e11-demo-meteor-moon.pandora-save",
    "e11-game-ca23.pandora-save",
];
const SCENARIOS: [&str; 2] = [
    "e11-demo-meteor-moon.pandora.json",
    "e11-scenario-ca23.pandora.json",
];

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/e11")
        .join(name)
}

#[test]
fn every_e11_file_is_refused_as_pre_moons_by_the_readers() {
    for name in GAMES {
        let err = read_save(&fixture(name)).expect_err(name);
        assert_eq!(err, SaveError::PreMoons(1), "{name}");
        assert_eq!(err.message_key(), "save-pre-moons");
    }
    for name in SCENARIOS {
        let err = read_file(&fixture(name), &registries(), &limits()).expect_err(name);
        assert_eq!(err, ImportError::PreMoons(1), "{name}");
        assert_eq!(err.message_key(), "scenario-pre-moons");
    }
}

#[test]
fn every_e11_file_is_refused_by_the_host_and_leaves_it_intact() {
    let rig = Rig::new("e12-1g-pre-moons");
    for name in GAMES {
        let bytes = std::fs::read(fixture(name)).expect(name);
        let outcome = rig
            .submit(Format::Game, &bytes, name)
            .expect("aucune violation du banc");
        assert!(!outcome.accepted, "{name}");
        assert_eq!(outcome.key, "save-pre-moons", "{name}");
    }
    for name in SCENARIOS {
        let bytes = std::fs::read(fixture(name)).expect(name);
        let outcome = rig
            .submit(Format::Scenario, &bytes, name)
            .expect("aucune violation du banc");
        assert!(!outcome.accepted, "{name}");
        assert_eq!(outcome.key, "scenario-pre-moons", "{name}");
    }
    assert_eq!(observe(&rig.host), rig.baseline, "état de l'hôte");
    assert_eq!(observe(&rig.host).state_hash, rig.baseline.state_hash);
    rig.finish();
}

#[test]
fn an_e12_game_and_an_e12_scenario_are_never_refused_as_pre_moons() {
    let env = Env::load();
    let mut world = env.world(2);
    world
        .advance_to(p8b_common::t0() + 86_400.0)
        .expect("avance");
    let game_meta = GameMeta {
        app_version: "0.0.0-test".to_owned(),
        build_id: "test-build".to_owned(),
        settings: Settings {
            solar_1pn: true,
            warp_s_per_s: 1.0,
            paused: true,
        },
        view: None,
    };
    let file = world.to_game(&game_meta).expect("partie");
    assert_eq!(file.header.version, SAVE_VERSION);
    assert_ne!(file.header.version, 1);
    let bytes = pandora_scenario::save::to_bytes(&file).expect("octets");
    assert_eq!(bytes[8..12], SAVE_VERSION.to_le_bytes());
    parse_save(&bytes).expect("une partie d'E1.2 est lue");
    let (reloaded, _) = World::from_game(
        registries(),
        &env.build(2, SnapshotPolicy::default()),
        &file,
        &[],
    )
    .expect("rechargement");
    assert_eq!(reloaded.state_hash(), world.state_hash());

    let scenario = world
        .to_scenario(&meta(p8b_common::t0() + 86_400.0))
        .expect("export");
    assert_eq!(scenario.version, CURRENT_VERSION);
    assert_ne!(scenario.version, 1);
    let bytes = pandora_scenario::to_bytes(&scenario).expect("octets");
    let (read, _) = parse(&bytes, &registries(), &limits()).expect("un scénario d'E1.2 est lu");
    assert_eq!(read.version, CURRENT_VERSION);
}
