//! Lot P5a, ADR-0021 : journal d'événements propre au monde, `Rewind` ne le touche pas, `Cancel` toujours possible.
//!
//! Monde : système solaire à `t0()` (2026-01-01 TDB), 14 corps massifs et les 18 masses-tests de l'échantillon. Référence
//! d'EF-15 : monde neuf avec LE MÊME journal privé de l'événement annulé, mêmes enveloppes (ids et `seq` conservés), jamais
//! une seconde saisie.
//!
//! | Test | Preuve d'ADR-0021 |
//! |---|---|
//! | `p1_rewind_leaves_the_log_untouched_and_events_replay` | 1 |
//! | `p2_the_cache_policy_changes_neither_the_log_nor_the_hash` | 2 |
//! | `p3_cancel_after_application_equals_the_reference_for_every_thread_count` | 3 |
//! | `p4_cancelling_a_future_event_replays_nothing` | 4 |
//! | `p5_cancelling_the_first_of_25_events_works_beyond_the_event_slots_and_from_the_anchor` | 5 |
//! | `p6_add_remove_and_swap_keep_states_publish_locals_and_index_coherent` | 6 |
//! | `p7_cancelling_the_cause_skips_the_dependent_event_and_keeps_it_in_the_log` | 7 |
//! | `p8_an_event_whose_second_change_fails_leaves_the_world_as_without_it` | 8 |
//! | `p9_a_failed_rebuild_restores_state_log_and_statuses` | 9 |
//! | `p10_no_invalid_snapshot_is_offered_after_a_change_of_the_past` | 10 |
//! | `p11_rewind_to_the_exact_event_instant_is_after_the_event` | 11 |
//! | `p12_identifiers_are_never_reused` | 12 |
//! | `p13_a_long_cancel_repopulates_the_cache_for_the_next_one` | 13 |
//! | `p14_two_ten_year_runs_with_events_rewind_and_cancel_hash_equal` | 14 (ENF-08) |
//! | `p15_jump_without_confirmation_names_the_loss_and_a_confirmed_jump_clears_the_log` | 15 + D57 |
//! | `p15b_the_host_rejects_an_unconfirmed_jump_and_executes_a_confirmed_one` | 15 + D57, chemin de l'hôte |
//!
//! La preuve 16 (export / import, événements de simulation) relève de P6 et P8.

mod p5a_common;
mod support;

use p5a_common::{
    Fixture, MASSIVE_BODIES, advance_sliced, all_objects, anchor_only, assert_same, default_policy,
    id_of, kind, modify_mass, modify_state, new_world, reference, state_json, t, t0, tight_policy,
    tm_ids,
};
use pandora_model::{ObjectId, Provenance};
use pandora_sim::constants::{DAY_S, JULIAN_YEAR_S};
use pandora_world::{EventStatus, ReplaySlice, World, WorldError};
use serde_json::json;

/// Trois événements d'utilisateur sur trois masses-tests : état à +10 j, grandeur à +20 j, état à +30 j.
fn submit_three(w: &mut World) -> [pandora_model::EventId; 3] {
    let tm = tm_ids(w);
    [
        w.submit(kind("modify-body"), t(10.0), modify_state(tm[0], 0.0))
            .unwrap(),
        w.submit(kind("modify-body"), t(20.0), modify_mass(tm[1], 7.0e11))
            .unwrap(),
        w.submit(kind("modify-body"), t(30.0), modify_state(tm[2], 1.0))
            .unwrap(),
    ]
}

#[test]
fn p1_rewind_leaves_the_log_untouched_and_events_replay() {
    let fx = Fixture::load();
    let mut direct = new_world(&fx, 2, default_policy());
    submit_three(&mut direct);
    direct.advance_to(t(80.0)).unwrap();

    let mut w = new_world(&fx, 2, default_policy());
    let ids = submit_three(&mut w);
    let log = w.event_log().clone();
    advance_sliced(&mut w, t(80.0), 9.0, 0.5);
    for back in [5.0, 30.0, 60.0] {
        w.rewind_to(t(back)).unwrap();
        assert_eq!(w.event_log(), &log, "journal inchangé par Rewind({back})");
        // Les événements d'époque <= instant restent appliqués, ceux d'après sont de nouveau planifiés.
        for (e, epoch) in ids.iter().zip([10.0, 20.0, 30.0]) {
            let expected = if epoch <= back {
                EventStatus::Applied
            } else {
                EventStatus::Pending
            };
            assert_eq!(w.event_status(*e), Some(expected), "Rewind({back}) : {e:?}");
        }
        advance_sliced(&mut w, t(80.0), 9.0, 0.5);
        assert_eq!(w.state_hash(), direct.state_hash(), "après Rewind({back})");
        assert_eq!(w.event_log(), &log);
    }
    assert_same(&w, &direct, "trois allers-retours");
}

