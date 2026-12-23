//! Audit 2026-12-08 (3), M2 de la revue : une partie importée légalement doit rester enregistrable.
//!
//! L'import accepte des identifiants jusqu'à `MAX_USER_IDENTIFIER - 1` (2^62 - 1) ; le monde en tire des compteurs à 2^62
//! (`id + 1`). L'enregistrement accepte donc `next_*` jusqu'à 2^62 inclus, et `submit` refuse proprement (erreur, pas de
//! panique) toute attribution à partir de 2^62.
//!
//! | Test | Critère |
//! |---|---|
//! | `an_impact_after_an_import_at_the_identifier_limit_still_saves_and_reloads` | import à 2^62 - 1, impact (id de simulation 2^62), `to_game` réussi, rechargement au même hachage D7 |
//! | `a_scenario_at_the_identifier_limit_saves_then_refuses_new_submissions` | import à 2^62 - 1, `to_game` puis octets réussis, `submit` refusé (`LimitExceeded`), compteurs et journal inchangés |

mod p8b_common;

use p8b_common::*;
use pandora_scenario::{ImportError, MAX_USER_IDENTIFIER, Settings, save};
use pandora_world::{GameMeta, WorldError};
use serde_json::json;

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

#[test]
fn a_scenario_at_the_identifier_limit_saves_then_refuses_new_submissions() {
    let env = Env::load();
    let mut origin = env.world(2);
    submit_all_at_t0(&mut origin, &load_script(&demo_path()));
    let mut scenario = origin.to_scenario(&meta(t0())).expect("export");
    let last = MAX_USER_IDENTIFIER - 1;
    scenario.events[0].id = pandora_model::EventId(last);
    scenario.events[0].seq = last;
    scenario.events[0].payload["object"] = json!(last);
    let (mut world, _) = import(&env, &scenario, 2);
    assert_eq!(world.next_runtime_object_id(), MAX_USER_IDENTIFIER);

    // Sauvegarde : les compteurs valent 2^62, borne inclusive.
    let file = world.to_game(&game_meta()).expect("partie enregistrable");
    assert_eq!(file.header.next_event_id, MAX_USER_IDENTIFIER);
    assert_eq!(file.header.next_seq, MAX_USER_IDENTIFIER);
    assert_eq!(file.header.next_runtime_object_id, MAX_USER_IDENTIFIER);
    let bytes = save::to_bytes(&file).expect("octets");
    save::parse_save(&bytes).expect("relecture");

    // Saisie : refus propre, rien ne change.
    let before_log = world.event_log().iter().count();
    let script = load_script(&ca23_path());
    let refused = world.submit(
        kind(&script[0].kind),
        t0() + 5.0 * 86_400.0,
        script[0].payload.clone(),
    );
    assert!(
        matches!(
            refused,
            Err(WorldError::Scenario(ImportError::LimitExceeded { .. }))
        ),
        "refus LimitExceeded attendu : {refused:?}"
    );
    assert_eq!(world.event_log().iter().count(), before_log);
    assert_eq!(world.next_runtime_object_id(), MAX_USER_IDENTIFIER);
    let again = world.to_game(&game_meta()).expect("toujours enregistrable");
    assert_eq!(again.header.next_event_id, MAX_USER_IDENTIFIER);
}

/// Revue M2, question ouverte 2 : un événement de simulation tire son identifiant de `next_event_id` sans jamais être refusé.
/// Après un import à 2^62 - 1, l'impact de la démo prend l'identifiant 2^62 et le compteur passe à 2^62 + 1 : la partie doit
/// rester enregistrable et se recharger à l'identique.
#[test]
fn an_impact_after_an_import_at_the_identifier_limit_still_saves_and_reloads() {
    let env = Env::load();
    let mut origin = env.world(2);
    submit_all_at_t0(&mut origin, &load_script(&demo_path()));
    let mut scenario = origin.to_scenario(&meta(t0())).expect("export");
    let last = MAX_USER_IDENTIFIER - 1;
    scenario.events[0].id = pandora_model::EventId(last);
    scenario.events[0].seq = last;
    scenario.events[0].payload["object"] = json!(last);
    let (mut world, _) = import(&env, &scenario, 2);
    advance(&mut world, t0() + 25.0 * 86_400.0);
    let impacts = simulation_events(&world, "impact");
    assert!(!impacts.is_empty(), "impact attendu");
    assert!(
        impacts[0].id.0 >= MAX_USER_IDENTIFIER,
        "id de simulation au-delà de 2^62"
    );
    let file = world
        .to_game(&game_meta())
        .expect("partie enregistrable après l'impact");
    assert!(file.header.next_event_id > MAX_USER_IDENTIFIER);
    save::parse_save(&save::to_bytes(&file).expect("octets")).expect("relecture");
    let keys: Vec<&str> = world
        .event_statuses()
        .values()
        .filter_map(|s| match s {
            pandora_world::EventStatus::Skipped(r) => Some(r.key),
            _ => None,
        })
        .collect();
    let build = env.build(2, pandora_world::snapshots::SnapshotPolicy::default());
    let (loaded, _) =
        pandora_world::World::from_game(registries(), &build, &file, &keys).expect("chargement");
    assert_eq!(loaded.state_hash(), world.state_hash(), "même hachage D7");
}
