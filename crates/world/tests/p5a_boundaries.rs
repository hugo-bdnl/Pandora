//! Lot P5a, corrections de revue : les frontières des événements sur masses-tests.
//!
//! | Test | Correction |
//! |---|---|
//! | `c2_overlap_at_te_is_refused_before_any_write_wherever_te_falls_in_the_block` | recouvrement d'un corps massif à `t_e`, primaire compris |
//! | `c3_free_fall_and_a_traversal_of_the_sun_are_contacts_with_the_primary` | contact avec le primaire (lot P6b ; résolution : P6c1) |
//! | `c4_a_falling_particle_is_a_contact_and_leaves_the_other_particles_exact` | contact sans effet sur les autres particules (P6b) |
//! | `c5_an_add_in_a_world_without_test_masses_or_after_removing_them_all_equals_the_populated_world` | `AddObject` en milieu de bloc sans masse-test |
//! | `c6_an_imported_scheduled_add_is_not_lost_by_a_retroactive_submit` | `created_object_ids`, compteur à l'import |
//! | `c7_a_negative_zero_epoch_is_the_same_instant_as_zero` | clé `-0.0` normalisée |
//! | `c8_an_object_added_with_another_provenance_is_omitted_before_its_creation` | `created_after` lit l'événement créateur |
//! | `c8b_publish_fails_only_when_the_instant_is_unreadable_for_every_object` | `publish` ne casse pas pour un objet |
//! | `p9b_a_retroactive_free_fall_is_applied_not_refused` | chute rétroactive appliquée, plus d'échec (P6b) |
//! | `p9c_a_diving_second_change_is_applied_not_skipped` | second changement plongeant appliqué, plus ignoré (P6b) |
//! | `the_host_announces_applied_and_skipped_events` | `announce`, `EventApplied`, `EventSkipped` |
//! | `classification_outside_an_nbody_region_and_for_a_static_role` | `classify` hors N-corps, rôle `Static` |
//! | `removing_the_primary_is_refused_outside_nbody_regions_and_valid_in_them` | primaire figé protégé ; Soleil retiré valide (P5b) |

mod p5a_common;
mod support;

use std::sync::Arc;

use p5a_common::{
    Fixture, advance_sliced, all_objects, concrete_region, default_policy, kind, modify_state,
    new_bare_world, new_bare_world_at, new_world, new_world_registries, region_build, registries,
    registries_with, state_bits, state_json, t, tm_ids,
};
use pandora_events::{Change, EventEnvelope, EventKind, EventLog, EventOrigin};
use pandora_model::galactic::solar_system_origin;
use pandora_model::{
    CategoryRegistry, DynamicsRole, EventId, Fidelity, ObjectId, ObjectStore, Region, RegionId,
    RenderHint, StateVector,
};
use pandora_sim::constants::DAY_S;
use pandora_world::world::RegionSlot;
use pandora_world::{EventClass, EventStatus, FrozenRegion, ReplaySlice, World, WorldError};
use serde_json::json;

fn json_state(s: StateVector) -> serde_json::Value {
    serde_json::to_value(s).unwrap()
}

/// État d'un corps dans le repère local, lu dans un monde sans masse-test avancé à `days`.
fn body_at(fx: &Fixture, id: ObjectId, days: f64) -> StateVector {
    let mut w = new_bare_world(fx, 1);
    w.advance_to(t(days)).unwrap();
    w.local_state_of(id, t(days)).unwrap()
}

fn shifted(s: StateVector, dr: [f64; 3], dv: [f64; 3]) -> StateVector {
    StateVector {
        position_m: [0, 1, 2].map(|k| s.position_m[k] + dr[k]),
        velocity_m_per_s: [0, 1, 2].map(|k| s.velocity_m_per_s[k] + dv[k]),
    }
}

#[test]
fn c2_overlap_at_te_is_refused_before_any_write_wherever_te_falls_in_the_block() {
    let fx = Fixture::load();
    let mut control = new_world(&fx, 2, default_policy());
    control.advance_to(t(60.0)).unwrap();
    let tm = tm_ids(&control);
    // Milieu de bloc, borne de bloc, autre milieu de bloc : le résultat est le même.
    for days in [10.0, 32.0, 45.5] {
        let sun = body_at(&fx, ObjectId(0), days);
        let earth = body_at(&fx, ObjectId(3), days);
        let inside_sun = shifted(sun, [3.0e8, 0.0, 0.0], [0.0; 3]);
        let inside_earth = shifted(earth, [1.0e6, 0.0, 0.0], [0.0; 3]);
        let cases = [
            (
                "SetState dans le Soleil (primaire)",
                "modify-body",
                json!({ "object": tm[0].0, "state": json_state(inside_sun) }),
            ),
            (
                "SetState dans la Terre",
                "modify-body",
                json!({ "object": tm[1].0, "state": json_state(inside_earth) }),
            ),
            (
                "AddObject dans le Soleil",
                "fake-add",
                json!({ "state": json_state(inside_sun) }),
            ),
        ];
        for (name, event_kind, payload) in cases {
            let mut w = new_world(&fx, 2, default_policy());
            let e = w.submit(kind(event_kind), t(days), payload).unwrap();
            w.advance_to(t(60.0)).unwrap();
            let Some(EventStatus::Skipped(reason)) = w.event_status(e) else {
                panic!(
                    "{name} à +{days} j : ignoré attendu, {:?}",
                    w.event_status(e)
                );
            };
            assert_eq!(reason.key, "world-event-overlap", "{name} à +{days} j");
            assert_eq!(
                w.state_hash(),
                control.state_hash(),
                "{name} : monde intact"
            );
            assert_eq!(all_objects(&w), all_objects(&control), "{name}");
        }
        // Hors de toute sphère : appliqué.
        let mut w = new_world(&fx, 2, default_policy());
        let e = w
            .submit(kind("modify-body"), t(days), modify_state(tm[0], 0.0))
            .unwrap();
        w.advance_to(t(60.0)).unwrap();
        assert_eq!(w.event_status(e), Some(EventStatus::Applied), "+{days} j");
    }
}