/// Même suite d'opérations sous une politique de cache donnée.
fn operations(fx: &Fixture, policy: pandora_world::SnapshotPolicy) -> World {
    let mut w = new_world(fx, 2, policy);
    let tm = tm_ids(&w);
    let e1 = w
        .submit(kind("modify-body"), t(10.0), modify_state(tm[0], 0.0))
        .unwrap();
    w.submit(kind("modify-body"), t(25.0), modify_mass(tm[1], 5.0e11))
        .unwrap();
    w.submit(kind("modify-body"), t(45.0), modify_state(tm[2], 2.0))
        .unwrap();
    advance_sliced(&mut w, t(60.0), 7.0, 2.0);
    w.rewind_to(t(20.0)).unwrap();
    advance_sliced(&mut w, t(70.0), 7.0, 2.0);
    w.cancel(e1).unwrap();
    // Événement rétroactif : le passé change.
    w.submit(kind("modify-body"), t(30.0), modify_state(tm[3], 3.0))
        .unwrap();
    w.rewind_to(t(35.0)).unwrap();
    advance_sliced(&mut w, t(80.0), 7.0, 2.0);
    w
}

#[test]
fn p2_the_cache_policy_changes_neither_the_log_nor_the_hash() {
    let fx = Fixture::load();
    let base = operations(&fx, default_policy());
    for (name, policy) in [
        ("plafond bas", tight_policy()),
        ("ancre seule", anchor_only()),
    ] {
        let other = operations(&fx, policy);
        assert_eq!(other.event_log(), base.event_log(), "{name} : journal");
        assert_eq!(other.state_hash(), base.state_hash(), "{name} : hachage");
        assert_eq!(all_objects(&other), all_objects(&base), "{name} : objets");
    }
}

#[test]
fn p3_cancel_after_application_equals_the_reference_for_every_thread_count() {
    let fx = Fixture::load();
    let mut hashes = Vec::new();
    for threads in [1, 2, 3, 6] {
        let mut w = new_world(&fx, threads, default_policy());
        let ids = submit_three(&mut w);
        let before_cancel = w.event_log().clone();
        advance_sliced(&mut w, t(70.0), 10.0, 1.5);
        let original = all_objects(&w);
        w.cancel(ids[1]).unwrap();
        let mut reference = reference(
            &fx,
            threads,
            default_policy(),
            before_cancel.without(ids[1]),
        );
        reference.advance_to(t(70.0)).unwrap();
        assert_same(&w, &reference, &format!("{threads} fils"));
        // Valeur d'origine rétablie (ENF-24) : la grandeur créée par l'événement annulé a disparu.
        let tm1 = tm_ids(&w)[1];
        assert!(
            !w.objects()
                .get(tm1)
                .unwrap()
                .properties
                .contains_key(&pandora_model::PropertyKey::new("mass")),
            "la grandeur créée par l'événement annulé est retirée"
        );
        assert_ne!(all_objects(&w), original);
        hashes.push(w.state_hash());
    }
    assert!(hashes.windows(2).all(|p| p[0] == p[1]), "1/2/3/6 fils");

    // Annuler l'événement d'état rétablit l'état et sa provenance d'origine.
    let mut w = new_world(&fx, 2, default_policy());
    let untouched = all_objects(&w);
    let tm0 = tm_ids(&w)[0];
    let e = w
        .submit(kind("modify-body"), t(10.0), modify_state(tm0, 0.0))
        .unwrap();
    w.advance_to(t(40.0)).unwrap();
    assert!(matches!(
        w.objects().get(tm0).unwrap().state_provenance,
        Provenance::Modified { .. }
    ));
    w.cancel(e).unwrap();
    assert_eq!(all_objects(&w), untouched, "provenance d'origine rétablie");
}

#[test]
fn p4_cancelling_a_future_event_replays_nothing() {
    let fx = Fixture::load();
    let mut w = new_world(&fx, 2, default_policy());
    let ids = submit_three(&mut w);
    advance_sliced(&mut w, t(15.0), 5.0, 2.0);
    let (hash, time, snapshots) = (w.state_hash(), w.time_tdb_s(), w.snapshot_cursors());
    let mut calls = 0;
    let report = w
        .cancel_with_progress(ids[2], &mut |_| {
            calls += 1;
            ReplaySlice::default()
        })
        .unwrap();
    assert_eq!(calls, 0, "aucun rejeu");
    assert!(report.skipped.is_empty());
    assert_eq!((w.state_hash(), w.time_tdb_s()), (hash, time));
    assert_eq!(w.snapshot_cursors(), snapshots, "aucun snapshot touché");
    assert_eq!(w.event_status(ids[2]), None, "retiré du journal");
    assert_eq!(w.event_log().len(), 2);
}

