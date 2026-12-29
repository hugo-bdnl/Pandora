//! CA-167 (spec 005, lot 0 ; ENF-28 (1)) : des fichiers écrits par la version E1.2 restent lisibles, au bit près.
//!
//! Les fichiers de `tests/fixtures/e12/` sont FIGÉS. Ils ne se régénèrent pas pour faire passer ce test : un échec veut dire
//! que la lecture, le calcul ou `data/` a changé. Ils ont été produits au commit 5fe40e4 (code identique à E1.2, 56056d4),
//! depuis la racine, avec `F=crates/world/tests/fixtures/e12` :
//!
//! - scénario : `cargo run --locked --profile test -p pandora-sim-cli -- scenario export --data . --script $F/e12-script.json
//!   --testmasses sample --neutral-build --present-days 30 --out $F/e12-scenario.pandora.json` ;
//! - partie de démo : `... -- game demo --data . --set sample --out $F/e12-demo-meteor-moon-sample.pandora-save`
//!   (scénario livré `data/scenarios/demo-meteor-moon.pandora.json`) ;
//! - partie : `PANDORA_E12_OUT=<dossier absolu> cargo nextest run -p pandora-world --locked -E
//!   "test(=generate_the_e12_game)"` (même script, saisi à t0, enregistré à t0 + 30 j), puis copie dans `$F`.
//!
//! Contenu du script : masse de Jupiter modifiée, Europe retirée (puis retirée de nouveau : événement ignoré), astéroïde massif
//! créé près de Titan (système de Saturne dissous, puis fusion avec Titan), météore visé sur la Lune (impact), masse-test
//! modifiée, astéroïde massif créé (encore présent à l'enregistrement) ; trois événements planifiés après cette date
//! (création, modification, retrait).
//!
//! Hachages consignés : `World::state_hash` (instant et état des régions). Il ne couvre pas le magasin d'objets ni le
//! journal : la partie réenregistrée doit donc aussi rendre le même en-tête et les mêmes sections que le fichier lu.
//!
//! Non couvert : le jeu complet de 10 000 masses-tests (hors git ; même codec, échantillon de 18 ici).
//!
//! 2026-12-29 : empreintes relevées de nouveau, la DÉFINITION du hachage ayant changé (`pandora-nbody/4` : l'avance interne des
//! sous-systèmes au-delà de l'instant n'y entre plus). Résultats inchangés : les anciennes valeurs (commit 49d3738) passaient toutes avec le
//! même code et l'ancienne définition.

mod p8b_common;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use p8b_common::{Env, kind, limits, load_script, registries};
use pandora_model::galactic::solar_system_origin;
use pandora_model::{ObjectId, Selection};
use pandora_scenario::save::{SaveFile, SaveStatus, read_save, write_save};
use pandora_scenario::{Settings, ViewState, read_file};
use pandora_sim::constants::DAY_S;
use pandora_sim::to_hex;
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::{GameMeta, World};
use sha2::{Digest, Sha256};

const SCRIPT: &str = "e12-script.json";
const SCENARIO: &str = "e12-scenario.pandora.json";
const GAME: &str = "e12-game.pandora-save";
const DEMO: &str = "e12-demo-meteor-moon-sample.pandora-save";

const FROZEN_SHA256: [(&str, &str); 4] = [
    (
        SCRIPT,
        "a9f034fad2a2ee5050e4f347ee25a01c2a7841cff243f19b56db8434575cbafe",
    ),
    (
        SCENARIO,
        "00ecb14c9181c5e77d7ec1c4ca21f38813517981e8a5cf80a43242306852faf8",
    ),
    (
        GAME,
        "352f2fca535e7f6453f171d275d5d9fb766225f732e6ba1d3651087d469e27c5",
    ),
    (
        DEMO,
        "d822d3ac3df3ab4a04e5eca3e0f86cf78d0f5e1d771eebdd43ae7033fc65f418",
    ),
];

const T0_TDB_S: f64 = 820_497_600.0;
/// Date d'enregistrement de la partie et date présentée du scénario : t0 + 30 j.
const SAVED_TDB_S: f64 = T0_TDB_S + 30.0 * DAY_S;
/// Après le dernier événement planifié du script.
const END_TDB_S: f64 = T0_TDB_S + 50.0 * DAY_S;
/// Un jour après l'enregistrement de la partie de démo (822 204 000 s TDB).
const DEMO_END_TDB_S: f64 = 822_204_000.0 + DAY_S;

