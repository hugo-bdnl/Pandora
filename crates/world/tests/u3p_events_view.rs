//! Lot U3p (plan U3 § 2.3, A-23 à A-25, W-8) : vue du journal sans blocage, état local de l'objet sélectionné, clé
//! distincte de la notice qui suit un saut confirmé.
//!
//! | Test | Critère du plan |
//! |---|---|
//! | `p1_events_view_status_equals_world_event_status` | p1 : mondes des tests P5a (appliqué, ignoré, planifié) |
//! | `p1_events_view_status_equals_world_event_status_with_simulation_events` | p1 : monde des tests P6c (impact) |
//! | `p2_host_events_follow_submit_cancel_rewind_and_jump` | p2 : journal et statuts à jour |
//! | `p2_host_events_never_wait_for_the_world_lock` | p2 : cache en moins de 1 ms pendant un long rejeu |
//! | `p3_selected_state_local_is_the_local_state_bit_for_bit` | p3 |
//! | `p4_a_confirmed_jump_that_loses_changes_notifies_with_its_own_key` | p4 |
//! | `p5_an_applied_notice_never_precedes_the_events_view` | revue U3, mineur 1 : vue publiée avant la notice |

mod p5a_common;
mod p6c_common;
mod support;

use std::sync::Arc;
use std::time::{Duration, Instant};

use p5a_common::{
    Fixture, anchor_only, default_policy, kind, modify_state, new_world, state_json, t, tm_ids,
};
use pandora_events::EventKey;
use pandora_model::{EventId, ObjectId, Unit};
use pandora_sim::constants::DAY_S;
use pandora_world::host::{HostCommand, HostHandle, HostNotice, spawn};
use pandora_world::{EventStatus, EventsView, World};
use serde_json::json;

const TIMEOUT: Duration = Duration::from_secs(120);

fn assert_view_equals_world(w: &World, what: &str) {
    let view: EventsView = w.events_view();
    assert_eq!(&view.log, w.event_log(), "{what} : journal");
    assert_eq!(view.applied, w.applied_cursor(), "{what} : curseur");
    for e in w.event_log().iter() {
        assert_eq!(
            view.status(e.id),
            w.event_status(e.id),
            "{what} : statut de {:?}",
            e.id
        );
    }
    assert_eq!(view.status(EventId(u64::MAX)), None, "{what} : inconnu");
    assert_eq!(
        view.status(EventId(u64::MAX)),
        w.event_status(EventId(u64::MAX))
    );
}

fn statuses(w: &World) -> Vec<Option<EventStatus>> {
    w.event_log().iter().map(|e| w.event_status(e.id)).collect()
}

#[test]
fn p1_events_view_status_equals_world_event_status() {
    let fx = Fixture::load();
    let mut w = new_world(&fx, 2, default_policy());
    let tm = tm_ids(&w);
    assert_view_equals_world(&w, "journal vide");
    let e1 = w
        .submit(
            kind("fake-add"),
            t(10.0),
            json!({ "state": state_json(0.0) }),
        )
        .unwrap();
    let x = p5a_common::id_of(&w, e1);
    let e2 = w
        .submit(kind("modify-body"), t(20.0), modify_state(ObjectId(x), 2.0))
        .unwrap();
    w.submit(kind("modify-body"), t(900.0), modify_state(tm[0], 0.0))
        .unwrap();
    assert_view_equals_world(&w, "tout planifié");
    w.advance_to(t(40.0)).unwrap();
    assert_view_equals_world(&w, "deux appliqués, un planifié");
    w.cancel(e1).unwrap();
    assert!(matches!(w.event_status(e2), Some(EventStatus::Skipped(_))));
    assert_view_equals_world(&w, "un ignoré après annulation de la cause");
    w.rewind_to(t(15.0)).unwrap();
    assert_view_equals_world(&w, "après retour arrière");
    w.advance_to(t(30.0)).unwrap();
    assert_view_equals_world(&w, "après ré-avance");
    assert!(
        statuses(&w)
            .iter()
            .any(|s| matches!(s, Some(EventStatus::Skipped(_)))),
        "le cas ignoré est bien couvert"
    );
}

