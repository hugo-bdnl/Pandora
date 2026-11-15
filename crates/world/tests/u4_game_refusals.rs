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
