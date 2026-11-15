//! Lot P8b : export puis import d'un monde (EF-31, plan-p8.md § P8b). Échantillon de 18 masses-tests, registres livrés.
//!
//! | Test | Critère |
//! |---|---|
//! | `ef31_ca23_script_export_import_same_duration_same_hash` | b1 : CA-23, 10 ans, export à `t_end` par fichier, import, avance : même hachage, impacts redétectés, 0 `Simulation` dans le fichier |
//! | `ef31_export_mid_run_keeps_future_events` | b2 : export au jour 100 (événements futurs) et à 3 ans |
//! | `ef31_export_after_rewind_and_cancel` | b3 : export après `Rewind`, puis après `Cancel` ; un `Skipped` reste au fichier |
//! | `ef31_demo_fixture_roundtrip` | b4 : démo, 0,1 an, un impact |
//! | `imported_world_hash_does_not_depend_on_threads_or_cache` | b5 : 1 et 6 fils, politique par défaut et ancre seule |
//! | `export_is_idempotent` | b6 : export, import, export : mêmes octets |
//! | `regions_exported_are_those_of_the_anchor` | b10 : `set-fidelity` vers figé puis retour |
//! | `export_after_a_confirmed_jump_uses_the_new_anchor` | b11 : `t0` = date du saut |
//! | `ten_thousand_events_import_in_under_a_second` | b12 (`#[ignore]`, release) |

mod p8b_common;

use std::time::Instant;

use p8b_common::*;
use pandora_events::{EventEnvelope, EventOrigin};
use pandora_model::{EventId, Fidelity};
use pandora_scenario::{TestMassSetName, to_bytes};
use pandora_sim::constants::DAY_S;
use pandora_world::EventStatus;
use pandora_world::snapshots::SnapshotPolicy;
use serde_json::json;

#[test]
fn ef31_ca23_script_export_import_same_duration_same_hash() {
    let env = Env::load();
    let script = load_script(&ca23_path());
    let mut a = env.world(2);
    let played = play(&mut a, &script, 10.0);
    let t_end = years(10.0);
    assert_eq!(a.time_tdb_s(), t_end);
    let impacts = simulation_events(&a, "impact");
    let tidal = simulation_events(&a, "tidal-warning");
    assert!(
        !impacts.is_empty() && !tidal.is_empty(),
        "A détecte des événements"
    );

    let (scenario, warnings) = through_file(&a, t_end, "b1");
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(
        scenario
            .events
            .iter()
            .all(|e| e.origin == EventOrigin::User),
        "0 enveloppe d'origine Simulation dans le fichier"
    );
    assert_eq!(scenario.test_mass_set, Some(TestMassSetName::Sample));
    assert_eq!(scenario.t0_tdb_s, t0());
    assert_eq!(scenario.present_tdb_s, t_end);

    let (mut b, warnings) = import(&env, &scenario, 3);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(b.time_tdb_s(), t0(), "l'import rend un monde à son ancre");
    let reports_b = advance(&mut b, t_end).reports;
    assert_same_world(&a, &b, "b1");
    assert_eq!(
        simulation_signatures(&a, &played.reports),
        simulation_signatures(&b, &reports_b),
        "impacts et tidal-warning : époque, charge et rapport"
    );
    println!("b1 hachage {}", pandora_sim::to_hex(a.state_hash()));
}

#[test]
fn ef31_export_mid_run_keeps_future_events() {
    let env = Env::load();
    let script = load_script(&ca23_path());
    let mut a = env.world(2);
    let ids = submit_all_at_t0(&mut a, &script);
    // Le script de CA-23 s'arrête au jour 400 : l'export « à 3 ans » du plan n'aurait aucun événement futur. On exporte
    // donc au jour 100 (événements passés ET futurs), puis une seconde fois à 3 ans.
    let mid = t0() + 100.0 * DAY_S;
    advance(&mut a, mid);
    let future = ids
        .iter()
        .filter(|id| a.event_log().get(**id).is_some_and(|e| e.epoch_tdb_s > mid))
        .count();
    assert!(future > 0, "des événements futurs sont au journal");
    let (scenario, _) = through_file(&a, mid, "b2");
    assert_eq!(scenario.events.len(), script.len(), "passé et futur");
    assert_eq!(scenario.present_tdb_s, mid);
    let (mut b, _) = import(&env, &scenario, 2);
    advance(&mut b, mid);
    assert_same_world(&a, &b, "b2 au jour 100");
    advance(&mut a, years(3.0));
    let (scenario, _) = through_file(&a, years(3.0), "b2-3y");
    let (mut c, _) = import(&env, &scenario, 2);
    advance(&mut b, years(10.0));
    advance(&mut c, years(10.0));
    advance(&mut a, years(10.0));
    assert_same_world(&a, &b, "b2 à 10 ans (export au jour 100)");
    assert_same_world(&a, &c, "b2 à 10 ans (export à 3 ans)");
    println!("b2 hachage {}", pandora_sim::to_hex(a.state_hash()));
}