/// Chute libre depuis `r` mètres du Soleil, ou passage de périhélie `q`, ajoutés en milieu de bloc (+5 j).
fn doomed(region: &pandora_world::NBodyRegion<pandora_sim::Ias15>, tangential: f64) -> Change {
    use pandora_world::RegionPropagator;
    let sun = region.state(0, t(5.0)).unwrap();
    Change::AddObject {
        object: support::object(1 << 40, "test_mass", "doomed", 0, 0.0, 0.0),
        state: Some(shifted(sun, [1.5e11, 0.0, 0.0], [0.0, tangential, 0.0])),
    }
}

#[test]
fn c3_free_fall_and_a_traversal_of_the_sun_are_contacts_with_the_primary() {
    use pandora_world::RegionPropagator;
    let fx = Fixture::load();
    let build = region_build(&fx, p5a_common::t0());
    // (a) Chute libre à 1,45e11 m, v = 0 : arrivée au Soleil après ~61 j (le monde s'arrêtait sur une singularité).
    let mut region = concrete_region(&build);
    region.advance_to(t(5.0)).unwrap();
    let sun = region.state(0, t(5.0)).unwrap();
    let fall = Change::AddObject {
        object: support::object(1 << 40, "test_mass", "fall", 0, 0.0, 0.0),
        state: Some(shifted(sun, [1.45e11, 0.0, 0.0], [0.0; 3])),
    };
    region.apply(&fall, None).expect("l'ajout rejoint le bloc");
    // Lot P6b : la « surface = erreur » est devenue un contact ; la région ne le résout pas encore (P6c1) : l'avance
    // réussit et le propagateur rend le contact (corps 0 = Soleil) dans la fenêtre de chute (~61 j après l'ajout).
    region
        .advance_to(t(120.0))
        .expect("plus d'erreur au primaire");
    let contacts = region.propagator().contacts();
    assert_eq!(contacts.len(), 1, "{contacts:?}");
    assert_eq!(contacts[0].body, 0);
    assert!(
        (t(5.0) + 55.0 * DAY_S..t(5.0) + 70.0 * DAY_S).contains(&contacts[0].t_tdb_s),
        "{}",
        (contacts[0].t_tdb_s - t(5.0)) / DAY_S
    );
    // (b) Traversée : périhélie q = 3e8 m < R☉ (6,957e8 m), `v_t = sqrt(2 mu q) / r`.
    let mut region = concrete_region(&build);
    region.advance_to(t(5.0)).unwrap();
    let crossing = doomed(&region, 1880.0);
    region.apply(&crossing, None).unwrap();
    region
        .advance_to(t(150.0))
        .expect("plus d'erreur au primaire");
    let contacts = region.propagator().contacts();
    assert_eq!(contacts.len(), 1, "{contacts:?}");
    assert_eq!(contacts[0].body, 0);
    assert!(contacts[0].t_tdb_s > t(5.0) && contacts[0].t_tdb_s < t(150.0));
    // Témoin : périhélie 3e9 m (> R☉), même construction, aucune erreur.
    let mut region = concrete_region(&build);
    region.advance_to(t(5.0)).unwrap();
    let outside = doomed(&region, 5948.0);
    region.apply(&outside, None).unwrap();
    region.advance_to(t(150.0)).expect("orbite hors du Soleil");
}

#[test]
fn c4_a_falling_particle_is_a_contact_and_leaves_the_other_particles_exact() {
    use pandora_world::RegionPropagator;
    let fx = Fixture::load();
    let build = region_build(&fx, p5a_common::t0());
    let tm_locals = 14..32;
    let states =
        |r: &pandora_world::NBodyRegion<pandora_sim::Ias15>, at: f64| -> Vec<StateVector> {
            tm_locals.clone().map(|i| r.state(i, at).unwrap()).collect()
        };
    let mut region = concrete_region(&build);
    region.advance_to(t(5.0)).unwrap();
    let before = states(&region, t(5.0));
    assert_eq!(before.len(), 18);
    let sun = region.state(0, t(5.0)).unwrap();
    let fall = Change::AddObject {
        object: support::object(1 << 40, "test_mass", "fall", 0, 0.0, 0.0),
        state: Some(shifted(sun, [1.45e11, 0.0, 0.0], [0.0; 3])),
    };
    region.apply(&fall, None).unwrap();
    // Lot P6b : plus d'échec, un contact (non résolu avant P6c1). La particule tombée ne perturbe aucune autre.
    region
        .advance_to(t(120.0))
        .expect("plus d'erreur au primaire");
    let contacts = region.propagator().contacts();
    assert_eq!(contacts.len(), 1, "{contacts:?}");
    assert_eq!(contacts[0].body, 0);
    let mut control = concrete_region(&build);
    control.advance_to(t(5.0)).unwrap();
    control.advance_to(t(120.0)).unwrap();
    assert!(control.propagator().contacts().is_empty());
    assert_eq!(states(&region, t(120.0)), states(&control, t(120.0)));
}

