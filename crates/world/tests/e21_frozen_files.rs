//! CA-211 (spec 006, lot A0 ; ENF-29 (1), ENF-28) : des fichiers écrits par la version E2.1 restent lisibles, au bit près.
//!
//! Les fichiers de `tests/fixtures/e21/` sont FIGÉS. Ils ne se régénèrent pas pour faire passer ce test : un échec veut dire
//! que la lecture, le calcul ou `data/` a changé. Ils ont été produits au commit 19909be (code de `crates/*/src` et `data/`
//! identique à celui mesuré d'E2.1, `410166e`) par le test `generate_the_e21_files`, qui n'écrit rien sans
//! `PANDORA_E21_OUT` et n'écrase jamais un fichier :
//!
//! `PANDORA_E21_OUT=<dossier absolu vide> cargo nextest run -p pandora-world --locked -E "test(=generate_the_e21_files)"
//! --no-capture`
//!
//! - partie `e21-game.pandora-save` (t0 + 30 j) : étoile et planètes créées, valeurs déverrouillées, surface générée (graine
//!   saisie et graine tirée), astéroïde massif et météore créés, corps réels modifié et retiré, événement ignoré, impact passé
//!   sur la Lune, trois événements planifiés ;
//! - scénario `e21-scenario.pandora.json` : la même histoire, exportée au même instant (EF-31) ;
//! - système isolé `e21-isolated.pandora-save` (t0 + 30 j) : deux systèmes créés loin du Soleil, avec planètes.
//!
//! Hachages consignés : `World::state_hash` (instant, régions, objets). Il ne couvre ni la provenance ni le journal : la
//! partie réenregistrée doit donc aussi rendre le même en-tête et les mêmes sections que le fichier lu.
//!
//! Non couvert : le jeu complet de 10 000 masses-tests (hors git ; même codec, échantillon de 18 ici).
//!
//! 2026-12-29 : empreintes relevées de nouveau, la DÉFINITION du hachage ayant changé (`pandora-nbody/4` : l'avance interne des
//! sous-systèmes au-delà de l'instant n'y entre plus). Résultats inchangés : les anciennes valeurs (commit 49d3738) passaient toutes avec le
//! même code et l'ancienne définition.

mod e21_common;
mod p8b_common;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use e21_common::*;
use p8b_common::{Env, kind, limits, meta, registries, t0};
use pandora_model::galactic::solar_system_origin;
use pandora_model::{ObjectId, Provenance, Selection, keys};
use pandora_scenario::save::{SaveFile, SaveStatus, read_save, write_save};
use pandora_scenario::{Settings, ViewState, read_file, write_file};
use pandora_sim::constants::DAY_S;
use pandora_sim::to_hex;
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::{GameMeta, World};
use serde_json::json;
use sha2::{Digest, Sha256};

const GAME: &str = "e21-game.pandora-save";
const SCENARIO: &str = "e21-scenario.pandora.json";
const ISOLATED: &str = "e21-isolated.pandora-save";

const FROZEN_SHA256: [(&str, &str); 3] = [
    (
        GAME,
        "2d43ed401aef9bb14ed7cdcf2819b7c39a5f4cb7e09d053ebda4d446033127f7",
    ),
    (
        SCENARIO,
        "38fd2b93badda3900582b8dd296bb0bc260393006535fa6309b3ec0b36cf3694",
    ),
    (
        ISOLATED,
        "fcf5b3851cfa2b01f59eef2b5b4983ae339675346b82dd3fe6a514767935eda4",
    ),
];

/// Partie et scénario à t0 + 30 j, puis à t0 + 60 j (après les événements planifiés).
const HASH_GAME_SAVED: &str = "bf16e53d8acf4e24337ab9e497a410355060860bd18f7fca3af1b23afad9b60a";
const HASH_GAME_END: &str = "b1e3d5488359bda0e4b7c3ead66d7cbbba40b270282041dd6cf4fee2815bc262";
/// Système isolé à t0 + 30 j, puis un an plus tard.
const HASH_ISOLATED_SAVED: &str =
    "32fdb83b4d835c372d271019585411975f0367208a09bdfd36cd6279f9ebb5b9";
const HASH_ISOLATED_END: &str = "5e45610984908cd2d80511860e9adaee6af3ea2fc1a60fbfc5af4fa950380afa";