#[test]
fn p1_events_view_status_equals_world_event_status_with_simulation_events() {
    let mut objs = p6c_common::solar_scene();
    let strike = p6c_common::moon_strike(
        &objs,
        100,
        &[("mass", 5.0e8, Unit::Kg), ("radius", 50.0, Unit::M)],
        0.0,
    );
    objs.push(strike);
    let mut w = p6c_common::world_of(objs, 1);
    let early = w
        .submit(
            p6c_common::kind("modify-body"),
            DAY_S / 100.0,
            json!({ "object": p6c_common::EARTH, "properties": [{ "key": "radius", "value_si": 6.0e6, "unit": "M" }] }),
        )
        .unwrap();
    assert_view_equals_world(&w, "avant l'avance");
    w.advance_to(DAY_S).unwrap();
    let impacts = p6c_common::simulation_events(&w);
    assert_eq!(impacts.len(), 1, "un impact journalisé");
    assert_eq!(w.event_status(impacts[0].id), Some(EventStatus::Applied));
    assert_view_equals_world(&w, "impact appliqué");
    w.cancel(early).unwrap();
    assert_view_equals_world(&w, "après annulation");
}

// ------------------------------------------------------------------------------------------------ hôte

fn start(world: World) -> HostHandle {
    let fx = Fixture::load();
    spawn(world, fx.root, Arc::new(fx.ds)).expect("hôte")
}