#[test]
fn c5_an_add_in_a_world_without_test_masses_or_after_removing_them_all_equals_the_populated_world()
{
    let fx = Fixture::load();
    let payload = json!({ "state": state_json(0.0) });
    // Référence : monde peuplé, l'ajout à +10 j.
    let mut populated = new_world(&fx, 2, default_policy());
    let e = populated
        .submit(kind("fake-add"), t(10.0), payload.clone())
        .unwrap();
    let added = ObjectId(p5a_common::id_of(&populated, e));
    // (a) Monde SANS masse-test : ajout à +10 j (milieu de bloc), puis jusqu'à +90 j.
    let mut bare = new_bare_world(&fx, 2);
    bare.submit(kind("fake-add"), t(10.0), payload.clone())
        .unwrap();
    // (b) 18 masses retirées à +5 j, ajout à +40 j (milieu du bloc 32 à 64 j).
    let mut emptied = new_world(&fx, 2, default_policy());
    for id in tm_ids(&emptied) {
        emptied
            .submit(kind("remove-body"), t(5.0), json!({ "object": id.0 }))
            .unwrap();
    }
    let late = emptied
        .submit(kind("fake-add"), t(40.0), payload.clone())
        .unwrap();
    let late_id = ObjectId(p5a_common::id_of(&emptied, late));
    let mut populated_late = new_world(&fx, 2, default_policy());
    populated_late
        .submit(kind("fake-add"), t(40.0), payload.clone())
        .unwrap();
    for days in [20.0, 50.0, 90.0] {
        for w in [&mut populated, &mut bare, &mut emptied, &mut populated_late] {
            w.advance_to(t(days)).unwrap();
        }
        // Par indépendance (D5), la particule ajoutée suit la même trajectoire quelles que soient les autres.
        assert_eq!(
            state_bits(&bare, added),
            state_bits(&populated, added),
            "monde nu à +{days} j"
        );
        if days >= 50.0 {
            assert_eq!(
                state_bits(&emptied, late_id),
                state_bits(
                    &populated_late,
                    ObjectId(p5a_common::id_of(&populated_late, EventId(0)))
                ),
                "monde vidé à +{days} j"
            );
        }
    }
    for w in [&bare, &emptied] {
        assert!(
            w.event_statuses()
                .values()
                .all(|s| *s == EventStatus::Applied),
            "{:?}",
            w.event_statuses()
        );
    }
}

#[test]
fn c6_an_imported_scheduled_add_is_not_lost_by_a_retroactive_submit() {
    let fx = Fixture::load();
    let mut exporter = new_world(&fx, 2, default_policy());
    let planned = exporter
        .submit(
            kind("fake-add"),
            t(30.0),
            json!({ "state": state_json(0.0) }),
        )
        .unwrap();
    let planned_object = p5a_common::id_of(&exporter, planned);
    let log = exporter.event_log().clone();
    // Import : le compteur d'objets passe au-delà de l'identifiant que le journal crée.
    let mut w = new_world(&fx, 2, default_policy())
        .with_event_log(log)
        .unwrap();
    assert!(w.next_runtime_object_id() > planned_object);
    w.advance_to(t(40.0)).unwrap();
    // Saisie rétroactive d'un autre ajout : ni identifiant réattribué, ni ajout perdu.
    let other = w
        .submit(
            kind("fake-add"),
            t(20.0),
            json!({ "state": state_json(1.0) }),
        )
        .unwrap();
    let other_object = p5a_common::id_of(&w, other);
    assert_ne!(other_object, planned_object);
    w.advance_to(t(60.0)).unwrap();
    assert!(w.objects().get(ObjectId(planned_object)).is_some());
    assert!(w.objects().get(ObjectId(other_object)).is_some());
    assert!(
        w.event_statuses()
            .values()
            .all(|s| *s == EventStatus::Applied),
        "{:?}",
        w.event_statuses()
    );
}