/// Partie et scénario à t0 + 30 j (le scénario rejoue la même histoire).
const HASH_SAVED: &str = "99ea9b15839c954a715b3a557058d59d0e58fc5a5f84bdee651ebc5f4c0f8bc2";
const HASH_END: &str = "2cf97e98ca0f9d0e4787d96ca1d87812a8bde84f86cb682c484cbd7756580a0b";
const HASH_DEMO_SAVED: &str = "d7dbd1de222cecfc2a55de4aff2ad3ea973f512abc47a418a53b61653c414023";
const HASH_DEMO_END: &str = "cf1d0680ccb6130cb1886a2449d95e4b5d2d1589067076fc66ecde3a6b188234";

const FIRST_CREATED: u64 = pandora_data::FIRST_RUNTIME_OBJECT_ID;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/e12")
        .join(name)
}

fn hash(world: &World) -> String {
    to_hex(world.state_hash())
}

/// Identifiants des catalogues français : la liste que le produit passe au chargement (`i18n::keys::ALL`), dont `world`
/// ne dépend pas (comme `u4_fuzz/harness.rs`).
fn interface_keys() -> BTreeSet<String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../i18n/locales/fr");
    let mut keys = BTreeSet::new();
    for entry in std::fs::read_dir(&dir).expect("catalogues français") {
        let path = entry.expect("entrée").path();
        if path.extension().is_some_and(|e| e == "ftl") {
            let text = std::fs::read_to_string(&path).expect("catalogue");
            keys.extend(
                text.lines()
                    .filter_map(|l| l.split_once(" ="))
                    .map(|(id, _)| id.to_owned()),
            );
        }
    }
    keys
}

/// Chargement par le chemin du produit : lecture bornée, clés de l'interface, aucun avertissement.
fn load_game(env: &Env, name: &str) -> (SaveFile, World) {
    let file = read_save(&fixture(name)).unwrap_or_else(|e| panic!("{name} : lecture : {e}"));
    let keys = interface_keys();
    let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
    let build = env.build(2, SnapshotPolicy::default());
    let (world, warnings) = World::from_game(registries(), &build, &file, &keys)
        .unwrap_or_else(|e| panic!("{name} : chargement : {e:?}"));
    assert!(warnings.is_empty(), "{name} : {warnings:?}");
    (file, world)
}

/// Le monde rechargé, réenregistré, rend le fichier lu : objets, journal, statuts, compteurs et état des régions.
fn assert_same_content(world: &World, file: &SaveFile, name: &str) {
    let h = &file.header;
    let again = world
        .to_game(&GameMeta {
            app_version: h.app_version.clone(),
            build_id: h.build_id.clone(),
            settings: h.settings,
            view: h.view,
        })
        .expect("réenregistrement");
    assert_eq!(again.header.store, h.store, "{name} : objets");
    assert_eq!(again.header.events, h.events, "{name} : journal");
    assert_eq!(again.header.statuses, h.statuses, "{name} : statuts");
    assert_eq!(again.header, file.header, "{name} : en-tête");
    assert_eq!(again.sections, file.sections, "{name} : sections");
}

#[test]
fn the_frozen_e12_files_are_unchanged() {
    for (name, expected) in FROZEN_SHA256 {
        let bytes = std::fs::read(fixture(name)).unwrap_or_else(|e| panic!("{name} : {e}"));
        let actual = to_hex(Sha256::digest(&bytes).into());
        assert_eq!(actual, expected, "{name} a été modifié (SHA-256)");
    }
}