const T0_TDB_S: f64 = 820_497_600.0;
const SAVED_TDB_S: f64 = T0_TDB_S + 30.0 * DAY_S;
const GAME_END_TDB_S: f64 = T0_TDB_S + 60.0 * DAY_S;
const ISOLATED_END_TDB_S: f64 = SAVED_TDB_S + 365.25 * DAY_S;
/// Impact du météore visé sur la Lune.
const IMPACT_TDB_S: f64 = T0_TDB_S + 20.0 * DAY_S;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/e21")
        .join(name)
}

fn hash(world: &World) -> String {
    to_hex(world.state_hash())
}

/// Identifiants des catalogues français : la liste que le produit passe au chargement (comme `e12_frozen_files`).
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
fn load_game(env: &Env, name: &str, threads: usize) -> (SaveFile, World) {
    let file = read_save(&fixture(name)).unwrap_or_else(|e| panic!("{name} : lecture : {e}"));
    let keys = interface_keys();
    let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
    let build = env.build(threads, SnapshotPolicy::default());
    let (world, warnings) = World::from_game(registries(), &build, &file, &keys)
        .unwrap_or_else(|e| panic!("{name} : chargement : {e:?}"));
    assert!(warnings.is_empty(), "{name} : {warnings:?}");
    (file, world)
}

/// Le monde rechargé, réenregistré, rend le fichier lu : objets (provenances comprises), journal, statuts, compteurs et
/// état des régions.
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
fn the_frozen_e21_files_are_unchanged() {
    for (name, expected) in FROZEN_SHA256 {
        let bytes = std::fs::read(fixture(name)).unwrap_or_else(|e| panic!("{name} : {e}"));
        let actual = to_hex(Sha256::digest(&bytes).into());
        assert_eq!(actual, expected, "{name} a été modifié (SHA-256)");
    }
}

#[test]
fn the_e21_game_loads_bit_identical_and_resumes() {
    let env = Env::load();
    for threads in [1, 6] {
        let (file, mut world) = load_game(&env, GAME, threads);
        assert_eq!(world.time_tdb_s(), SAVED_TDB_S);
        assert_eq!(
            hash(&world),
            HASH_GAME_SAVED,
            "état à l'enregistrement, {threads} fils"
        );
        assert_same_content(&world, &file, GAME);
        assert_game_contents(&world, &file);
        world.advance_to(GAME_END_TDB_S).expect("suite");
        assert_eq!(
            hash(&world),
            HASH_GAME_END,
            "après les événements planifiés, {threads} fils"
        );
    }
}

/// La partie porte bien ce qu'elle est censée protéger.
fn assert_game_contents(world: &World, file: &SaveFile) {
    let h = &file.header;
    let count = |k: &str| h.events.iter().filter(|e| e.kind.0 == k).count();
    assert_eq!(count("impact"), 1, "impact passé sur la Lune");
    let (alpha, beta, gamma) = (
        id_of(world, "Alpha"),
        id_of(world, "Beta"),
        id_of(world, "Gamma"),
    );
    for name in ["Astéroïde", "Caillou"] {
        id_of(world, name);
    }
    for (id, key) in [
        (alpha, keys::RADIUS),
        (alpha, keys::EFFECTIVE_TEMPERATURE),
        (beta, keys::RADIUS),
        (beta, keys::BOND_ALBEDO),
    ] {
        assert!(
            pandora_content::creator::is_user_set(&rule(world, id, key)),
            "valeur déverrouillée {key}"
        );
    }
    for id in [beta, gamma] {
        assert!(
            matches!(rule(world, id, keys::SURFACE), Provenance::Generated { .. }),
            "surface générée"
        );
    }
    assert!(
        world.objects().iter().all(|o| o.name != "Europa"),
        "Europe retirée"
    );
    assert!(
        h.statuses
            .iter()
            .any(|s| matches!(s.status, SaveStatus::Skipped { .. })),
        "événement ignoré"
    );
    let pending = h.events.iter().filter(|e| e.epoch_tdb_s > SAVED_TDB_S);
    assert_eq!(pending.count(), 3, "événements planifiés");
}

#[test]
fn the_e21_scenario_replays_to_the_recorded_hashes() {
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
    assert_eq!(hash(&world), HASH_GAME_SAVED, "à la date présentée");
    world.advance_to(GAME_END_TDB_S).expect("suite");
    assert_eq!(
        hash(&world),
        HASH_GAME_END,
        "après les événements planifiés"
    );
}