fn twenty_five(
    fx: &Fixture,
    policy: pandora_world::SnapshotPolicy,
) -> (World, pandora_model::EventId) {
    let mut w = new_world(fx, 2, policy);
    let tm = tm_ids(&w);
    let mut first = None;
    for k in 1..=25_u32 {
        let id = tm[(k as usize) % tm.len()];
        let payload = if k % 2 == 0 {
            modify_state(id, f64::from(k))
        } else {
            modify_mass(id, 1.0e11 * f64::from(k))
        };
        let e = w
            .submit(kind("modify-body"), t(2.0 * f64::from(k)), payload)
            .unwrap();
        first.get_or_insert(e);
    }
    w.advance_to(t(60.0)).unwrap();
    (w, first.unwrap())
}

#[test]
fn p5_cancelling_the_first_of_25_events_works_beyond_the_event_slots_and_from_the_anchor() {
    let fx = Fixture::load();
    for (name, policy) in [("défaut", default_policy()), ("ancre seule", anchor_only())] {
        let (mut w, first) = twenty_five(&fx, policy);
        // Les 10 places « événement » ne couvrent plus le premier (époque +2 j) : seule l'ancre le précède.
        let early = w
            .snapshot_cursors()
            .iter()
            .filter(|(_, at, _)| *at <= t(2.0))
            .count();
        assert!(early <= 2, "{name} : l'ancre (et au plus un snapshot)");
        let log = w.event_log().clone();
        w.cancel(first).unwrap();
        let mut reference = reference(&fx, 2, default_policy(), log.without(first));
        reference.advance_to(t(60.0)).unwrap();
        assert_same(&w, &reference, name);
    }
}

fn ids_of_kind(w: &World, category: &str) -> Vec<ObjectId> {
    w.objects()
        .iter()
        .filter(|o| o.category.0 == category)
        .map(|o| o.id)
        .collect()
}

/// Chaque objet du magasin est publié et lisible ; les masses-tests sont comptées par `publish`.
fn assert_coherent(w: &World, at: f64, what: &str) {
    let mut frame = support::empty_frame();
    w.publish(at, &mut frame)
        .unwrap_or_else(|e| panic!("{what} : publish a échoué : {e:?}"));
    let test_masses = ids_of_kind(w, "test_mass");
    assert_eq!(frame.test_mass_positions.len(), test_masses.len(), "{what}");
    // Les masses-tests créées par un événement figurent aussi dans `objects` (marqueur, sélection) : on compte les corps.
    let massive = frame
        .objects
        .iter()
        .filter(|o| o.category.0 != "test_mass")
        .count();
    assert_eq!(massive, MASSIVE_BODIES, "{what} : corps massifs");
    for o in w.objects().iter() {
        assert!(
            w.state_at(o.id, at).is_some(),
            "{what} : état de {:?}",
            o.id
        );
    }
}

