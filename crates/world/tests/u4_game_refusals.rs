//! Lot U4j (ADR-0027, A-43) : ce que `World::from_game` refuse, et ce qu'il garde.
//!
//! | Test | Critère |
//! |---|---|
//! | `r1_unknown_store_field_is_refused_at_read` | champ inconnu d'un objet du magasin : refus de lecture (`Object`) |
//! | `r2_unknown_codec_is_refused` | `save-section` (codec) |
//! | `r3_wrong_test_mass_set_is_refused` | `world-save-mismatch` (`test-mass-set`) |
//! | `r4_unknown_message_key_is_refused` | clé de message d'un statut hors de la liste connue |
//! | `r5_journal_missing_a_creating_event_is_refused` | l'objet cite un événement absent du journal |
//! | `r6_runtime_object_counter_is_kept_after_removals` | `next_runtime_object_id` du fichier, jamais abaissé |
//! | `r7_corrupt_region_section_is_refused` | octets de reste, troncature : refus, jamais de panique |
//! | `j11_refusals_leave_the_host_intact` | plan U4 j11, hôte réel (`Rig` de `u4_fuzz/harness.rs`) : treize refus (tronquée, version 99, SHA-256, compteurs, événement de simulation après `applied`, `Modified` sans événement, objet hors `locals`, NaN dans une section au SHA recalculé, plus de 32 Mo) : clé attendue ; `state_hash`, dates, pause, vitesse, journal et `imported_view` inchangés |

#[allow(dead_code)]
#[path = "u4_fuzz/game_mutate.rs"]
mod game_mutate;
#[allow(dead_code)]
#[path = "u4_fuzz/harness.rs"]
mod harness;
mod p8b_common;

use p8b_common::*;
use pandora_scenario::Settings;
use pandora_scenario::TestMassSetName;
use pandora_scenario::save::{SaveFile, SaveHeader, SaveSection, SaveStatus};
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::{GameMeta, World, WorldError};

fn game_meta() -> GameMeta {
    GameMeta {
        app_version: "0.0.0-test".to_owned(),
        build_id: "test-build".to_owned(),
        settings: Settings {
            solar_1pn: true,
            warp_s_per_s: 1.0,
            paused: true,
        },
        view: None,
    }
}

fn good_file(env: &Env) -> SaveFile {
    let mut w = env.world(2);
    play(&mut w, &load_script(&ca23_path()), 1.2);
    w.to_game(&game_meta()).expect("partie")
}

fn load(env: &Env, file: &SaveFile) -> Result<World, WorldError> {
    let build = env.build(2, SnapshotPolicy::default());
    World::from_game(registries(), &build, file, &[]).map(|(w, _)| w)
}

#[test]
fn r1_unknown_store_field_is_refused_at_read() {
    let env = Env::load();
    let file = good_file(&env);
    let mut header = serde_json::to_value(&file.header).unwrap();
    header["store"][0]
        .as_object_mut()
        .unwrap()
        .insert("surprise".to_owned(), serde_json::json!(1));
    let read = serde_json::from_value::<SaveHeader>(header);
    assert!(read.is_err(), "un champ inconnu doit être refusé");
}

#[test]
fn r2_unknown_codec_is_refused() {
    let env = Env::load();
    let mut file = good_file(&env);
    let old = &file.header.sections[0];
    file.header.sections[0] = SaveSection::describe(
        pandora_model::RegionId(old.region.0),
        "nbody-future",
        1,
        &file.sections[0],
    );
    let err = load(&env, &file).err().expect("refus");
    assert_eq!(err.message_key(), "save-section");
    assert_eq!(
        err.message_args(),
        vec![("what".to_owned(), "codec".to_owned())]
    );
}

#[test]
fn r3_wrong_test_mass_set_is_refused() {
    let env = Env::load();
    let mut file = good_file(&env);
    file.header.test_mass_set = Some(TestMassSetName::Full);
    let err = load(&env, &file).err().expect("refus");
    assert_eq!(err.message_key(), "world-save-mismatch");
}