fn until(what: &str, mut pred: impl FnMut() -> bool) {
    let begun = Instant::now();
    while begun.elapsed() < TIMEOUT {
        if pred() {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("condition jamais atteinte : {what}");
}

fn first_event(host: &HostHandle) -> Option<EventId> {
    host.events().log.iter().next().map(|e| e.id)
}

#[test]
fn p2_host_events_follow_submit_cancel_rewind_and_jump() {
    let fx = Fixture::load();
    let w = new_world(&fx, 2, default_policy());
    let tm = tm_ids(&w);
    let host = start(w);
    host.send(HostCommand::Pause(true)).unwrap();
    assert!(host.events().log.is_empty());
    // Submit futur : au journal, planifié.
    host.send(HostCommand::Submit {
        kind: kind("modify-body"),
        epoch_tdb_s: t(10.0),
        payload: modify_state(tm[0], 0.0),
    })
    .unwrap();
    until("submit visible", || first_event(&host).is_some());
    let id = first_event(&host).unwrap();
    assert_eq!(host.events().status(id), Some(EventStatus::Pending));
    // Cancel : retiré.
    host.send(HostCommand::Cancel(id)).unwrap();
    until("cancel visible", || host.events().log.is_empty());
    assert_eq!(host.events().status(id), None);
    // Submit proche, laissé courir : appliqué.
    host.send(HostCommand::Submit {
        kind: kind("modify-body"),
        epoch_tdb_s: t(1.0),
        payload: modify_state(tm[0], 1.0),
    })
    .unwrap();
    until("second submit visible", || first_event(&host).is_some());
    let id = first_event(&host).unwrap();
    assert_eq!(host.events().status(id), Some(EventStatus::Pending));
    host.send(HostCommand::SetWarp(64.0 * DAY_S)).unwrap();
    host.send(HostCommand::Pause(false)).unwrap();
    until("événement appliqué", || {
        host.events().status(id) == Some(EventStatus::Applied)
    });
    host.send(HostCommand::Pause(true)).unwrap();
    // Rewind avant l'événement : de nouveau planifié, journal gardé.
    let earliest = host.earliest_tdb_s();
    host.send(HostCommand::Rewind(earliest + 0.5 * DAY_S))
        .unwrap();
    until("retour arrière visible", || {
        host.events().status(id) == Some(EventStatus::Pending)
    });
    assert_eq!(
        host.events().log.len(),
        1,
        "Rewind ne touche pas au journal"
    );
    // Saut confirmé : journal vidé.
    host.send(HostCommand::JumpConfirmed(t(300.0))).unwrap();
    until("saut visible", || host.events().log.is_empty());
    assert_eq!(host.events().status(id), None);
    host.stop().unwrap();
}

#[test]
fn p2_host_events_never_wait_for_the_world_lock() {
    let fx = Fixture::load();
    let mut w = new_world(&fx, 2, anchor_only());
    let tm = tm_ids(&w);
    let id = w
        .submit(kind("modify-body"), t(1.0), modify_state(tm[0], 0.0))
        .unwrap();
    w.advance_to(t(3_650.0)).unwrap();
    let mut host = start(w);
    host.send(HostCommand::Pause(true)).unwrap();
    until("journal publié", || first_event(&host) == Some(id));
    host.send(HostCommand::Cancel(id)).unwrap();
    // Rejeu de dix ans en cours : l'hôte tient le verrou du monde.
    let begun = Instant::now();
    let mut seen_progress = false;
    while !seen_progress {
        assert!(begun.elapsed() < TIMEOUT, "aucune progression");
        seen_progress = host.notices().iter().any(|n| {
            matches!(n, HostNotice::Progress { replay_fraction } if *replay_fraction > 0.0 && *replay_fraction < 1.0)
        });
        std::thread::sleep(Duration::from_millis(2));
    }
    let mut worst = Duration::ZERO;
    for _ in 0..50 {
        let at = Instant::now();
        let view = host.events();
        worst = worst.max(at.elapsed());
        assert_eq!(view.log.len(), 1, "cache d'avant le rejeu");
        assert_eq!(view.status(id), Some(EventStatus::Applied));
        std::thread::sleep(Duration::from_millis(2));
    }
    host.shutdown().unwrap();
    assert!(
        worst < Duration::from_millis(1),
        "events() a attendu {worst:?} pendant le rejeu"
    );
}

// ---------------------------------------------------------------------------------------- état local

fn bits(s: &pandora_model::StateVector) -> [u64; 6] {
    let p = s.position_m;
    let v = s.velocity_m_per_s;
    [p[0], p[1], p[2], v[0], v[1], v[2]].map(f64::to_bits)
}

#[test]
fn p3_selected_state_local_is_the_local_state_bit_for_bit() {
    let fx = Fixture::load();
    let mut w = new_world(&fx, 2, default_policy());
    w.advance_to(t(40.0)).unwrap();
    let at = t(25.0);
    let primary = w.regions()[0].primary.expect("primaire");
    let reference = w.local_state_of(primary, at).expect("état du primaire");
    let mut checked = 0;
    for object in w.objects().iter() {
        let selected = w.state_at(object.id, at).expect("état sélectionné");
        let local = w.local_state_of(object.id, at).expect("état local");
        assert_eq!(bits(&selected.local), bits(&local), "{:?}", object.id);
        let helio = selected.heliocentric.expect("primaire");
        if object.id == primary {
            assert_eq!(bits(&selected.local), bits(&reference));
            assert_eq!(bits(&helio), [0.0_f64; 6].map(f64::to_bits));
        }
        // `heliocentric = local - primaire` arrondi une fois : `local - heliocentric` retrouve le primaire à 2 ulp près.
        for k in 0..3 {
            let back_p = selected.local.position_m[k] - helio.position_m[k];
            let back_v = selected.local.velocity_m_per_s[k] - helio.velocity_m_per_s[k];
            let tol = |a: f64, b: f64| 2.0 * f64::EPSILON * a.abs().max(b.abs());
            assert!(
                (back_p - reference.position_m[k]).abs()
                    <= tol(selected.local.position_m[k], reference.position_m[k])
            );
            assert!(
                (back_v - reference.velocity_m_per_s[k]).abs()
                    <= tol(
                        selected.local.velocity_m_per_s[k],
                        reference.velocity_m_per_s[k]
                    )
            );
        }
        checked += 1;
    }
    assert!(checked >= 14);
}

// ------------------------------------------------------------------------------------------- notice D57

#[test]
fn p4_a_confirmed_jump_that_loses_changes_notifies_with_its_own_key() {
    let fx = Fixture::load();
    let mut w = new_world(&fx, 2, default_policy());
    let tm = tm_ids(&w);
    w.submit(kind("modify-body"), t(0.5), modify_state(tm[0], 0.0))
        .unwrap();
    w.advance_to(t(1.0)).unwrap();
    let host = start(w);
    host.send(HostCommand::Pause(true)).unwrap();
    let target = t(300.0);
    let collect = |pred: &dyn Fn(&HostNotice) -> bool| {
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
    host.send(HostCommand::Jump(target)).unwrap();
    let seen = collect(&|n| matches!(n, HostNotice::Rejected { .. }));
    let refusal = seen
        .iter()
        .find_map(|n| match n {
            HostNotice::Rejected { key, .. } => Some(key.0.to_string()),
            _ => None,
        })
        .unwrap();
    assert_eq!(refusal, "world-jump-drops-runtime-objects");
    host.send(HostCommand::JumpConfirmed(target)).unwrap();
    let seen = collect(&|n| matches!(n, HostNotice::Notice { .. }));
    let (key, args) = seen
        .iter()
        .find_map(|n| match n {
            HostNotice::Notice { key, args } => Some((key.0.to_string(), args.clone())),
            _ => None,
        })
        .unwrap();
    assert_eq!(key, "world-jump-changes-dropped");
    assert!(args.contains(&("target_tdb_s".to_owned(), format!("{target:e}"))));
    assert!(args.contains(&("applied_events".to_owned(), "1".to_owned())));
    assert!(
        !seen.iter().any(|n| matches!(
            n,
            HostNotice::Notice { key, .. } if key.0 == "world-jump-drops-runtime-objects"
        )),
        "la notice ne reprend pas la clé du refus"
    );
    host.stop().unwrap();
}

#[test]
fn event_keys_are_ordered_like_the_world_log() {
    // Garde de cohérence : le curseur de la vue se compare aux clés du journal (`EventKey`).
    let fx = Fixture::load();
    let mut w = new_world(&fx, 2, default_policy());
    let tm = tm_ids(&w);
    w.submit(kind("modify-body"), t(2.0), modify_state(tm[0], 0.0))
        .unwrap();
    w.advance_to(t(3.0)).unwrap();
    let view = w.events_view();
    let cursor = view.applied.expect("curseur");
    assert!(view.log.iter().all(|e| EventKey::from(e) <= cursor));
}

/// Revue U3, mineur 1 : quand l'interface voit la notice `EventApplied`, la vue du journal doit déjà dire « appliqué ».
/// Lecture en boucle serrée : la fenêtre de course est courte, le test ne peut qu'échouer si l'ordre est inversé.
#[test]
fn p5_an_applied_notice_never_precedes_the_events_view() {
    let fx = Fixture::load();
    let w = new_world(&fx, 2, default_policy());
    let tm = tm_ids(&w);
    let host = start(w);
    host.send(HostCommand::Pause(true)).unwrap();
    host.send(HostCommand::Submit {
        kind: kind("modify-body"),
        epoch_tdb_s: t(1.0),
        payload: modify_state(tm[0], 1.0),
    })
    .unwrap();
    until("submit visible", || first_event(&host).is_some());
    let id = first_event(&host).unwrap();
    host.send(HostCommand::SetWarp(64.0 * DAY_S)).unwrap();
    host.send(HostCommand::Pause(false)).unwrap();
    let begun = Instant::now();
    loop {
        assert!(begun.elapsed() < TIMEOUT, "notice jamais reçue");
        let applied = host
            .notices()
            .iter()
            .any(|n| matches!(n, HostNotice::EventApplied(e) if *e == id));
        if applied {
            assert_eq!(
                host.events().status(id),
                Some(EventStatus::Applied),
                "la notice précède la vue du journal"
            );
            break;
        }
    }
    host.stop().unwrap();
}