#[test]
fn p6_add_remove_and_swap_keep_states_publish_locals_and_index_coherent() {
    let fx = Fixture::load();
    let plain = |until: f64| {
        let mut w = new_world(&fx, 2, default_policy());
        w.advance_to(t(until)).unwrap();
        w
    };
    let build = || {
        let mut w = new_world(&fx, 2, default_policy());
        let tm = tm_ids(&w);
        let add_a = w
            .submit(
                kind("fake-add"),
                t(10.0),
                json!({ "state": state_json(0.0) }),
            )
            .unwrap();
        w.submit(kind("remove-body"), t(20.0), json!({ "object": tm[0].0 }))
            .unwrap();
        // Retrait + ajout au même instant : nombre égal.
        w.submit(kind("remove-body"), t(30.0), json!({ "object": tm[1].0 }))
            .unwrap();
        let add_b = w
            .submit(
                kind("fake-add"),
                t(30.0),
                json!({ "state": state_json(4.0) }),
            )
            .unwrap();
        (w, tm, add_a, add_b)
    };
    let (mut w, tm, add_a, add_b) = build();
    let (a, b) = (id_of(&w, add_a), id_of(&w, add_b));
    w.advance_to(t(40.0)).unwrap();
    let untouched = plain(40.0);
    assert_coherent(&w, t(40.0), "à +40 j");
    let expect_ids = |w: &World, mut expected: Vec<ObjectId>, what: &str| {
        expected.sort();
        assert_eq!(ids_of_kind(w, "test_mass"), expected, "{what}");
    };
    let originals = tm_ids(&plain(0.0));
    let mut after = originals.clone();
    after.retain(|i| *i != tm[0] && *i != tm[1]);
    after.extend([ObjectId(a), ObjectId(b)]);
    expect_ids(&w, after.clone(), "à +40 j");
    // Les masses-tests intactes ont les mêmes bits qu'avec un monde sans événement (D5).
    for id in &originals[2..] {
        assert_eq!(
            p5a_common::state_bits(&w, *id),
            p5a_common::state_bits(&untouched, *id),
            "{id:?}"
        );
    }
    let hash_40 = w.state_hash();
    // Rewind de part et d'autre de chaque événement.
    for (back, present) in [(25.0, vec![a]), (15.0, vec![a]), (5.0, vec![])] {
        w.rewind_to(t(back)).unwrap();
        assert_coherent(&w, t(back), &format!("Rewind({back})"));
        let mut expected = originals.clone();
        if back < 20.0 {
            // tm[0] encore là
        } else {
            expected.retain(|i| *i != tm[0]);
        }
        expected.extend(present.iter().map(|i| ObjectId(*i)));
        expect_ids(&w, expected, &format!("Rewind({back})"));
        // Un objet pas encore apparu à l'instant présenté est omis, sans erreur.
        w.advance_to(t(40.0)).unwrap();
        assert_eq!(w.state_hash(), hash_40, "ré-avance depuis {back}");
    }
    // Présenter une date antérieure à l'ajout alors que le monde est en avance : objet omis, pas d'erreur.
    let mut frame = support::empty_frame();
    w.publish(t(5.0), &mut frame).unwrap();
    // Les 16 masses-tests d'origine encore au magasin ; A et B (pas encore apparues) sont omises. Les deux retirées ne
    // sont plus au magasin courant, même pour une date antérieure à leur retrait (point ouvert, rapport).
    assert_eq!(frame.test_mass_positions.len(), 16);
    assert!(w.state_at(ObjectId(a), t(5.0)).is_none());
    assert!(w.state_at(ObjectId(a), t(15.0)).is_some());
    // Cancel de l'ajout A : cohérent aussi.
    w.cancel(add_a).unwrap();
    assert_coherent(&w, t(40.0), "après Cancel de A");
    let mut after_cancel = originals.clone();
    after_cancel.retain(|i| *i != tm[0] && *i != tm[1]);
    after_cancel.push(ObjectId(b));
    expect_ids(&w, after_cancel, "après Cancel de A");
    w.rewind_to(t(12.0)).unwrap();
    assert_coherent(&w, t(12.0), "Rewind après Cancel");
    // Cancel du retrait : la masse-test revient, son état est celui d'un monde où elle n'a jamais été retirée.
    let removal = w
        .event_log()
        .iter()
        .find(|e| e.kind.0 == "remove-body" && e.epoch_tdb_s == t(20.0))
        .unwrap()
        .id;
    w.advance_to(t(40.0)).unwrap();
    w.cancel(removal).unwrap();
    assert_coherent(&w, t(40.0), "après Cancel du retrait");
    assert!(w.objects().get(tm[0]).is_some());
    assert_eq!(
        p5a_common::state_bits(&w, tm[0]),
        p5a_common::state_bits(&untouched, tm[0])
    );
}

#[test]
fn p7_cancelling_the_cause_skips_the_dependent_event_and_keeps_it_in_the_log() {
    let fx = Fixture::load();
    let mut w = new_world(&fx, 2, default_policy());
    let e1 = w
        .submit(
            kind("fake-add"),
            t(10.0),
            json!({ "state": state_json(0.0) }),
        )
        .unwrap();
    let x = id_of(&w, e1);
    let e2 = w
        .submit(kind("modify-body"), t(20.0), modify_state(ObjectId(x), 2.0))
        .unwrap();
    w.advance_to(t(40.0)).unwrap();
    assert_eq!(w.event_status(e2), Some(EventStatus::Applied));
    let log = w.event_log().clone();
    let report = w.cancel(e1).unwrap();
    assert_eq!(report.skipped.len(), 1, "notice : E2 ignoré");
    assert_eq!(report.skipped[0].0, e2);
    assert_eq!(report.skipped[0].1.key, "model-unknown-object");
    assert!(matches!(w.event_status(e2), Some(EventStatus::Skipped(_))));
    assert!(w.event_log().contains(e2));
    assert!(!w.event_log().contains(e1));
    let mut reference = reference(&fx, 2, default_policy(), log.without(e1));
    reference.advance_to(t(40.0)).unwrap();
    assert_same(&w, &reference, "E2 ignoré");
    assert_eq!(reference.event_status(e2), w.event_status(e2));
}

