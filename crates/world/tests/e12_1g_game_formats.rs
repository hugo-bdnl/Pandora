//! Lot 1g d'E1.2 (CA-142, volet monde ; EF-31b (1) à (6), EF-46 (2)) : la partie instantanée sur la scène à 26 corps.
//!
//! | Test | Contrôle |
//! |---|---|
//! | `a_game_saved_after_a_dissolution_reloads_and_resumes_at_the_same_hash` | Saturne dissous (EF-21), jeu complet de 10 000 masses-tests : hachage D7 égal au chargement (1 et 6 fils) et après la suite |
//! | `a_game_with_a_moon_removed_from_one_system_only_reloads_to_the_same_hash` | Europe retirée de Jupiter, Saturne intact : les rangs d'origine de Jupiter seuls sortent de l'identité (remarque de l'architecte sur le hachage et le codec) |
//! | `a_typical_e12_game_fits_the_size_and_load_limits` | jeu complet, 10 corps ajoutés, une édition, une dissolution : taille <= 32 Mo, chargement <= 2 s, enregistrer, charger, enregistrer : mêmes octets |

mod e12_1d_common;

use e12_1d_common::{T0_TDB_S, hash_hex, product_world, real};
use pandora_data::testmasses::{TestMassSet, load_index_of};
use pandora_events::EventKind;
use pandora_model::galactic::solar_system_origin;
use pandora_model::{ObjectId, PropertyKey, RegionId};
use pandora_scenario::Settings;
use pandora_scenario::save::{MAX_SAVE_BYTES, SaveFile, to_bytes};
use pandora_sim::constants::{AU_M, DAY_S, GM_SUN_M3_PER_S2};
use pandora_sim::det_math::{cos, sin};
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::{GameMeta, SolarBuild, World, WorldConfig};
use serde_json::json;
use std::sync::Arc;
use std::time::Instant;

fn t(days: f64) -> f64 {
    T0_TDB_S + days * DAY_S
}

fn id_of(world: &World, name: &str) -> ObjectId {
    world
        .objects()
        .iter()
        .find(|o| o.name == name)
        .unwrap_or_else(|| panic!("corps {name}"))
        .id
}

fn quantity(world: &World, id: ObjectId, key: &str) -> f64 {
    world.objects().get(id).expect("objet").properties[&PropertyKey::new(key)].value_si
}

fn submit(world: &mut World, kind: &str, at_s: f64, payload: serde_json::Value) {
    world
        .submit(EventKind(kind.to_owned()), at_s, payload)
        .unwrap_or_else(|e| panic!("{kind} : {e:?}"));
}

/// Un astéroïde massif à 20 rayons de Titan, créé à `t(5)` : il dissout le système de Saturne (EF-21).
fn dissolve_saturn(world: &mut World) {
    let titan = id_of(world, "Titan");
    let radius = quantity(world, titan, "radius");
    submit(
        world,
        "spawn-body",
        t(5.0),
        json!({
            "object": pandora_data::FIRST_RUNTIME_OBJECT_ID, "kind": "asteroid", "name": "Intrus",
            "region": 0, "mass_kg": 2.0e16, "radius_m": 1.0e4,
            "trajectory": { "frame": "relative", "reference": titan.0, "state": {
                "position_m": [20.0 * radius, 0.0, 0.0], "velocity_m_per_s": [0.0, 0.0, 0.0] } },
        }),
    );
}

/// `n` astéroïdes massifs sur des orbites solaires circulaires de 2 à 4,5 au, créés à `at_s`.
fn add_asteroids(world: &mut World, n: u64, at_s: f64) {
    let sun = world.local_state_of(ObjectId(0), at_s).expect("Soleil");
    for k in 0..n {
        let a = (2.0 + 2.5 * k as f64 / n as f64) * AU_M;
        let phase = 0.9 * k as f64;
        let v = (GM_SUN_M3_PER_S2 / a).sqrt();
        submit(
            world,
            "spawn-body",
            at_s,
            json!({
                "object": pandora_data::FIRST_RUNTIME_OBJECT_ID + 1 + k, "kind": "asteroid",
                "name": format!("Ajout {k}"), "region": 0, "mass_kg": 2.0e16, "radius_m": 1.0e4,
                "trajectory": { "frame": "barycentric", "state": {
                    "position_m": [sun.position_m[0] + a * cos(phase), sun.position_m[1] + a * sin(phase), sun.position_m[2]],
                    "velocity_m_per_s": [sun.velocity_m_per_s[0] - v * sin(phase), sun.velocity_m_per_s[1] + v * cos(phase), sun.velocity_m_per_s[2]] } },
            }),
        );
    }
}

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