#[test]
fn the_e12_game_loads_bit_identical_and_resumes() {
    let env = Env::load();
    let (file, mut world) = load_game(&env, GAME);
    assert_eq!(world.time_tdb_s(), SAVED_TDB_S);
    assert_eq!(hash(&world), HASH_SAVED, "état à l'enregistrement");
    assert_same_content(&world, &file, GAME);

    // Le fichier porte bien ce qu'il est censé protéger.
    let h = &file.header;
    let in_store = |id: u64| h.store.iter().any(|o| o.id == ObjectId(id));
    assert!(
        in_store(FIRST_CREATED + 2),
        "astéroïde massif créé, encore présent"
    );
    let count = |k: &str| h.events.iter().filter(|e| e.kind.0 == k).count();
    assert_eq!(
        count("impact"),
        2,
        "fusion avec Titan et impact sur la Lune"
    );
    assert_eq!(count("dissolve-subsystem"), 1, "système de Saturne dissous");
    assert!(!in_store(15), "Europe retirée");
    assert!(
        h.statuses
            .iter()
            .any(|s| matches!(s.status, SaveStatus::Skipped { .. })),
        "événement ignoré"
    );
    let applied = h.applied.expect("événements appliqués").epoch_tdb_s;
    assert!(applied <= SAVED_TDB_S);
    let pending = h.events.iter().filter(|e| e.epoch_tdb_s > SAVED_TDB_S);
    assert_eq!(pending.count(), 3, "événements planifiés");
    world.advance_to(END_TDB_S).expect("suite");
    assert_eq!(hash(&world), HASH_END, "après les événements planifiés");
    assert!(world.objects().get(ObjectId(FIRST_CREATED + 2)).is_none());
}

#[test]
fn the_e12_scenario_replays_to_the_recorded_hashes() {
    let env = Env::load();
    let (scenario, warnings) =
        read_file(&fixture(SCENARIO), &registries(), &limits()).expect("lecture du scénario");
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(scenario.present_tdb_s, SAVED_TDB_S);
    let build = env.build(2, SnapshotPolicy::default());
    let (mut world, warnings) =
        World::from_scenario(registries(), &build, &scenario, &mut |_| {}).expect("import");
    assert!(warnings.is_empty(), "{warnings:?}");

    world.advance_to(SAVED_TDB_S).expect("date présentée");
    assert_eq!(hash(&world), HASH_SAVED, "à la date présentée");
    // Objets et statuts du rejeu : ceux de la partie figée, écrite par E1.2 à la même date.
    let saved = read_save(&fixture(GAME)).expect("partie figée");
    let replayed = world
        .to_game(&GameMeta {
            app_version: saved.header.app_version.clone(),
            build_id: saved.header.build_id.clone(),
            settings: saved.header.settings,
            view: saved.header.view,
        })
        .expect("partie du rejeu");
    assert_eq!(replayed.header.store, saved.header.store, "objets");
    assert_eq!(replayed.header.statuses, saved.header.statuses, "statuts");

    world.advance_to(END_TDB_S).expect("suite");
    assert_eq!(hash(&world), HASH_END, "après les événements planifiés");
}

#[test]
fn the_e12_demo_game_loads_bit_identical_and_resumes() {
    let env = Env::load();
    let (file, mut world) = load_game(&env, DEMO);
    assert_eq!(hash(&world), HASH_DEMO_SAVED, "état à l'enregistrement");
    assert_same_content(&world, &file, DEMO);
    world.advance_to(DEMO_END_TDB_S).expect("suite");
    assert_eq!(hash(&world), HASH_DEMO_END, "un jour plus tard");
}

/// Recette de la partie figée. Sans `PANDORA_E12_OUT`, ne fait rien : ce test n'écrit jamais dans les fixtures.
#[test]
fn generate_the_e12_game() {
    let Some(out) = std::env::var_os("PANDORA_E12_OUT").map(PathBuf::from) else {
        return;
    };
    let env = Env::load();
    let mut world = env.world_at(T0_TDB_S, 1);
    for e in load_script(&fixture(SCRIPT)) {
        world
            .submit(kind(&e.kind), T0_TDB_S + e.offset_days * DAY_S, e.payload)
            .unwrap_or_else(|err| panic!("{} : {err:?}", e.kind));
    }
    world.advance_to(SAVED_TDB_S).expect("avance");
    let file = world
        .to_game(&GameMeta {
            app_version: "0.0.0".to_owned(),
            build_id: String::new(),
            settings: Settings {
                solar_1pn: true,
                warp_s_per_s: 86_400.0,
                paused: true,
            },
            view: Some(ViewState {
                target: Some(Selection::Object(ObjectId(FIRST_CREATED + 2))),
                camera: solar_system_origin(),
                orientation_xyzw: [0.0, 0.0, 0.0, 1.0],
            }),
        })
        .expect("partie");
    std::fs::create_dir_all(&out).expect("dossier de sortie");
    write_save(&out.join(GAME), &file).expect("écriture");
    println!("partie à +30 j : {}", hash(&world));
    world.advance_to(END_TDB_S).expect("suite");
    println!("à +50 j : {}", hash(&world));
}