#[test]
fn r4_unknown_message_key_is_refused() {
    let env = Env::load();
    let mut file = good_file(&env);
    let status = file.header.statuses.first_mut().expect("un statut");
    status.status = SaveStatus::Skipped {
        key: "not-a-registered-key".to_owned(),
        args: Vec::new(),
    };
    assert!(load(&env, &file).is_err());
}

#[test]
fn r5_journal_missing_a_creating_event_is_refused() {
    let env = Env::load();
    let mut file = good_file(&env);
    let creator = file.header.creations.first().expect("une création").event;
    file.header.events.retain(|e| e.id != creator);
    file.header.statuses.retain(|s| s.event != creator);
    file.header.creations.retain(|c| c.event != creator);
    assert!(load(&env, &file).is_err(), "provenance orpheline");
}

#[test]
fn r6_runtime_object_counter_is_kept_after_removals() {
    let env = Env::load();
    let mut live = env.world(2);
    play(&mut live, &load_script(&ca23_path()), 1.2);
    let counter = live.next_runtime_object_id();
    let file = live.to_game(&game_meta()).expect("partie");
    assert_eq!(file.header.next_runtime_object_id, counter);
    let resumed = load(&env, &file).expect("chargement");
    assert_eq!(resumed.next_runtime_object_id(), counter);
}

#[test]
fn r7_corrupt_region_section_is_refused() {
    let env = Env::load();
    let file = good_file(&env);
    let describe = |f: &mut SaveFile| {
        let old = f.header.sections[0].clone();
        f.header.sections[0] = SaveSection::describe(
            pandora_model::RegionId(old.region.0),
            &old.codec,
            old.codec_version,
            &f.sections[0],
        );
    };
    let mut trailing = file.clone();
    trailing.sections[0].push(0);
    describe(&mut trailing);
    assert!(load(&env, &trailing).is_err(), "octet de reste");
    let mut truncated = file.clone();
    let half = truncated.sections[0].len() / 2;
    truncated.sections[0].truncate(half);
    describe(&mut truncated);
    assert!(load(&env, &truncated).is_err(), "section tronquée");
    // Chaque octet de la section, retourné un à un sur un échantillon : jamais de panique.
    let len = file.sections[0].len();
    for at in (0..len).step_by(len / 97 + 1) {
        let mut flipped = file.clone();
        flipped.sections[0][at] ^= 0x5a;
        describe(&mut flipped);
        let _ = load(&env, &flipped);
    }
}

// ------------------------------------------------------------------------------------------------------------ j11