#[test]
fn p8_an_event_whose_second_change_fails_leaves_the_world_as_without_it() {
    let fx = Fixture::load();
    let mut with_event = new_world(&fx, 2, default_policy());
    let tm = tm_ids(&with_event);
    let e = with_event
        .submit(
            kind("fake-two"),
            t(10.0),
            json!({ "a": tm[0].0, "b": 999_999_999_u64, "state": state_json(0.0) }),
        )
        .unwrap();
    let mut without = new_world(&fx, 2, default_policy());
    for days in [9.0, 10.0, 33.0] {
        with_event.advance_to(t(days)).unwrap();
        without.advance_to(t(days)).unwrap();
        assert_eq!(with_event.state_hash(), without.state_hash(), "à +{days} j");
        assert_eq!(all_objects(&with_event), all_objects(&without));
    }
    let Some(EventStatus::Skipped(reason)) = with_event.event_status(e) else {
        panic!("événement ignoré attendu");
    };
    assert_eq!(reason.key, "model-unknown-object");
    // L'événement reste au journal et se rejoue de la même façon après un retour arrière.
    with_event.rewind_to(t(5.0)).unwrap();
    with_event.advance_to(t(33.0)).unwrap();
    assert_eq!(with_event.state_hash(), without.state_hash());
}

#[test]
fn p9_a_failed_rebuild_restores_state_log_and_statuses() {
    let fx = Fixture::load();
    let mut w = new_world(&fx, 2, default_policy());
    let ids = submit_three(&mut w);
    advance_sliced(&mut w, t(70.0), 10.0, 1.5);
    let (hash, log, objects, statuses) = (
        w.state_hash(),
        w.event_log().clone(),
        all_objects(&w),
        w.event_statuses(),
    );
    // Échec du rejeu : arrêt demandé après la première tranche.
    let err = w
        .cancel_with_progress(ids[0], &mut |_| ReplaySlice {
            compute_s: 0.0,
            stop: true,
        })
        .unwrap_err();
    assert!(matches!(err, WorldError::ReplayStopped));
    assert_eq!(err.message_key(), "world-replay-stopped");
    assert_eq!(w.state_hash(), hash);
    assert_eq!(w.event_log(), &log);
    assert_eq!(all_objects(&w), objects);
    assert_eq!(w.event_statuses(), statuses);
    assert_eq!(w.time_tdb_s().to_bits(), t(70.0).to_bits());
    // Idem pour une saisie rétroactive.
    let tm = tm_ids(&w);
    let err = w
        .submit_with_progress(
            kind("modify-body"),
            t(15.0),
            modify_state(tm[5], 1.0),
            &mut |_| ReplaySlice {
                compute_s: 0.0,
                stop: true,
            },
        )
        .unwrap_err();
    assert!(matches!(err, WorldError::ReplayStopped));
    assert_eq!(w.state_hash(), hash);
    assert_eq!(w.event_log(), &log);
    // Le monde reste utilisable et juste : l'annulation qui réussit ensuite égale sa référence.
    w.cancel(ids[0]).unwrap();
    let mut reference = reference(&fx, 2, default_policy(), log.without(ids[0]));
    reference.advance_to(t(70.0)).unwrap();
    assert_same(&w, &reference, "après un échec puis un succès");
}