#[test]
fn ef31_export_after_rewind_and_cancel() {
    let env = Env::load();
    let script = load_script(&ca23_path());
    let mut a = env.world(2);
    let played = play(&mut a, &script, 10.0);
    let t_end = years(10.0);
    let direct = a.state_hash();
    // Retour arrière à 2 ans puis export : le journal garde tout (ADR-0021 règle 1).
    a.rewind_to(years(2.0)).expect("retour arrière");
    let (scenario, _) = through_file(&a, years(2.0), "b3-rewind");
    assert!(
        scenario
            .events
            .iter()
            .all(|e| e.origin == EventOrigin::User)
    );
    let (mut b, _) = import(&env, &scenario, 2);
    advance(&mut b, t_end);
    assert_eq!(
        b.state_hash(),
        direct,
        "retour arrière : même hachage qu'en direct"
    );
    // `Cancel` d'un `modify-body` : absent du fichier, hachage égal à l'exécution directe du monde modifié.
    let cancelled = played.ids[0];
    advance(&mut a, t_end);
    a.cancel(cancelled).expect("annulation");
    let (scenario, _) = through_file(&a, t_end, "b3-cancel");
    assert!(
        scenario.events.iter().all(|e| e.id != cancelled),
        "annulé : absent"
    );
    assert_eq!(scenario.events.len(), script.len() - 1);
    let (mut b, _) = import(&env, &scenario, 2);
    advance(&mut b, t_end);
    assert_same_world(&a, &b, "b3 après Cancel");
}

#[test]
fn ef31_skipped_events_stay_in_the_file_and_are_skipped_again() {
    let env = Env::load();
    let mut a = env.world(2);
    // Retrait de la Lune (301 = objet 4) au jour 5 ; modification de la Lune au jour 10 : devenue inapplicable.
    let remove = a
        .submit(
            kind("remove-body"),
            t0() + 5.0 * DAY_S,
            json!({"object": 4}),
        )
        .expect("retrait");
    let modify = a
        .submit(
            kind("modify-body"),
            t0() + 10.0 * DAY_S,
            json!({"object": 4, "properties": [{"key": "mass", "value_si": 1.0e22, "unit": "Kg"}]}),
        )
        .expect("modification");
    advance(&mut a, t0() + 30.0 * DAY_S);
    assert!(
        matches!(a.event_status(modify), Some(EventStatus::Skipped(_))),
        "{:?}",
        a.event_status(modify)
    );
    let (scenario, _) = through_file(&a, t0() + 30.0 * DAY_S, "b3-skipped");
    let ids: Vec<EventId> = scenario.events.iter().map(|e| e.id).collect();
    assert_eq!(
        ids,
        vec![remove, modify],
        "l'événement ignoré reste au fichier"
    );
    let (mut b, _) = import(&env, &scenario, 2);
    advance(&mut b, t0() + 30.0 * DAY_S);
    assert!(
        matches!(b.event_status(modify), Some(EventStatus::Skipped(_))),
        "ignoré de nouveau"
    );
    assert_same_world(&a, &b, "b3 ignoré");
}

#[test]
fn ef31_demo_fixture_roundtrip() {
    let env = Env::load();
    let demo = load_script(&demo_path());
    let mut a = env.world(2);
    let played = play(&mut a, &demo, 0.1);
    assert_eq!(simulation_events(&a, "impact").len(), 1);
    let (scenario, _) = through_file(&a, years(0.1), "b4");
    assert_eq!(scenario.events.len(), 1, "le spawn-body seul");
    let (mut b, _) = import(&env, &scenario, 6);
    let reports_b = advance(&mut b, years(0.1)).reports;
    assert_eq!(
        simulation_events(&b, "impact").len(),
        1,
        "un impact redétecté"
    );
    assert_same_world(&a, &b, "b4");
    assert_eq!(
        simulation_signatures(&a, &played.reports),
        simulation_signatures(&b, &reports_b)
    );
    println!("b4 hachage {}", pandora_sim::to_hex(a.state_hash()));
}