/// Plan U4 j11, hôte réel. Chaque fichier est envoyé par `LoadGame` ; `Rig::submit` contrôle après le refus que
/// `state_hash`, date du monde, date présentée, pause, vitesse, journal, `imported_view` et limite d'historique sont
/// ceux de la base, et que la clé de refus est une clé de l'interface. Une partie valide, en tête, prouve que le banc
/// accepte ce qu'il doit accepter.
#[test]
fn j11_refusals_leave_the_host_intact() {
    use game_mutate::{GameSeed, with_header_edit};
    use harness::{Format, Rig};
    use serde_json::{Value, json};

    let rig = Rig::new("j11");
    let seed = GameSeed::new(rig.reference_bytes.clone());
    let good = seed.bytes.clone();
    let header: Value = serde_json::to_value(
        pandora_scenario::save::parse_save(&good)
            .expect("référence")
            .header,
    )
    .expect("en-tête");
    let events = header["events"].as_array().expect("journal").len();
    assert!(events >= 1, "la base porte un événement de l'utilisateur");

    let mut cases: Vec<(&str, Vec<u8>, &str)> = Vec::new();
    cases.push((
        "truncated-half",
        good[..good.len() / 2].to_vec(),
        "save-section",
    ));
    let mut bad = good.clone();
    bad[8..12].copy_from_slice(&99_u32.to_le_bytes());
    cases.push(("container-version-99", bad, "save-version-unsupported"));
    cases.push((
        "header-version-99",
        with_header_edit(&seed, |h| h["version"] = json!(99)),
        "save-version-unsupported",
    ));
    let mut bad = good.clone();
    let last = bad.len() - 1;
    bad[last] ^= 0xff;
    cases.push(("wrong-section-sha", bad, "save-section"));
    for counter in ["next_event_id", "next_seq", "next_runtime_object_id"] {
        cases.push((
            counter,
            with_header_edit(&seed, |h| h[counter] = json!(0)),
            "save-invalid",
        ));
    }
    cases.push((
        "simulation-event-after-applied",
        with_header_edit(&seed, |h| {
            let mut extra = h["events"][0].clone();
            extra["id"] = json!(h["next_event_id"].as_u64().unwrap());
            extra["seq"] = json!((1_u64 << 63) + 7);
            extra["origin"] = json!("Simulation");
            extra["epoch_tdb_s"] = json!(h["present_tdb_s"].as_f64().unwrap() + 1.0e3);
            h["events"].as_array_mut().unwrap().push(extra);
        }),
        "save-invalid",
    ));
    cases.push((
        "modified-citing-an-absent-event",
        with_header_edit(&seed, |h| {
            let quantity = h["store"][0]["properties"]
                .as_object()
                .unwrap()
                .values()
                .next()
                .unwrap()
                .clone();
            let mut modified = quantity.clone();
            modified["provenance"] = json!({ "Modified": {
                "event": 987_654, "original": { "Quantity": quantity } } });
            let key = h["store"][0]["properties"]
                .as_object()
                .unwrap()
                .keys()
                .next()
                .unwrap()
                .clone();
            h["store"][0]["properties"][key] = modified;
        }),
        "world-save-provenance",
    ));
    cases.push((
        "object-missing-from-store-in-locals",
        with_header_edit(&seed, |h| {
            h["locals"][0]
                .as_array_mut()
                .unwrap()
                .push(json!(123_456_789));
        }),
        "save-invalid",
    ));
    cases.push((
        "store-object-outside-locals",
        with_header_edit(&seed, |h| {
            h["locals"][0].as_array_mut().unwrap().pop();
        }),
        "save-invalid",
    ));
    cases.push((
        "nan-in-a-section-sha-recomputed",
        nan_section(&good),
        "sim-invalid",
    ));
    let mut big = good.clone();
    big.resize(32_000_001, 0);
    cases.push(("over-32-mb", big, "save-too-large"));

    let accepted = rig
        .submit(Format::Game, &good, "valid-reference")
        .expect("référence");
    assert!(accepted.accepted, "{}", accepted.key);
    for (name, bytes, expected) in &cases {
        let outcome = rig
            .submit(Format::Game, bytes, name)
            .unwrap_or_else(|why| panic!("{name} : {why}"));
        println!("j11 {name:<36} -> {}", outcome.key);
        assert!(!outcome.accepted, "{name} accepté");
        assert_eq!(&outcome.key, expected, "{name}");
    }
    rig.finish();
}

/// La partie de référence dont la section 0 porte un NaN à la place de `eps` (octets 33 à 41, voir `j3d` de
/// `u4_game_resume.rs`), avec la longueur et le SHA-256 de la section recalculés dans l'en-tête.
fn nan_section(good: &[u8]) -> Vec<u8> {
    let mut file = pandora_scenario::save::parse_save(good).expect("référence");
    file.sections[0][33..41].copy_from_slice(&f64::NAN.to_le_bytes());
    let old = file.header.sections[0].clone();
    file.header.sections[0] = SaveSection::describe(
        pandora_model::RegionId(old.region.0),
        &old.codec,
        old.codec_version,
        &file.sections[0],
    );
    pandora_scenario::save::to_bytes(&file).expect("octets")
}
