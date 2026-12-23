//! Lot 3f d'E1.2 (CA-144, EF-30 sur la scène E1.2) : les fichiers de démo régénérés portent des empreintes à jour.
//!
//! Le scénario `data/scenarios/demo-meteor-moon.pandora.json` est produit par `pandora-sim scenario export --script
//! crates/world/tests/fixtures/demo-meteor-moon.json --testmasses full --neutral-build`, la partie
//! `data/saves/demo-meteor-moon.pandora-save` (hors git, ADR-0027 point 11) par `pandora-sim game demo --set full`. Jamais
//! édités à la main. Le jeu complet de masses-tests et la partie sont hors git : absents, le test concerné ne joue pas et le dit.
//!
//! | Test | Contrôle |
//! |---|---|
//! | `the_demo_scenario_digests_are_the_current_files` | version E1.2 ; `data_digests` = empreintes des fichiers lus par le monde (`World::data_digests`), ni plus ni moins ; import sans avertissement |
//! | `the_demo_game_loads_without_digest_warning` | version E1.2 de la partie ; rechargement sur le jeu complet : aucun avertissement d'empreinte, date et pause de la démo ; durée de lecture et de rechargement imprimées |

mod p8b_common;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use p8b_common::{Env, limits, registries};
use pandora_data::testmasses::{TestMassSet, load_index_of};
use pandora_model::galactic::solar_system_origin;
use pandora_scenario::save::{SAVE_VERSION, read_save};
use pandora_scenario::{CURRENT_VERSION, read_file};
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::{SolarBuild, World, WorldConfig};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn full_build<'a>(
    env: &'a Env,
    full: &Arc<pandora_data::testmasses::TestMassIndex>,
) -> SolarBuild<'a> {
    SolarBuild {
        root: &env.root,
        ds: &env.ds,
        test_masses: Some(Arc::clone(full)),
        origin: solar_system_origin(),
        cfg: WorldConfig {
            snapshot_policy: SnapshotPolicy::default(),
            threads: 6,
        },
    }
}

/// Jeu complet et partie de démo sont hors git : leur absence est un échec si `PANDORA_REQUIRE_DEMO` est défini (recette).
fn require_demo(missing: &str) {
    assert!(
        std::env::var_os("PANDORA_REQUIRE_DEMO").is_none(),
        "{missing} absent et PANDORA_REQUIRE_DEMO défini : CA-144 non vérifiable"
    );
}

fn full_index(env: &Env) -> Option<Arc<pandora_data::testmasses::TestMassIndex>> {
    if !repo().join("data/testmasses/full/index.json").is_file() {
        require_demo("data/testmasses/full");
        eprintln!("e12_3f : jeu complet de masses-tests absent, test non joue");
        return None;
    }
    Some(Arc::new(
        load_index_of(&env.root, &env.ds.sources, TestMassSet::Full).expect("jeu complet"),
    ))
}

#[test]
fn the_demo_scenario_digests_are_the_current_files() {
    let env = Env::load();
    let Some(full) = full_index(&env) else { return };
    let (scenario, warnings) = read_file(
        &repo().join("data/scenarios/demo-meteor-moon.pandora.json"),
        &registries(),
        &limits(),
    )
    .expect("lecture de la démo");
    assert_eq!(scenario.version, CURRENT_VERSION, "scénario d'E1.2");
    assert!(warnings.is_empty(), "{warnings:?}");

    let mut saved: Vec<(String, [u8; 32])> = scenario
        .data_digests
        .iter()
        .map(|d| (d.path.clone(), d.sha256))
        .collect();
    saved.sort();
    for subsystem in [
        "data/bodies/subsystems.json",
        "data/ephemeris-subsystems/2026.json",
    ] {
        assert!(
            saved.iter().any(|(p, _)| p == subsystem),
            "{subsystem} absent des empreintes : scène d'E1.1"
        );
    }

    let (world, import_warnings) = World::from_scenario(
        registries(),
        &full_build(&env, &full),
        &scenario,
        &mut |_| {},
    )
    .expect("import");
    let mut current: Vec<(String, [u8; 32])> = world
        .data_digests()
        .iter()
        .map(|d| (d.path.clone(), d.sha256))
        .collect();
    current.sort();
    assert_eq!(
        saved, current,
        "empreintes du fichier de démo = fichiers lus par le monde : le régénérer par la commande de l'en-tête"
    );
    assert!(import_warnings.is_empty(), "{import_warnings:?}");
}

#[test]
fn the_demo_game_loads_without_digest_warning() {
    let env = Env::load();
    let path = repo().join("data/saves/demo-meteor-moon.pandora-save");
    let Some(full) = full_index(&env) else { return };
    if !path.is_file() {
        require_demo("data/saves/demo-meteor-moon.pandora-save");
        eprintln!(
            "e12_3f : partie de démo absente ({}), test non joue ; la generer par `pandora-sim game demo --set full`",
            path.display()
        );
        return;
    }
    let read = Instant::now();
    let file = read_save(&path).expect("une partie de démo d'E1.2 est lue");
    let read_s = read.elapsed().as_secs_f64();
    assert_eq!(file.header.version, SAVE_VERSION, "partie d'E1.2");
    assert!(file.header.settings.paused);
    assert_eq!(file.header.settings.warp_s_per_s, 3_600.0);
    assert!(file.header.events.is_empty(), "le tir est fait en direct");

    let load = Instant::now();
    let (world, warnings) =
        World::from_game(registries(), &full_build(&env, &full), &file, &[]).expect("rechargement");
    let load_s = load.elapsed().as_secs_f64();
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(world.time_tdb_s(), file.header.present_tdb_s);
    println!(
        "e12_3f : partie de demo {} octets, lecture {read_s:.2} s, rechargement {load_s:.2} s (profil de test)",
        std::fs::metadata(&path).expect("taille").len()
    );
}