#[test]
fn c7_a_negative_zero_epoch_is_the_same_instant_as_zero() {
    let fx = Fixture::load();
    // Ancre à J2000 TDB = 0,0 s : l'époque -0.0 est valide et doit se trier comme 0.0 (après les événements de `seq` plus
    // petit), pas avant eux.
    let mut w = new_bare_world_at(&fx, 0.0, 1);
    let payload = json!({ "tm": 0, "state": state_json(0.0), "list": [] });
    let first = w
        .submit(kind("fake-changes"), 0.0, payload.clone())
        .unwrap();
    let second = w
        .submit(kind("fake-changes"), -0.0, payload.clone())
        .unwrap();
    let order: Vec<_> = w.event_log().iter().map(|e| e.id).collect();
    assert_eq!(order, vec![first, second], "ordre de `seq`");
    assert!(w.event_log().iter().all(|e| e.epoch_tdb_s.to_bits() == 0));
    w.advance_to(DAY_S).unwrap();
    assert_eq!(w.event_status(second), Some(EventStatus::Applied));
    // Import : un journal dont une enveloppe porte -0.0 est normalisé de même.
    let envelope = |id, seq, epoch| EventEnvelope {
        id: EventId(id),
        seq,
        epoch_tdb_s: epoch,
        kind: EventKind("fake-changes".to_owned()),
        schema_version: 1,
        origin: EventOrigin::User,
        payload: payload.clone(),
    };
    let raw = EventLog::empty()
        .with(envelope(10, 10, 0.0))
        .unwrap()
        .with(envelope(11, 11, -0.0))
        .unwrap();
    let imported = new_bare_world_at(&fx, 0.0, 1).with_event_log(raw).unwrap();
    let ids: Vec<u64> = imported.event_log().iter().map(|e| e.id.0).collect();
    assert_eq!(ids, vec![10, 11]);
    assert!(
        imported
            .event_log()
            .iter()
            .all(|e| e.epoch_tdb_s.to_bits() == 0)
    );
}

#[test]
fn c8_an_object_added_with_another_provenance_is_omitted_before_its_creation() {
    let fx = Fixture::load();
    let mut w = new_world(&fx, 2, default_policy());
    let e = w
        .submit(
            kind("fake-add"),
            t(10.0),
            json!({ "state": state_json(0.0), "provenance": "estimated" }),
        )
        .unwrap();
    let added = ObjectId(p5a_common::id_of(&w, e));
    w.advance_to(t(30.0)).unwrap();
    let object = w.objects().get(added).unwrap();
    assert!(
        !matches!(object.provenance, pandora_model::Provenance::Created { .. }),
        "l'objet n'a pas de provenance Created"
    );
    let mut frame = support::empty_frame();
    let omitted = w
        .publish_reporting(t(5.0), &mut frame)
        .expect("pas d'erreur");
    assert!(omitted.is_empty());
    assert_eq!(frame.test_mass_positions.len(), 18);
    assert!(w.state_at(added, t(5.0)).is_none());
    w.publish(t(20.0), &mut frame).unwrap();
    assert_eq!(frame.test_mass_positions.len(), 19);
    // Rewind avant la création : l'objet n'est plus au magasin, rien ne reste de l'association.
    w.rewind_to(t(5.0)).unwrap();
    assert!(w.objects().get(added).is_none());
    w.publish(t(5.0), &mut frame).unwrap();
    assert_eq!(frame.test_mass_positions.len(), 18);
}

#[test]
fn c8b_publish_fails_only_when_the_instant_is_unreadable_for_every_object() {
    let fx = Fixture::load();
    let mut w = new_world(&fx, 2, default_policy());
    w.advance_to(t(40.0)).unwrap();
    let mut frame = support::empty_frame();
    // Instant lisible : aucun objet omis.
    assert!(w.publish_reporting(t(35.0), &mut frame).unwrap().is_empty());
    assert_eq!(
        (frame.objects.len(), frame.test_mass_positions.len()),
        (14, 18)
    );
    // Instant illisible pour tous (avant l'ancre) : l'échec est rendu, l'hôte se replie sur l'instant du monde.
    assert!(w.publish(t(-1000.0), &mut frame).is_err());
}

#[test]
fn p9b_a_retroactive_free_fall_is_applied_not_refused() {
    let fx = Fixture::load();
    let sun = body_at(&fx, ObjectId(0), 5.0);
    let fall = shifted(sun, [1.45e11, 0.0, 0.0], [0.0; 3]);
    let mut w = new_world(&fx, 2, default_policy());
    let tm = tm_ids(&w);
    advance_sliced(&mut w, t(100.0), 10.0, 1.0);
    let (hash, log, objects, statuses, time) = (
        w.state_hash(),
        w.event_log().clone(),
        all_objects(&w),
        w.event_statuses(),
        w.time_tdb_s(),
    );
    // Saisie rétroactive d'une chute libre : le rejeu atteint le Soleil vers +66 j. Lot P6b : plus d'échec, un contact que
    // le monde ne résout pas encore (P6c2) ; l'événement est appliqué et le monde diffère du témoin.
    let (id, _) = w
        .submit_with_progress(
            kind("modify-body"),
            t(5.0),
            json!({ "object": tm[0].0, "state": json_state(fall) }),
            &mut |_| ReplaySlice::default(),
        )
        .expect("plus d'erreur au primaire");
    assert_eq!(w.event_status(id), Some(EventStatus::Applied));
    assert_eq!(w.event_log().iter().count(), log.iter().count() + 1);
    assert_ne!(w.state_hash(), hash);
    assert_eq!(w.time_tdb_s().to_bits(), time.to_bits());
    let _ = (&objects, &statuses);
    let mut control = new_world(&fx, 2, default_policy());
    control.advance_to(t(100.0)).unwrap();
    w.advance_to(t(110.0)).unwrap();
    control.advance_to(t(110.0)).unwrap();
    assert_ne!(w.state_hash(), control.state_hash());
}