#[test]
fn imported_world_hash_does_not_depend_on_threads_or_cache() {
    let env = Env::load();
    let demo = load_script(&demo_path());
    let mut a = env.world(2);
    play(&mut a, &demo, 0.1);
    let (scenario, _) = through_file(&a, years(0.1), "b5");
    let anchor_only = SnapshotPolicy {
        event_slots: 0,
        recent_slots: 0,
        history_slots: 0,
        ..SnapshotPolicy::default()
    };
    for (threads, policy) in [
        (1, SnapshotPolicy::default()),
        (6, SnapshotPolicy::default()),
        (1, anchor_only),
        (6, anchor_only),
    ] {
        let (mut b, _) = pandora_world::World::from_scenario(
            registries(),
            &env.build(threads, policy),
            &scenario,
            &mut |_| {},
        )
        .expect("import");
        advance(&mut b, years(0.1));
        assert_eq!(
            b.state_hash(),
            a.state_hash(),
            "{threads} fils, politique {policy:?}"
        );
    }
}

#[test]
fn export_is_idempotent() {
    let env = Env::load();
    let demo = load_script(&demo_path());
    let mut a = env.world(2);
    play(&mut a, &demo, 0.1);
    let (s1, _) = through_file(&a, years(0.1), "b6");
    let (mut b, _) = import(&env, &s1, 2);
    advance(&mut b, years(0.1));
    let s2 = b.to_scenario(&meta(years(0.1))).expect("export de B");
    assert_eq!(
        to_bytes(&s1).expect("octets"),
        to_bytes(&s2).expect("octets")
    );
}

#[test]
fn regions_exported_are_those_of_the_anchor() {
    let env = Env::load();
    let mut a = env.world(2);
    a.submit(
        kind("set-fidelity"),
        t0() + 10.0 * DAY_S,
        json!({"region": 0, "level": "Frozen"}),
    )
    .expect("figé");
    a.submit(
        kind("set-fidelity"),
        t0() + 20.0 * DAY_S,
        json!({"region": 0, "level": "NBody"}),
    )
    .expect("retour");
    advance(&mut a, t0() + 15.0 * DAY_S);
    assert_eq!(
        a.regions()[0].fidelity,
        Fidelity::Frozen,
        "région figée à l'export"
    );
    let (scenario, _) = through_file(&a, t0() + 15.0 * DAY_S, "b10");
    assert_eq!(scenario.regions.len(), 1);
    assert_eq!(
        scenario.regions[0].fidelity,
        Fidelity::NBody,
        "régions de l'ancre"
    );
    let (mut b, _) = import(&env, &scenario, 2);
    advance(&mut b, t0() + 40.0 * DAY_S);
    advance(&mut a, t0() + 40.0 * DAY_S);
    assert_same_world(&a, &b, "b10");
}

#[test]
fn export_after_a_confirmed_jump_uses_the_new_anchor() {
    let env = Env::load();
    let mut a = env.world(2);
    a.submit(
        kind("set-fidelity"),
        t0() + 10.0 * DAY_S,
        json!({"region": 0, "level": "Frozen"}),
    )
    .expect("figé");
    let target = pandora_data::calendar::jan_1_tdb_s(2030);
    a.jump_to_confirmed(&env.root, &env.ds, target)
        .expect("saut");
    advance(&mut a, target + 30.0 * DAY_S);
    let (scenario, _) = through_file(&a, target + 30.0 * DAY_S, "b11");
    assert_eq!(scenario.t0_tdb_s, target, "ancre = date du saut");
    assert!(scenario.events.is_empty(), "le saut a abandonné le journal");
    let (mut b, warnings) = import(&env, &scenario, 2);
    assert!(warnings.is_empty(), "{warnings:?}");
    advance(&mut b, target + 30.0 * DAY_S);
    assert_eq!(b.state_hash(), a.state_hash());
}

#[test]
#[ignore = "mesure en release : cargo nextest run -p pandora-world --release --run-ignored ignored-only -E 'test(ten_thousand)'"]
fn ten_thousand_events_import_in_under_a_second() {
    let env = Env::load();
    let a = env.world(2);
    let mut scenario = a.to_scenario(&meta(t0())).expect("export");
    scenario.events = (0..10_000_u64)
        .map(|i| EventEnvelope {
            id: EventId(i + 1),
            seq: i + 1,
            epoch_tdb_s: t0() + (i + 1) as f64 * 600.0,
            kind: kind("modify-body"),
            schema_version: 1,
            origin: EventOrigin::User,
            payload: json!({"object": 12, "properties": [{"key": "mass", "value_si": 1.0e20 + i as f64, "unit": "Kg"}]}),
        })
        .collect();
    let start = Instant::now();
    let (b, _) = import(&env, &scenario, 2);
    let elapsed = start.elapsed();
    assert_eq!(b.event_log().len(), 10_000);
    println!("b12 : construction + 10 000 événements : {elapsed:?}");
    // Construction du monde comprise (dérivation des masses-tests de l'échantillon) : borne de 1 s du plan.
    assert!(elapsed.as_secs_f64() < 1.0, "{elapsed:?}");
}