#[test]
fn the_e21_isolated_system_loads_bit_identical_and_resumes() {
    let env = Env::load();
    for threads in [1, 6] {
        let (file, mut world) = load_game(&env, ISOLATED, threads);
        assert_eq!(world.time_tdb_s(), SAVED_TDB_S);
        assert_eq!(world.regions().len(), 3, "deux systèmes isolés");
        for name in ["Lointaine", "Delta", "Epsilon", "Jumelle", "Zeta"] {
            id_of(&world, name);
        }
        assert_eq!(
            hash(&world),
            HASH_ISOLATED_SAVED,
            "état à l'enregistrement, {threads} fils"
        );
        assert_same_content(&world, &file, ISOLATED);
        world.advance_to(ISOLATED_END_TDB_S).expect("suite");
        assert_eq!(hash(&world), HASH_ISOLATED_END, "un an plus tard");
    }
}

// ------------------------------------------------------------------------------------------------ génération

fn game_meta(target: ObjectId) -> GameMeta {
    GameMeta {
        app_version: "0.0.0".to_owned(),
        build_id: String::new(),
        settings: Settings {
            solar_1pn: true,
            warp_s_per_s: 86_400.0,
            paused: true,
        },
        view: Some(ViewState {
            target: Some(Selection::Object(target)),
            camera: solar_system_origin(),
            orientation_xyzw: [0.0, 0.0, 0.0, 1.0],
        }),
    }
}

fn submit(world: &mut World, kind_name: &str, day: f64, payload: serde_json::Value) {
    world
        .submit(kind(kind_name), T0_TDB_S + day * DAY_S, payload.clone())
        .unwrap_or_else(|e| panic!("{kind_name} {payload} : {e:?}"));
}

/// La partie d'un utilisateur d'E2.1, jouée jusqu'à t0 + 30 j.
// Valeur de la démo (`demo-meteor-moon.json`), écrite telle quelle dans le fichier figé : pas une constante mathématique.
#[allow(clippy::approx_constant)]
fn play_game(env: &Env) -> World {
    assert_eq!(T0_TDB_S, t0());
    let mut w = env.world(1);
    let (sun, earth, moon) = (id_of(&w, "Sun"), id_of(&w, "Earth"), id_of(&w, "Moon"));

    let alpha = star(
        "Alpha",
        0.5,
        orbital(sun, "ecliptic_j2000", elements(300.0 * AU, 0.1, 10.0, 30.0)),
    );
    let alpha = create(
        &mut w,
        with(
            alpha,
            json!({ "radius_m": 4.0e8, "effective_temperature_k": 4200.0,
                    "rotation_period_s": 2.0e6 }),
        ),
    );
    let beta = planet(
        "Beta",
        2.0 * MEARTH_KG,
        0.2,
        0.0,
        orbital(alpha, "ecliptic_j2000", elements(AU, 0.1, 2.0, 0.0)),
    );
    let beta = create(
        &mut w,
        with(
            beta,
            json!({ "radius_m": 9.0e6, "bond_albedo": 0.11, "obliquity_rad": 0.4,
                    "rotation_period_s": 9.0e4, "surface_seed": 424_242 }),
        ),
    );
    let gamma = planet(
        "Gamma",
        MEARTH_KG,
        0.0,
        0.0,
        orbital(sun, "ecliptic_j2000", elements(45.0 * AU, 0.05, 3.0, 90.0)),
    );
    create(&mut w, gamma);

    let jupiter = id_of(&w, "Jupiter");
    let gm = 1.1 * value(&w, jupiter, keys::GM);
    submit(
        &mut w,
        "modify-body",
        2.0,
        json!({ "object": jupiter.0, "properties": [property("gm", gm, "M3PerS2")] }),
    );
    let europa = id_of(&w, "Europa");
    submit(&mut w, "remove-body", 3.0, json!({ "object": europa.0 }));
    submit(&mut w, "remove-body", 4.0, json!({ "object": europa.0 }));
    submit(
        &mut w,
        "spawn-body",
        5.0,
        json!({ "object": PLACEHOLDER, "kind": "asteroid", "name": "Astéroïde", "region": 0,
            "mass_kg": 2.0e16, "radius_m": 1.0e4,
            "trajectory": { "frame": "relative", "reference": earth.0, "state": {
                "position_m": [0.3 * AU, 0.0, 0.0], "velocity_m_per_s": [0.0, 500.0, 0.0] } } }),
    );
    submit(
        &mut w,
        "spawn-body",
        6.0,
        json!({ "object": PLACEHOLDER, "kind": "meteor", "name": "Caillou", "region": 0,
            "mass_kg": 1.0e7, "radius_m": 10.0,
            "trajectory": { "frame": "relative", "reference": earth.0, "state": {
                "position_m": [1.0e9, 0.0, 0.0], "velocity_m_per_s": [0.0, 800.0, 100.0] } } }),
    );
    submit(
        &mut w,
        "spawn-body",
        10.0,
        json!({ "object": PLACEHOLDER, "kind": "meteor", "name": "Tir", "region": 0,
            "mass_kg": 12_566_370.614_359_172, "radius_m": 10.0,
            "trajectory": { "frame": "aimed", "target": moon.0, "impact_epoch_tdb_s": IMPACT_TDB_S,
                "impact_speed_m_per_s": 20_000.0, "arrival_direction": [0.3, -0.5, 0.8],
                "impact_parameter": 0.7071, "azimuth_rad": 1.0 } }),
    );
    w.advance_to(T0_TDB_S + 15.0 * DAY_S).expect("avance");
    submit(
        &mut w,
        "modify-body",
        16.0,
        json!({ "object": beta.0, "properties": [property("mass", 3.0 * MEARTH_KG, "Kg")] }),
    );

    let later = planet(
        "Plus tard",
        MEARTH_KG,
        0.5,
        0.0,
        orbital(sun, "ecliptic_j2000", elements(60.0 * AU, 0.0, 0.0, 0.0)),
    );
    submit(&mut w, "create-body", 40.0, later);
    submit(
        &mut w,
        "modify-body",
        45.0,
        json!({ "object": alpha.0, "properties": [property("gm", 0.6 * MSUN, "M3PerS2")] }),
    );
    submit(&mut w, "remove-body", 50.0, json!({ "object": beta.0 }));
    w.advance_to(SAVED_TDB_S).expect("date d'enregistrement");
    w
}