#[test]
fn p9c_a_diving_second_change_is_applied_not_skipped() {
    let fx = Fixture::load();
    let sun = body_at(&fx, ObjectId(0), 10.0);
    // Juste hors du Soleil (la règle de recouvrement ne s'applique pas) mais plongeant vers lui.
    let diving = shifted(sun, [7.5e8, 0.0, 0.0], [-1.0e5, 0.0, 0.0]);
    let mut w = new_world(&fx, 2, default_policy());
    let tm = tm_ids(&w);
    let e = w
        .submit(
            kind("fake-two"),
            t(10.0),
            json!({ "a": tm[0].0, "b": tm[1].0, "state": state_json(0.0), "state_b": json_state(diving) }),
        )
        .unwrap();
    let mut control = new_world(&fx, 2, default_policy());
    for days in [10.0, 33.0] {
        w.advance_to(t(days)).unwrap();
        control.advance_to(t(days)).unwrap();
    }
    // Lot P6b : plus d'échec numérique. Le second changement est appliqué (contact non résolu avant P6c2) et le monde
    // diffère du témoin après l'instant de l'événement.
    assert_eq!(w.event_status(e), Some(EventStatus::Applied));
    assert_ne!(w.state_hash(), control.state_hash());
}

#[test]
fn the_host_announces_applied_and_skipped_events() {
    use pandora_world::host::{HostCommand, HostNotice, spawn};
    use std::time::{Duration, Instant};

    let fx = Fixture::load();
    let mut w = new_world(&fx, 2, default_policy());
    let tm = tm_ids(&w);
    let ok = w
        .submit(kind("modify-body"), t(1.0), modify_state(tm[0], 0.0))
        .unwrap();
    let skipped = w
        .submit(
            kind("modify-body"),
            t(2.0),
            modify_state(ObjectId(987_654_321), 0.0),
        )
        .unwrap();
    let host = spawn(w, Fixture::load().root, Arc::new(Fixture::load().ds)).unwrap();
    host.send(HostCommand::SetWarp(5.0 * DAY_S)).unwrap();
    let begun = Instant::now();
    let mut seen = Vec::new();
    while begun.elapsed() < Duration::from_secs(60) {
        seen.extend(host.notices());
        let applied = seen
            .iter()
            .any(|n| matches!(n, HostNotice::EventApplied(e) if *e == ok));
        let skipped_seen = seen
            .iter()
            .any(|n| matches!(n, HostNotice::EventSkipped { event, .. } if *event == skipped));
        if applied && skipped_seen {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    host.stop().unwrap();
    assert!(
        seen.iter()
            .any(|n| matches!(n, HostNotice::EventApplied(e) if *e == ok)),
        "{seen:?}"
    );
    let reason = seen
        .iter()
        .find_map(|n| match n {
            HostNotice::EventSkipped {
                event, key, args, ..
            } if *event == skipped => Some((key.0.to_string(), args.clone())),
            _ => None,
        })
        .expect("EventSkipped");
    // Depuis le lot P5b un corps massif est une cible valide : l'événement ignoré vise un objet inconnu.
    assert_eq!(reason.0, "model-unknown-object");
    assert!(
        reason
            .1
            .contains(&("object".to_owned(), "987654321".to_owned()))
    );
    // L'événement ignoré n'est pas annoncé comme appliqué.
    assert!(
        !seen
            .iter()
            .any(|n| matches!(n, HostNotice::EventApplied(e) if *e == skipped))
    );
}

/// Monde à une région figée (id 1) : un massif `100` (primaire), une masse-test `101`, un objet statique `102`.
fn frozen_world() -> World {
    frozen_world_with(&[], &Arc::default())
}

/// Propagateur figé dont les `bad` locaux deviennent illisibles quand `broken` est levé (panne d'un seul objet).
struct Flaky {
    inner: FrozenRegion,
    bad: Vec<usize>,
    broken: Arc<std::sync::atomic::AtomicBool>,
}

impl pandora_world::RegionPropagator for Flaky {
    fn fidelity(&self) -> Fidelity {
        self.inner.fidelity()
    }
    fn model(&self) -> pandora_model::ModelId {
        self.inner.model()
    }
    fn time_tdb_s(&self) -> f64 {
        self.inner.time_tdb_s()
    }
    fn advance_to(&mut self, t: f64) -> Result<Vec<pandora_sim::Contact>, WorldError> {
        self.inner.advance_to(t)
    }
    fn state(&self, local: usize, t: f64) -> Result<StateVector, WorldError> {
        if self.broken.load(std::sync::atomic::Ordering::SeqCst) && self.bad.contains(&local) {
            return Err(WorldError::Sim(pandora_sim::SimError::Invalid(format!(
                "panne simulée du local {local}"
            ))));
        }
        self.inner.state(local, t)
    }
    fn apply(&mut self, c: &Change, local: Option<usize>) -> Result<(), WorldError> {
        self.inner.apply(c, local)
    }
    fn snapshot(&self) -> Box<dyn pandora_world::PropagatorSnapshot> {
        self.inner.snapshot()
    }
    fn restore(&mut self, s: &dyn pandora_world::PropagatorSnapshot) -> Result<(), WorldError> {
        self.inner.restore(s)
    }
    fn can_restore(&self, s: &dyn pandora_world::PropagatorSnapshot) -> Result<(), WorldError> {
        self.inner.can_restore(s)
    }
    fn hash_into(&self, h: &mut sha2::Sha256) {
        self.inner.hash_into(h);
    }
}

/// Monde figé de trois objets dont les locaux `bad` deviendront illisibles quand `broken` sera levé.
fn frozen_world_with(bad: &[usize], broken: &Arc<std::sync::atomic::AtomicBool>) -> World {
    use p5a_common::config;
    use pandora_world::world::World as W;
    let rock = Arc::new(support::TestCategory::new(
        "rock",
        DynamicsRole::Massive,
        RenderHint::Point,
    ));
    let dust = Arc::new(support::TestCategory::new(
        "dust",
        DynamicsRole::TestMass,
        RenderHint::Point,
    ));
    let fixed = Arc::new(support::TestCategory::new(
        "fixed",
        DynamicsRole::Static,
        RenderHint::Point,
    ));
    let categories = CategoryRegistry::new()
        .register(rock)
        .and_then(|r| r.register(dust))
        .and_then(|r| r.register(fixed))
        .unwrap();
    let store = ObjectStore::empty()
        .with_objects(
            [
                support::object(100, "rock", "a", 1, 1.0e10, 0.0),
                support::object(101, "dust", "b", 1, 0.0, 0.0),
                support::object(102, "fixed", "c", 1, 0.0, 0.0),
            ],
            &categories,
        )
        .unwrap();
    let states = (0..3)
        .map(|k| StateVector {
            position_m: [1.0e9 * f64::from(k), 0.0, 0.0],
            velocity_m_per_s: [0.0; 3],
        })
        .collect();
    let slot = RegionSlot {
        region: Region {
            id: RegionId(1),
            name: "frozen".to_owned(),
            origin: solar_system_origin(),
            fidelity: Fidelity::Frozen,
            primary: Some(ObjectId(100)),
        },
        propagator: Box::new(Flaky {
            inner: FrozenRegion::new(0.0, states).unwrap(),
            bad: bad.to_vec(),
            broken: Arc::clone(broken),
        }),
        locals: vec![ObjectId(100), ObjectId(101), ObjectId(102)],
    };
    W::from_parts(
        categories.clone(),
        store,
        vec![slot],
        0.0,
        config(1, default_policy()),
    )
    .unwrap()
    .with_registries(Arc::new(registries_with(categories)))
}

fn run_frozen(list: &[&str]) -> (World, EventId) {
    let mut w = frozen_world();
    let e = w
        .submit(
            kind("fake-changes"),
            10.0,
            json!({ "tm": 101, "massive": 100, "state": state_json(0.0), "list": list }),
        )
        .unwrap();
    w.advance_to(20.0).unwrap();
    (w, e)
}

#[test]
fn classification_outside_an_nbody_region_and_for_a_static_role() {
    // Région figée : aucune coupe ni blocs, chaque changement est une application « telle quelle » (classe locale),
    // même sur un corps massif ; comportement conservé en P5a, l'arbitrage de la classe `Region` est en P5d.
    let w = frozen_world();
    let state = StateVector {
        position_m: [1.0, 2.0, 3.0],
        velocity_m_per_s: [0.0; 3],
    };
    for change in [
        Change::SetState {
            id: ObjectId(100),
            state,
        },
        Change::SetState {
            id: ObjectId(101),
            state,
        },
        Change::SetState {
            id: ObjectId(102),
            state,
        },
        Change::RemoveObject { id: ObjectId(101) },
    ] {
        assert_eq!(
            w.classify_changes(std::slice::from_ref(&change)).unwrap(),
            EventClass::TestMass,
            "{change:?}"
        );
    }
    for (list, applied) in [
        (&["massive_set_state"][..], true),
        (&["massive_set_gm"], true),
        (&["tm_set_state"], true),
        (&["tm_remove"], true),
        (&[], true),
    ] {
        let (w, e) = run_frozen(list);
        assert_eq!(
            w.event_status(e) == Some(EventStatus::Applied),
            applied,
            "{list:?} : {:?}",
            w.event_status(e)
        );
    }
    // Rôle `Static` dans une région N-corps : traité comme un changement du massif.
    let fx = Fixture::load();
    let categories = pandora_content::builtin()
        .unwrap()
        .categories
        .register(Arc::new(support::TestCategory::new(
            "fixed",
            DynamicsRole::Static,
            RenderHint::Point,
        )))
        .unwrap();
    let solar = new_world_registries(&fx, registries_with(categories));
    let add = Change::AddObject {
        object: support::object(1 << 42, "fixed", "f", 0, 0.0, 0.0),
        state: Some(state),
    };
    assert_eq!(solar.classify_changes(&[add]).unwrap(), EventClass::Massive);
}

#[test]
fn removing_the_primary_is_refused_outside_nbody_regions_and_valid_in_them() {
    // Région figée : le primaire (100) ne se retire pas ; une autre cible oui.
    let (w, e) = run_frozen(&["massive_remove"]);
    let Some(EventStatus::Skipped(reason)) = w.event_status(e) else {
        panic!("ignoré attendu : {:?}", w.event_status(e));
    };
    assert_eq!(reason.key, "world-event-removes-primary");
    assert!(w.objects().get(ObjectId(100)).is_some());
    // Région N-corps (lot P5b, spec § 5.3) : le retrait du Soleil est VALIDE, la région n'a plus de primaire.
    let fx = Fixture::load();
    let mut solar = new_world(&fx, 2, default_policy());
    let tm = tm_ids(&solar);
    let e = solar
        .submit(
            kind("fake-changes"),
            t(5.0),
            json!({ "tm": tm[0].0, "massive": 0, "state": state_json(0.0), "list": ["massive_remove"] }),
        )
        .unwrap();
    solar.advance_to(t(10.0)).unwrap();
    assert_eq!(solar.event_status(e), Some(EventStatus::Applied));
    assert!(solar.objects().get(ObjectId(0)).is_none());
    assert_eq!(solar.regions()[0].primary, None);
    let _ = registries;
}

#[test]
fn the_host_reports_an_omitted_object_once_and_a_total_failure_once() {
    use pandora_world::HostNotice;
    use pandora_world::host::{
        HostCommand, NOTICE_PUBLISH_FAILED, NOTICE_PUBLISH_OBJECT_OMITTED, spawn,
    };
    use std::sync::atomic::{AtomicBool, Ordering};

    let fx = Fixture::load();
    // Un objet (102) sans état dans sa région : illisible seul, les deux autres sont publiés.
    let broken = Arc::new(AtomicBool::new(false));
    let host = spawn(frozen_world_with(&[2], &broken), fx.root, Arc::new(fx.ds)).unwrap();
    broken.store(true, Ordering::SeqCst);
    let mut frame = support::empty_frame();
    for _ in 0..5 {
        host.latest_into(0.0, &mut frame);
    }
    assert_eq!(frame.objects.len() + frame.test_mass_positions.len(), 2);
    assert!(frame.test_mass_positions.len() <= 1);
    let notices = host.notices();
    let omitted: Vec<_> = notices
        .iter()
        .filter_map(|n| match n {
            HostNotice::Notice { key, args } if key.0 == NOTICE_PUBLISH_OBJECT_OMITTED => {
                Some(args.clone())
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        omitted.len(),
        1,
        "une seule fois pour l'objet : {notices:?}"
    );
    assert!(omitted[0].contains(&("object".to_owned(), "102".to_owned())));
    assert!(omitted[0].iter().any(|(k, _)| k == "cause"));
    for _ in 0..5 {
        host.latest_into(0.0, &mut frame);
    }
    assert!(
        host.notices().is_empty(),
        "pas de répétition à chaque image"
    );
    host.send(HostCommand::SetWarp(1.0)).unwrap();
    host.stop().unwrap();

    // Aucun état du tout : l'image est vide, l'échec est signalé (une fois), jamais avalé.
    let fx = Fixture::load();
    let broken = Arc::new(AtomicBool::new(false));
    let host = spawn(
        frozen_world_with(&[0, 1, 2], &broken),
        fx.root,
        Arc::new(fx.ds),
    )
    .unwrap();
    broken.store(true, Ordering::SeqCst);
    for _ in 0..5 {
        host.latest_into(0.0, &mut frame);
    }
    assert!(frame.objects.is_empty() && frame.test_mass_positions.is_empty());
    let failed = host
        .notices()
        .iter()
        .filter(|n| matches!(n, HostNotice::Notice { key, .. } if key.0 == NOTICE_PUBLISH_FAILED))
        .count();
    assert_eq!(failed, 1);
    host.stop().unwrap();
}

#[test]
fn an_imported_object_id_at_u64_max_saturates_the_counters_without_overflow() {
    let fx = Fixture::load();
    let envelope = EventEnvelope {
        id: EventId(u64::MAX),
        seq: u64::MAX,
        epoch_tdb_s: t(30.0),
        kind: kind("fake-add"),
        schema_version: 1,
        origin: EventOrigin::User,
        payload: json!({ "object": u64::MAX, "state": state_json(0.0) }),
    };
    let log = EventLog::empty().with(envelope).unwrap();
    let w = new_world(&fx, 1, default_policy())
        .with_event_log(log)
        .unwrap();
    assert_eq!(w.next_runtime_object_id(), u64::MAX);
}
// ---------------------------------------------------------------------------------------------------------
// Remise en état après un VRAI échec numérique (lot P6b : la chute au Soleil n'en est plus un, c'est un contact).
// Déclencheur encore atteignable depuis l'API du monde : une vitesse démesurée (1e308 m/s), valide à la saisie, qui
// fait déborder la position au premier sous-pas (« valeur non finie dans le pas d'une masse-test »).

/// Vitesse qui fait déborder la position en un sous-pas.
const OVERFLOW_SPEED_M_PER_S: f64 = 1.0e308;

#[test]
fn c4r_a_failed_propagation_leaves_the_other_particles_exact() {
    use pandora_world::RegionPropagator;
    let fx = Fixture::load();
    let build = region_build(&fx, p5a_common::t0());
    let tm_locals = 14..32;
    let states =
        |r: &pandora_world::NBodyRegion<pandora_sim::Ias15>, at: f64| -> Vec<StateVector> {
            tm_locals.clone().map(|i| r.state(i, at).unwrap()).collect()
        };
    let mut region = concrete_region(&build);
    region.advance_to(t(5.0)).unwrap();
    let before = states(&region, t(5.0));
    assert_eq!(before.len(), 18);
    let sun = region.state(0, t(5.0)).unwrap();
    let bad = Change::AddObject {
        object: support::object(1 << 40, "test_mass", "overflow", 0, 0.0, 0.0),
        state: Some(shifted(
            sun,
            [1.0e11, 0.0, 0.0],
            [OVERFLOW_SPEED_M_PER_S, 0.0, 0.0],
        )),
    };
    // L'ajout rejoint le bloc par un rattrapage qui déborde : échec réel de `apply`, rien n'est modifié.
    region
        .apply(&bad, None)
        .expect_err("une masse-test déborde numériquement");
    // Instant de la région inchangé, et les 18 autres relues exactes (retour à l'état commun de départ).
    assert_eq!(region.time_tdb_s().to_bits(), t(5.0).to_bits());
    assert_eq!(states(&region, t(5.0)), before);
    // La région reprend, sans la fautive (annulée par l'échec) : mêmes bits qu'une région qui ne l'a jamais eue.
    region.advance_to(t(120.0)).unwrap();
    let mut control = concrete_region(&build);
    control.advance_to(t(5.0)).unwrap();
    control.advance_to(t(120.0)).unwrap();
    assert_eq!(states(&region, t(120.0)), states(&control, t(120.0)));
}

#[test]
fn p9br_a_real_numerical_failure_during_a_rebuild_skips_the_event_and_restores_the_world() {
    let fx = Fixture::load();
    let sun = body_at(&fx, ObjectId(0), 5.0);
    let bad = shifted(sun, [1.0e11, 0.0, 0.0], [OVERFLOW_SPEED_M_PER_S, 0.0, 0.0]);
    let mut w = new_world(&fx, 2, default_policy());
    let tm = tm_ids(&w);
    advance_sliced(&mut w, t(100.0), 10.0, 1.0);
    let (hash, log, objects, statuses, time) = (
        w.state_hash(),
        w.event_log().clone(),
        all_objects(&w),
        w.event_statuses(),
        w.time_tdb_s(),
    );
    // Saisie rétroactive : le rejeu déborde pour de bon. Aucun événement validé n'atteint ce débordement (bornes de
    // vitesse), `fake-two` le contourne ; le monde ne rend pas d'erreur mais ignore l'événement (clé `sim-`) et revient
    // exactement à l'état d'avant : objets, instant, statuts des autres événements, état de simulation.
    let (id, _) = w
        .submit_with_progress(
            kind("fake-two"),
            t(5.0),
            json!({ "a": tm[0].0, "b": tm[1].0, "state": state_json(0.0), "state_b": json_state(bad) }),
            &mut |_| ReplaySlice::default(),
        )
        .expect("événement accepté puis ignoré");
    let Some(EventStatus::Skipped(reason)) = w.event_status(id) else {
        panic!("ignoré attendu : {:?}", w.event_status(id));
    };
    assert!(reason.key.starts_with("sim-"), "{}", reason.key);
    assert_eq!(w.event_log().iter().count(), log.iter().count() + 1);
    assert_eq!(all_objects(&w), objects);
    assert_eq!(w.time_tdb_s().to_bits(), time.to_bits());
    let after = w.event_statuses();
    for (event, status) in &statuses {
        assert_eq!(after.get(event), Some(status));
    }
    assert_eq!(w.state_hash(), hash, "état de simulation d'avant la saisie");
    // Le monde reste utilisable et juste.
    let mut control = new_world(&fx, 2, default_policy());
    control.advance_to(t(100.0)).unwrap();
    w.advance_to(t(110.0)).unwrap();
    control.advance_to(t(110.0)).unwrap();
    assert_eq!(w.state_hash(), control.state_hash());
}

#[test]
fn p9cr_a_numerical_failure_of_the_second_change_restores_the_first() {
    let fx = Fixture::load();
    let sun = body_at(&fx, ObjectId(0), 10.0);
    let bad = shifted(sun, [1.0e11, 0.0, 0.0], [OVERFLOW_SPEED_M_PER_S, 0.0, 0.0]);
    let mut w = new_world(&fx, 2, default_policy());
    let tm = tm_ids(&w);
    let e = w
        .submit(
            kind("fake-two"),
            t(10.0),
            json!({ "a": tm[0].0, "b": tm[1].0, "state": state_json(0.0), "state_b": json_state(bad) }),
        )
        .unwrap();
    let mut control = new_world(&fx, 2, default_policy());
    for days in [10.0, 33.0] {
        w.advance_to(t(days)).unwrap();
        control.advance_to(t(days)).unwrap();
        assert_eq!(w.state_hash(), control.state_hash(), "à +{days} j");
        assert_eq!(all_objects(&w), all_objects(&control));
    }
    let Some(EventStatus::Skipped(reason)) = w.event_status(e) else {
        panic!("ignoré attendu : {:?}", w.event_status(e));
    };
    assert!(reason.key.starts_with("sim-"), "{}", reason.key);
    assert_ne!(reason.key, "world-event-overlap");
}