#[test]
fn p10_no_invalid_snapshot_is_offered_after_a_change_of_the_past() {
    let fx = Fixture::load();
    // Deux événements au même `t_e` : le Cancel du second repart d'un snapshot où le premier est appliqué.
    let mut w = new_world(&fx, 2, default_policy());
    let tm = tm_ids(&w);
    let e1 = w
        .submit(kind("modify-body"), t(10.0), modify_state(tm[0], 0.0))
        .unwrap();
    let e2 = w
        .submit(kind("modify-body"), t(10.0), modify_state(tm[1], 1.0))
        .unwrap();
    let k = |w: &World, e| pandora_events::EventKey::from(w.event_log().get(e).unwrap());
    let (k1, k2) = (k(&w, e1), k(&w, e2));
    advance_sliced(&mut w, t(50.0), 10.0, 1.5);
    let at_te: Vec<_> = w
        .snapshot_cursors()
        .into_iter()
        .filter(|(_, at, _)| *at == t(10.0))
        .map(|(_, _, c)| c)
        .collect();
    assert!(
        at_te.contains(&None) && at_te.contains(&Some(k1)),
        "{at_te:?}"
    );
    let log = w.event_log().clone();
    w.cancel(e2).unwrap();
    for (class, at, cursor) in w.snapshot_cursors() {
        assert!(
            cursor.is_none_or(|c| c < k2),
            "{class:?} à {at} : curseur {cursor:?} n'a pas à contenir E2"
        );
    }
    let mut reference = reference(&fx, 2, default_policy(), log.without(e2));
    reference.advance_to(t(50.0)).unwrap();
    assert_same(&w, &reference, "Cancel du second");
    // Un retour arrière après le changement du passé passe par des snapshots valides : mêmes bits que la référence.
    for back in [33.0, 12.0, 10.0] {
        w.rewind_to(t(back)).unwrap();
        reference = self::reference(&fx, 2, default_policy(), w.event_log().clone());
        reference.advance_to(t(back)).unwrap();
        assert_eq!(w.state_hash(), reference.state_hash(), "Rewind({back})");
    }
    // Saisie rétroactive : les snapshots postérieurs à l'événement sont retirés.
    w.advance_to(t(50.0)).unwrap();
    let late = w
        .submit(kind("modify-body"), t(11.0), modify_state(tm[2], 5.0))
        .unwrap();
    let key = k(&w, late);
    for (class, at, cursor) in w.snapshot_cursors() {
        assert!(
            at <= t(11.0) && cursor.is_none_or(|c| c < key),
            "{class:?} à {at} (curseur {cursor:?}) est invalide après la saisie rétroactive"
        );
    }
    let mut reference = self::reference(&fx, 2, default_policy(), w.event_log().clone());
    reference.advance_to(t(50.0)).unwrap();
    assert_same(&w, &reference, "saisie rétroactive");
}

#[test]
fn p11_rewind_to_the_exact_event_instant_is_after_the_event() {
    let fx = Fixture::load();
    let straight = |until: f64| {
        let mut w = new_world(&fx, 2, default_policy());
        let tm = tm_ids(&w);
        w.submit(kind("modify-body"), t(10.0), modify_state(tm[0], 0.0))
            .unwrap();
        w.advance_to(t(until)).unwrap();
        w
    };
    let mut w = straight(40.0);
    let e = w.event_log().iter().next().unwrap().id;
    let just_before = t(10.0) - 1.0;
    for (target, applied) in [(t(10.0), true), (just_before, false)] {
        w.rewind_to(target).unwrap();
        let expected = {
            let mut s = straight(0.0);
            s.advance_to(target).unwrap();
            s
        };
        assert_eq!(w.state_hash(), expected.state_hash(), "à {target}");
        assert_eq!(
            w.event_status(e) == Some(EventStatus::Applied),
            applied,
            "statut à {target}"
        );
    }
    // E est rejoué à la ré-avance.
    w.advance_to(t(40.0)).unwrap();
    assert_eq!(w.state_hash(), straight(40.0).state_hash());
    assert_eq!(w.event_status(e), Some(EventStatus::Applied));
}

#[test]
fn p12_identifiers_are_never_reused() {
    let fx = Fixture::load();
    let mut w = new_world(&fx, 2, default_policy());
    let add = |w: &mut World, days: f64| {
        w.submit(
            kind("fake-add"),
            t(days),
            json!({ "state": state_json(days) }),
        )
        .unwrap()
    };
    let a = add(&mut w, 10.0);
    w.advance_to(t(20.0)).unwrap();
    w.rewind_to(t(5.0)).unwrap();
    let b = add(&mut w, 6.0);
    let (oa, ob) = (id_of(&w, a), id_of(&w, b));
    assert_ne!(oa, ob, "ObjectId distinct de tout id du journal");
    assert!(ob > oa);
    assert!(w.next_runtime_object_id() > ob);
    w.advance_to(t(20.0)).unwrap();
    // Après un Cancel, ni l'EventId ni l'ObjectId ne sont réattribués.
    w.cancel(b).unwrap();
    let c = add(&mut w, 7.0);
    assert!(c.0 > b.0 && b.0 > a.0, "{a:?} {b:?} {c:?}");
    assert!(id_of(&w, c) > ob);
    let seqs: Vec<u64> = w.event_log().iter().map(|e| e.seq).collect();
    assert!(seqs.iter().all(|s| *s <= 2));
    let mut unique = seqs.clone();
    unique.dedup();
    assert_eq!(unique.len(), seqs.len());
    // Un Rewind avant la création ne fait pas reculer le compteur d'objets.
    let before = w.next_runtime_object_id();
    w.rewind_to(t(1.0)).unwrap();
    assert_eq!(w.next_runtime_object_id(), before);
}