fn reload_file(file: &SaveFile, threads: usize) -> (World, f64) {
    let (root, ds) = real();
    let index = Arc::new(
        load_index_of(&root, &ds.sources, TestMassSet::Full)
            .expect("jeu complet data/testmasses/full/ requis : jamais de repli"),
    );
    let build = SolarBuild {
        root: &root,
        ds: &ds,
        test_masses: Some(index),
        origin: solar_system_origin(),
        cfg: WorldConfig {
            snapshot_policy: SnapshotPolicy::default(),
            threads,
        },
    };
    let registries = Arc::new(pandora_content::builtin().expect("registres livrés"));
    let begin = Instant::now();
    let (world, warnings) = World::from_game(registries, &build, file, &[]).expect("rechargement");
    let seconds = begin.elapsed().as_secs_f64();
    assert!(warnings.is_empty(), "{warnings:?}");
    (world, seconds)
}

/// Sauvegarde à `save_s`, rechargement (1 et 6 fils) : hachage égal au chargement, puis égal à la suite jusqu'à `end_s`.
fn assert_resumes(mut world: World, save_s: f64, end_s: f64) {
    world.advance_to(save_s).expect("avance");
    let file = world.to_game(&game_meta()).expect("partie");
    let saved = hash_hex(&world);
    let mut loaded: Vec<World> = [1, 6]
        .into_iter()
        .map(|threads| {
            let (loaded, _) = reload_file(&file, threads);
            assert_eq!(hash_hex(&loaded), saved, "à la charge, {threads} fils");
            loaded
        })
        .collect();
    world
        .advance_to(end_s)
        .expect("suite du monde non rechargé");
    let expected = hash_hex(&world);
    for (loaded, threads) in loaded.iter_mut().zip([1, 6]) {
        loaded.advance_to(end_s).expect("suite du rechargé");
        assert_eq!(hash_hex(loaded), expected, "après la suite, {threads} fils");
    }
}

#[test]
fn a_game_saved_after_a_dissolution_reloads_and_resumes_at_the_same_hash() {
    let mut world = product_world(true, true, 2);
    world.advance_to(t(5.0)).expect("avance");
    let live_before = world.live_subsystems(RegionId(0)).expect("sous-systèmes");
    dissolve_saturn(&mut world);
    world.advance_to(t(6.0)).expect("avance");
    assert_eq!(
        world.live_subsystems(RegionId(0)),
        Some(live_before - 1),
        "le système de Saturne est dissous"
    );
    assert_resumes(world, t(8.0), t(14.0));
}

#[test]
fn a_game_with_a_moon_removed_from_one_system_only_reloads_to_the_same_hash() {
    let mut world = product_world(true, true, 2);
    world.advance_to(t(5.0)).expect("avance");
    let europa = id_of(&world, "Europa");
    submit(
        &mut world,
        "remove-body",
        t(5.0),
        json!({ "object": europa.0 }),
    );
    world.advance_to(t(6.0)).expect("avance");
    assert!(world.objects().get(europa).is_none(), "Europe retirée");
    // Jupiter a perdu Europe (rangs d'origine hors identité), les autres systèmes sont intacts : le hachage les prend système par
    // système, le codec les écrit tous ; la lecture rend les mêmes rangs, donc le même hachage.
    assert_resumes(world, t(8.0), t(14.0));
}

#[test]
fn a_typical_e12_game_fits_the_size_and_load_limits() {
    let mut world = product_world(true, true, 2);
    world.advance_to(t(1.0)).expect("avance");
    add_asteroids(&mut world, 10, t(1.0));
    world.advance_to(t(5.0)).expect("avance");
    let jupiter = id_of(&world, "Jupiter");
    let gm = 1.2 * quantity(&world, jupiter, "gm");
    submit(
        &mut world,
        "modify-body",
        t(5.0),
        json!({ "object": jupiter.0, "properties": [
            { "key": "gm", "value_si": gm, "unit": "M3PerS2" } ] }),
    );
    dissolve_saturn(&mut world);
    world.advance_to(t(40.0)).expect("avance");
    let file = world.to_game(&game_meta()).expect("partie");
    let bytes = to_bytes(&file).expect("octets");
    println!(
        "partie typique d'E1.2 : {} octets (limite {MAX_SAVE_BYTES}), {} objets, {} événements",
        bytes.len(),
        file.header.store.len(),
        file.header.events.len()
    );
    assert!(bytes.len() as u64 <= MAX_SAVE_BYTES);
    let (loaded, seconds) = reload_file(&file, 2);
    println!("chargement : {seconds:.2} s (limite 2 s, mesure indicative)");
    assert!(seconds <= 2.0, "chargement de {seconds:.2} s");
    assert_eq!(hash_hex(&loaded), hash_hex(&world));
    let again = loaded.to_game(&game_meta()).expect("partie");
    assert_eq!(
        to_bytes(&again).expect("octets"),
        bytes,
        "enregistrer, charger, enregistrer : mêmes octets"
    );
}