fn play_isolated(env: &Env) -> World {
    let mut w = env.world(1);
    submit(
        &mut w,
        "create-system",
        1.0,
        json!({ "name": "Lointaine", "mass_solar": 1.0 }),
    );
    submit(
        &mut w,
        "create-system",
        1.0,
        json!({ "name": "Jumelle", "mass_solar": 0.4, "longitude_rad": 2.0 }),
    );
    w.advance_to(T0_TDB_S + DAY_S).expect("avance");
    for (region, name, host, a_au) in [
        (1, "Delta", "Lointaine", 0.6),
        (1, "Epsilon", "Lointaine", 1.6),
        (2, "Zeta", "Jumelle", 0.3),
    ] {
        let host = id_of(&w, host);
        let body = planet(
            name,
            MEARTH_KG,
            0.1,
            0.0,
            orbital(host, "ecliptic_j2000", elements(a_au * AU, 0.05, 1.0, 45.0)),
        );
        create(
            &mut w,
            with(body, json!({ "region": region, "bond_albedo": 0.25 })),
        );
    }
    w.advance_to(SAVED_TDB_S).expect("date d'enregistrement");
    w
}

/// Recette des fichiers figés. Sans `PANDORA_E21_OUT`, ne fait rien : ce test n'écrit jamais dans les fixtures.
#[test]
fn generate_the_e21_files() {
    let Some(out) = std::env::var_os("PANDORA_E21_OUT").map(PathBuf::from) else {
        return;
    };
    std::fs::create_dir_all(&out).expect("dossier de sortie");
    for name in [GAME, SCENARIO, ISOLATED] {
        assert!(!out.join(name).exists(), "{name} existe : jamais réécrit");
    }
    let env = Env::load();

    let mut game = play_game(&env);
    let file = game
        .to_game(&game_meta(id_of(&game, "Beta")))
        .expect("partie");
    write_save(&out.join(GAME), &file).expect("écriture");
    let scenario = game.to_scenario(&meta(SAVED_TDB_S)).expect("export");
    write_file(&out.join(SCENARIO), &scenario).expect("écriture");
    println!("HASH_GAME_SAVED = {}", hash(&game));
    game.advance_to(GAME_END_TDB_S).expect("suite");
    println!("HASH_GAME_END = {}", hash(&game));

    let mut isolated = play_isolated(&env);
    let file = isolated
        .to_game(&game_meta(id_of(&isolated, "Delta")))
        .expect("partie");
    write_save(&out.join(ISOLATED), &file).expect("écriture");
    println!("HASH_ISOLATED_SAVED = {}", hash(&isolated));
    isolated.advance_to(ISOLATED_END_TDB_S).expect("suite");
    println!("HASH_ISOLATED_END = {}", hash(&isolated));

    for name in [GAME, SCENARIO, ISOLATED] {
        let bytes = std::fs::read(out.join(name)).expect("relecture");
        println!(
            "{name} : {} octets, SHA-256 {}",
            bytes.len(),
            to_hex(Sha256::digest(&bytes).into())
        );
    }
}