#[test]
fn p13_a_long_cancel_repopulates_the_cache_for_the_next_one() {
    let fx = Fixture::load();
    let mut w = new_world(&fx, 2, default_policy());
    let tm = tm_ids(&w);
    let old = w
        .submit(kind("modify-body"), t(5.0), modify_state(tm[0], 0.0))
        .unwrap();
    let recent = w
        .submit(kind("modify-body"), t(300.0), modify_state(tm[1], 1.0))
        .unwrap();
    advance_sliced(&mut w, t(330.0), 32.0, 1.5);
    let (mut long_calls, mut short_calls) = (0, 0);
    w.cancel_with_progress(old, &mut |_| {
        long_calls += 1;
        ReplaySlice {
            compute_s: 1.5,
            stop: false,
        }
    })
    .unwrap();
    let recents = w.snapshot_stats().count_by_class[2];
    assert!(recents >= 5, "le cache s'est repeuplé : {recents} récents");
    assert!(long_calls >= 9, "Cancel ancien : {long_calls} tranches");
    w.cancel_with_progress(recent, &mut |_| {
        short_calls += 1;
        ReplaySlice::default()
    })
    .unwrap();
    assert!(
        short_calls <= 2 && short_calls < long_calls,
        "second Cancel : {short_calls} tranches contre {long_calls}"
    );
}

#[test]
fn p14_two_ten_year_runs_with_events_rewind_and_cancel_hash_equal() {
    let fx = Fixture::load();
    let run = || {
        let mut w = new_world(&fx, 3, default_policy());
        let tm = tm_ids(&w);
        let e1 = w
            .submit(kind("modify-body"), t(365.25), modify_state(tm[0], 0.0))
            .unwrap();
        w.submit(
            kind("modify-body"),
            t(3.0 * 365.25),
            modify_mass(tm[1], 9.0e11),
        )
        .unwrap();
        w.submit(
            kind("modify-body"),
            t(6.0 * 365.25),
            modify_state(tm[2], 2.0),
        )
        .unwrap();
        let year = JULIAN_YEAR_S / DAY_S;
        advance_sliced(&mut w, t(10.0 * year), year, 4.0);
        w.rewind_to(t(5.0 * year)).unwrap();
        advance_sliced(&mut w, t(10.0 * year), year, 4.0);
        w.cancel(e1).unwrap();
        w
    };
    let (a, b) = (run(), run());
    assert_same(&a, &b, "deux exécutions de 10 ans");
}

#[test]
fn p15_jump_without_confirmation_names_the_loss_and_a_confirmed_jump_clears_the_log() {
    let fx = Fixture::load();
    let target = t(500.0);
    // Journal vide : le saut ne demande aucune confirmation.
    let mut empty = new_world(&fx, 2, default_policy());
    empty.jump_to(&fx.root, &fx.ds, target).unwrap();
    assert_eq!(empty.anchor_tdb_s(), target);

    let mut w = new_world(&fx, 2, default_policy());
    let tm = tm_ids(&w);
    let applied = w
        .submit(kind("modify-body"), t(10.0), modify_state(tm[0], 0.0))
        .unwrap();
    w.submit(
        kind("fake-add"),
        t(20.0),
        json!({ "state": state_json(0.0) }),
    )
    .unwrap();
    w.submit(kind("modify-body"), t(900.0), modify_mass(tm[1], 1.0e12))
        .unwrap();
    w.advance_to(t(40.0)).unwrap();
    let before = (w.state_hash(), w.event_log().clone(), all_objects(&w));
    // Sans confirmation : rejeté, perte nommée, monde inchangé.
    let err = w.jump_to(&fx.root, &fx.ds, target).unwrap_err();
    assert_eq!(err.message_key(), "world-jump-drops-runtime-objects");
    assert_eq!(
        err.message_args(),
        vec![
            ("applied_events".to_owned(), "2".to_owned()),
            ("pending_events".to_owned(), "1".to_owned()),
            ("runtime_objects".to_owned(), "1".to_owned()),
            ("created_regions".to_owned(), "0".to_owned()),
            ("target_tdb_s".to_owned(), format!("{target:e}")),
        ]
    );
    assert_eq!(
        (w.state_hash(), w.event_log().clone(), all_objects(&w)),
        before
    );
    assert_eq!(w.time_tdb_s().to_bits(), t(40.0).to_bits());
    // Confirmé : repart des données Horizons, journal vidé, rien d'ajouté ne survit.
    let next_event = w.event_log().iter().map(|e| e.id.0).max().unwrap() + 1;
    let loss = w.jump_to_confirmed(&fx.root, &fx.ds, target).unwrap();
    assert_eq!(
        (
            loss.applied_events,
            loss.pending_events,
            loss.runtime_objects
        ),
        (2, 1, 1)
    );
    assert!(w.event_log().is_empty());
    assert_eq!(w.applied_cursor(), None);
    assert_eq!(w.event_status(applied), None);
    assert_eq!(w.anchor_tdb_s(), target);
    assert!(w.jump_loss().is_empty());
    let direct = p5a_common::new_world_at(&fx, target, 2, default_policy());
    assert_eq!(w.state_hash(), direct.state_hash(), "repart des données");
    // Les compteurs ne reculent pas : un EventId d'avant le saut n'est pas réattribué.
    let e = w
        .submit(
            kind("modify-body"),
            target + DAY_S,
            modify_state(tm_ids(&w)[0], 0.0),
        )
        .unwrap();
    assert!(e.0 >= next_event, "{e:?} < {next_event}");
    // Un Cancel d'un événement inconnu est refusé proprement.
    assert!(matches!(
        w.cancel(applied),
        Err(WorldError::EventNotFound(_))
    ));
}

#[test]
fn p15b_the_host_rejects_an_unconfirmed_jump_and_executes_a_confirmed_one() {
    use pandora_world::host::{HostCommand, HostNotice, spawn};
    use std::time::{Duration, Instant};

    let fx = Fixture::load();
    let mut w = new_world(&fx, 2, default_policy());
    let tm = tm_ids(&w);
    w.submit(kind("modify-body"), t(0.5), modify_state(tm[0], 0.0))
        .unwrap();
    w.advance_to(t(1.0)).unwrap();
    let ds = std::sync::Arc::new(Fixture::load().ds);
    let host = spawn(w, Fixture::load().root, ds).unwrap();
    host.send(HostCommand::Pause(true)).unwrap();
    let target = t(300.0);
    let wait_for = |pred: &dyn Fn(&HostNotice) -> bool| {
        let begun = Instant::now();
        let mut seen = Vec::new();
        while begun.elapsed() < Duration::from_secs(60) {
            seen.extend(host.notices());
            if seen.iter().any(pred) {
                return seen;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!("notice attendue absente : {seen:?}");
    };
    // Attend que la production s'arrête (pause prise en compte), puis fige le hachage.
    let mut last = host.time_tdb_s();
    for _ in 0..200 {
        std::thread::sleep(Duration::from_millis(50));
        let now = host.time_tdb_s();
        if now == last {
            break;
        }
        last = now;
    }
    let hash = host.state_hash();
    host.send(HostCommand::Jump(target)).unwrap();
    let seen = wait_for(&|n| matches!(n, HostNotice::Rejected { .. }));
    let rejected = seen
        .iter()
        .find_map(|n| match n {
            HostNotice::Rejected { key, args } => Some((key.0.to_string(), args.clone())),
            _ => None,
        })
        .unwrap();
    assert_eq!(rejected.0, "world-jump-drops-runtime-objects");
    assert!(
        rejected
            .1
            .contains(&("applied_events".to_owned(), "1".to_owned()))
    );
    assert!(
        rejected
            .1
            .contains(&("target_tdb_s".to_owned(), format!("{target:e}"))),
        "la notice porte la date visée : {:?}",
        rejected.1
    );
    assert_eq!(host.state_hash(), hash, "monde inchangé");
    assert!(
        !seen
            .iter()
            .any(|n| matches!(n, HostNotice::Progress { .. })),
        "un rejet n'annonce aucune progression"
    );
    host.send(HostCommand::JumpConfirmed(target)).unwrap();
    let seen = wait_for(&|n| matches!(n, HostNotice::Notice { .. }));
    assert!(
        !seen
            .iter()
            .any(|n| matches!(n, HostNotice::Rejected { .. }))
    );
    let (key, args) = seen
        .iter()
        .find_map(|n| match n {
            HostNotice::Notice { key, args } => Some((key.0.to_string(), args.clone())),
            _ => None,
        })
        .unwrap();
    assert_eq!(key, "world-jump-changes-dropped");
    assert!(args.contains(&("target_tdb_s".to_owned(), format!("{target:e}"))));
    assert_eq!(host.earliest_tdb_s(), target);
    // Le monde saute sans plus rien perdre : un second saut n'a besoin d'aucune confirmation.
    host.send(HostCommand::Jump(t(400.0))).unwrap();
    let seen = wait_for(
        &|n| matches!(n, HostNotice::Progress { replay_fraction } if *replay_fraction == 1.0),
    );
    assert!(
        !seen
            .iter()
            .any(|n| matches!(n, HostNotice::Rejected { .. }))
    );
    host.stop().unwrap();
    let _ = t0();
}
