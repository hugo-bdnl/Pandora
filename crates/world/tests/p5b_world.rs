//! Lot P5b, niveau monde : événements massifs par `content::builtin()` (`modify-body`, `remove-body`), annulation, retour
//! arrière, déterminisme, refus (evenements-corps-massifs.md § 5, § 10 ; ADR-0021, ADR-0022 preuve 7).
//!
//! | Test | Spec |
//! |---|---|
//! | `t2_a_removed_body_is_gone_from_every_surface` | T2, T15 |
//! | `t12_undo_and_rewind_of_a_removal_or_a_gm_restore_every_field` | T12 (Soleil compris), T15 |
//! | `t14_the_last_massive_body_and_overlaps_are_refused_and_leave_the_world_intact` | T14, O-2 |
//! | `a_massive_event_is_deterministic_for_threads_and_cadence` | ENF-08, 1/2/3/6 fils |
//! | `proof_7_test_mass_and_massive_events_in_the_same_block_in_both_orders` | ADR-0022 preuve 7 |
//! | `e5_without_a_primary_the_panel_has_no_heliocentric_state` | E5 |
//! | `t18_the_report_of_a_massive_event_carries_the_out_of_domain_marks` | T18 au niveau monde |
//! | `the_host_brings_the_clock_to_te_after_a_massive_event` | ADR-0021/0022 (anneau vidé) |

mod p5a_common;
mod support;

use std::sync::Arc;

use p5a_common::{
    Fixture, all_objects, assert_same, default_policy, kind, new_world, reference, state_bits, t,
    tm_ids,
};
use pandora_model::{ObjectId, PropertyKey};
use pandora_world::{EventStatus, FrameState, World};
use serde_json::{Value, json};

const SUN: ObjectId = ObjectId(0);
const MERCURY: ObjectId = ObjectId(1);
const EARTH: ObjectId = ObjectId(3);
const MOON: ObjectId = ObjectId(4);
const JUPITER: ObjectId = ObjectId(6);

fn remove(id: ObjectId) -> Value {
    json!({ "object": id.0 })
}

fn set_gm(w: &World, id: ObjectId, factor: f64) -> Value {
    let gm = w.objects().get(id).unwrap().properties[&PropertyKey::new("gm")].value_si;
    json!({ "object": id.0, "properties": [{ "key": "gm", "value_si": factor * gm, "unit": "M3PerS2" }] })
}

fn digest_after(w: &mut World, to: f64) -> [u8; 32] {
    w.advance_to(to).unwrap();
    w.state_hash()
}

#[test]
fn t2_a_removed_body_is_gone_from_every_surface() {
    let fx = Fixture::load();
    let mut w = new_world(&fx, 2, default_policy());
    let e = w
        .submit(kind("remove-body"), t(50.0), remove(JUPITER))
        .unwrap();
    w.advance_to(t(120.0)).unwrap();
    assert_eq!(w.event_status(e), Some(EventStatus::Applied));
    assert!(w.objects().get(JUPITER).is_none());
    assert!(w.state_of(JUPITER).is_none());
    assert!(w.state_at(JUPITER, t(100.0)).is_none());
    let mut frame = FrameState {
        t_tdb_s: 0.0,
        objects: Vec::new(),
        test_mass_positions: Vec::new(),
        fidelity_by_region: Vec::new(),
    };
    w.publish(t(120.0), &mut frame).unwrap();
    assert_eq!(frame.objects.len(), 13);
    assert!(frame.objects.iter().all(|o| o.id != JUPITER));
    assert_eq!(frame.test_mass_positions.len(), 18);
    w.check_field_consistency().unwrap();
    // Les autres corps restent sélectionnables et lisibles.
    assert!(w.state_of(EARTH).is_some());
}

#[test]
fn t12_undo_and_rewind_of_a_removal_or_a_gm_restore_every_field() {
    let fx = Fixture::load();
    type Case = (&'static str, &'static str, Box<dyn Fn(&World) -> Value>);
    let cases: Vec<Case> = vec![
        (
            "retrait du Soleil",
            "remove-body",
            Box::new(|_| remove(SUN)),
        ),
        (
            "retrait de Jupiter",
            "remove-body",
            Box::new(|_| remove(JUPITER)),
        ),
        (
            "retrait de la Lune",
            "remove-body",
            Box::new(|_| remove(MOON)),
        ),
        (
            "GM de Jupiter x 2",
            "modify-body",
            Box::new(|w| set_gm(w, JUPITER, 2.0)),
        ),
        (
            "GM du Soleil x 1,5",
            "modify-body",
            Box::new(|w| set_gm(w, SUN, 1.5)),
        ),
    ];
    for (name, event_kind, payload) in cases {
        let mut w = new_world(&fx, 2, default_policy());
        let p = payload(&w);
        let e = w.submit(kind(event_kind), t(50.0), p).unwrap();
        w.advance_to(t(130.0)).unwrap();
        assert_eq!(w.event_status(e), Some(EventStatus::Applied), "{name}");
        w.check_field_consistency().unwrap();
        let direct = w.state_hash();
        // Retour arrière de part et d'autre de l'événement, puis rejeu : mêmes bits, champ cohérent à chaque fois.
        for back in [10.0, 49.0, 50.0, 90.0] {
            w.rewind_to(t(back)).unwrap();
            w.check_field_consistency().unwrap();
            w.advance_to(t(130.0)).unwrap();
            assert_eq!(
                w.state_hash(),
                direct,
                "{name} : retour à +{back} j puis rejeu"
            );
            w.check_field_consistency().unwrap();
        }
        // Annulation : monde de référence construit avec le même journal privé de E.
        let log = w.event_log().clone();
        let mut canceled = reference(&fx, 2, default_policy(), log);
        canceled.advance_to(t(130.0)).unwrap();
        assert_same(&w, &canceled, name);
        w.cancel(e).unwrap();
        w.check_field_consistency().unwrap();
        let mut plain = new_world(&fx, 2, default_policy());
        plain.advance_to(t(130.0)).unwrap();
        assert_eq!(
            w.state_hash(),
            plain.state_hash(),
            "{name} : annulé = jamais eu lieu"
        );
        assert_eq!(all_objects(&w), all_objects(&plain), "{name} : objets");
        assert_eq!(
            w.regions(),
            plain.regions(),
            "{name} : primaire de la région"
        );
        // Annulation du seul événement massif, puis ré-avance : toujours le monde sans événement.
        plain.advance_to(t(200.0)).unwrap();
        w.advance_to(t(200.0)).unwrap();
        assert_eq!(
            w.state_hash(),
            plain.state_hash(),
            "{name} : après annulation, +200 j"
        );
    }
}

#[test]
fn t14_the_last_massive_body_and_overlaps_are_refused_and_leave_the_world_intact() {
    let fx = Fixture::load();
    // Dernier corps massif : on retire les 13 autres au même instant, puis le Soleil est refusé.
    let mut w = new_world(&fx, 2, default_policy());
    for id in (1..=13).map(ObjectId) {
        w.submit(kind("remove-body"), t(20.0), remove(id)).unwrap();
    }
    let last = w.submit(kind("remove-body"), t(20.0), remove(SUN)).unwrap();
    w.advance_to(t(60.0)).unwrap();
    let Some(EventStatus::Skipped(reason)) = w.event_status(last) else {
        panic!("ignoré attendu : {:?}", w.event_status(last));
    };
    assert_eq!(reason.key, "world-event-removes-last-massive");
    assert!(w.objects().get(SUN).is_some());
    w.check_field_consistency().unwrap();
    assert_eq!(w.regions()[0].primary, Some(SUN));

    // Recouvrements : Terre posée sur la Lune ; rayon de la Terre porté au-delà de la distance Terre-Lune ; Lune posée
    // dans le Soleil. Monde de référence : les mêmes événements sauf le refusé.
    let mut base = new_world(&fx, 2, default_policy());
    base.advance_to(t(60.0)).unwrap();
    let moon_state = {
        let mut probe = new_world(&fx, 2, default_policy());
        probe.advance_to(t(30.0)).unwrap();
        probe.local_state_of(MOON, t(30.0)).unwrap()
    };
    let earth_radius = |r: f64| json!({ "object": EARTH.0, "properties": [{ "key": "radius", "value_si": r, "unit": "M" }] });
    let sun_state = {
        let mut probe = new_world(&fx, 2, default_policy());
        probe.advance_to(t(30.0)).unwrap();
        probe.local_state_of(SUN, t(30.0)).unwrap()
    };
    let cases: Vec<(&str, &str, Value)> = vec![
        (
            "Terre sur la Lune",
            "modify-body",
            json!({ "object": EARTH.0, "state": moon_state }),
        ),
        (
            "rayon de la Terre > distance Terre-Lune",
            "modify-body",
            earth_radius(5.0e8),
        ),
        (
            "Lune dans le Soleil",
            "modify-body",
            json!({ "object": MOON.0, "state": sun_state }),
        ),
    ];
    for (name, event_kind, payload) in cases {
        let mut w = new_world(&fx, 2, default_policy());
        let e = w.submit(kind(event_kind), t(30.0), payload).unwrap();
        w.advance_to(t(60.0)).unwrap();
        let Some(EventStatus::Skipped(reason)) = w.event_status(e) else {
            panic!("{name} : ignoré attendu, {:?}", w.event_status(e));
        };
        assert_eq!(reason.key, "world-event-overlap", "{name}");
        // Monde intact : mêmes bits qu'un monde qui n'a jamais eu l'événement (la coupe restaurée n'a rien changé).
        assert_eq!(
            w.state_hash(),
            base.state_hash(),
            "{name} : hachage inchangé"
        );
        assert_eq!(all_objects(&w), all_objects(&base), "{name} : objets");
        w.check_field_consistency().unwrap();
    }
    // Contrôle positif : un rayon raisonnable passe.
    let mut ok = new_world(&fx, 2, default_policy());
    let e = ok
        .submit(kind("modify-body"), t(30.0), earth_radius(7.0e6))
        .unwrap();
    ok.advance_to(t(60.0)).unwrap();
    assert_eq!(ok.event_status(e), Some(EventStatus::Applied));
    ok.check_field_consistency().unwrap();
    let _ = &mut base;
}

/// O-2 : le recouvrement est sphère contre sphère (`d <= R1 + R2`), pas centre dans la sphère. Distance Terre-Lune
/// lue sur le monde à `t_e` ; écart net de 1 000 km de part et d'autre de la tangence.
#[test]
fn o2_overlap_is_sphere_against_sphere_with_a_clear_margin_either_side() {
    const MARGIN_M: f64 = 1.0e6;
    let fx = Fixture::load();
    let radius_of = |w: &World, id: ObjectId| {
        w.objects().get(id).unwrap().properties[&PropertyKey::new("radius")].value_si
    };
    let mut probe = new_world(&fx, 2, default_policy());
    probe.advance_to(t(30.0)).unwrap();
    let earth = probe.local_state_of(EARTH, t(30.0)).unwrap();
    let moon = probe.local_state_of(MOON, t(30.0)).unwrap();
    let d: f64 = (0..3)
        .map(|k| {
            let dk = earth.position_m[k] - moon.position_m[k];
            dk * dk
        })
        .sum::<f64>()
        .sqrt();
    let (r_earth, r_moon) = (radius_of(&probe, EARTH), radius_of(&probe, MOON));
    let set_radius = |id: ObjectId, r: f64| json!({ "object": id.0, "properties": [{ "key": "radius", "value_si": r, "unit": "M" }] });
    let mut base = new_world(&fx, 2, default_policy());
    base.advance_to(t(60.0)).unwrap();
    // (nom, cible, rayon, refus attendu). Les rayons refusés restent sous `d` : aucun centre dans l'autre sphère.
    let cases = [
        (
            "Terre : recouvre la Lune sans la contenir",
            EARTH,
            d - r_moon + MARGIN_M,
            true,
        ),
        (
            "Terre : séparée de la Lune d'un écart net",
            EARTH,
            d - r_moon - MARGIN_M,
            false,
        ),
        (
            "Lune : recouvre la Terre sans la contenir",
            MOON,
            d - r_earth + MARGIN_M,
            true,
        ),
        (
            "Lune : séparée de la Terre d'un écart net",
            MOON,
            d - r_earth - MARGIN_M,
            false,
        ),
    ];
    for (name, id, radius, refused) in cases {
        assert!(
            radius < d,
            "{name} : le centre de l'autre corps est hors de la sphère"
        );
        let mut w = new_world(&fx, 2, default_policy());
        let e = w
            .submit(kind("modify-body"), t(30.0), set_radius(id, radius))
            .unwrap();
        w.advance_to(t(60.0)).unwrap();
        if refused {
            let Some(EventStatus::Skipped(reason)) = w.event_status(e) else {
                panic!("{name} : ignoré attendu, {:?}", w.event_status(e));
            };
            assert_eq!(reason.key, "world-event-overlap", "{name}");
            assert_eq!(
                w.state_hash(),
                base.state_hash(),
                "{name} : hachage inchangé"
            );
            assert_eq!(all_objects(&w), all_objects(&base), "{name} : objets");
        } else {
            assert_eq!(w.event_status(e), Some(EventStatus::Applied), "{name}");
        }
        w.check_field_consistency().unwrap();
    }
}

/// O-1 au niveau monde : une masse sous 1 kg sur un corps massif est refusée sans écriture ; 1 kg exactement passe.
#[test]
fn o1_a_mass_below_one_kilogram_is_refused_and_one_kilogram_is_accepted() {
    let fx = Fixture::load();
    let mut base = new_world(&fx, 2, default_policy());
    base.advance_to(t(60.0)).unwrap();
    let set_mass = |m: f64| json!({ "object": MOON.0, "properties": [{ "key": "mass", "value_si": m, "unit": "Kg" }] });
    let mut refused = new_world(&fx, 2, default_policy());
    let submitted = refused.submit(kind("modify-body"), t(30.0), set_mass(0.999));
    if let Ok(e) = submitted {
        refused.advance_to(t(60.0)).unwrap();
        assert!(
            matches!(refused.event_status(e), Some(EventStatus::Skipped(_))),
            "{:?}",
            refused.event_status(e)
        );
    }
    assert_eq!(
        refused.state_hash(),
        base.state_hash(),
        "0,999 kg : hachage inchangé"
    );
    let mut accepted = new_world(&fx, 2, default_policy());
    let e = accepted
        .submit(kind("modify-body"), t(30.0), set_mass(1.0))
        .unwrap();
    accepted.advance_to(t(60.0)).unwrap();
    assert_eq!(accepted.event_status(e), Some(EventStatus::Applied));
    accepted.check_field_consistency().unwrap();
}

#[test]
fn a_massive_event_is_deterministic_for_threads_and_cadence() {
    let fx = Fixture::load();
    let run = |threads: usize, slices: u32| {
        let mut w = new_world(&fx, threads, default_policy());
        let tm = tm_ids(&w);
        w.submit(kind("remove-body"), t(33.3), remove(JUPITER))
            .unwrap();
        let gm = set_gm(&w, SUN, 0.75);
        w.submit(kind("modify-body"), t(70.7), gm).unwrap();
        w.submit(
            kind("modify-body"),
            t(71.0),
            p5a_common::modify_state(tm[0], 1.0),
        )
        .unwrap();
        p5a_common::advance_sliced(&mut w, t(160.0), 160.0 / f64::from(slices), 0.0);
        w.check_field_consistency().unwrap();
        (w.state_hash(), all_objects(&w))
    };
    let base = run(1, 1);
    for (threads, slices) in [(2, 1), (3, 7), (6, 160), (1, 3600)] {
        assert_eq!(
            run(threads, slices),
            base,
            "{threads} fils, {slices} tranches"
        );
    }
}

#[test]
fn proof_7_test_mass_and_massive_events_in_the_same_block_in_both_orders() {
    let fx = Fixture::load();
    let probe = new_world(&fx, 2, default_policy());
    let tm = tm_ids(&probe);
    // Même instant (ordre de `seq`) et instants distincts dans le même bloc de 32 j.
    type Plan = Vec<(f64, &'static str, Value)>;
    let tm_event = |k: f64| ("modify-body", p5a_common::modify_state(tm[0], k));
    let massive_event = || ("remove-body", remove(JUPITER));
    let plans: Vec<(&str, Plan)> = vec![
        (
            "même instant : masse-test puis massif",
            vec![
                (10.0, tm_event(1.0).0, tm_event(1.0).1),
                (10.0, massive_event().0, massive_event().1),
            ],
        ),
        (
            "même instant : massif puis masse-test",
            vec![
                (10.0, massive_event().0, massive_event().1),
                (10.0, tm_event(1.0).0, tm_event(1.0).1),
            ],
        ),
        (
            "instants distincts : masse-test à 10 j, massif à 20 j",
            vec![
                (10.0, tm_event(1.0).0, tm_event(1.0).1),
                (20.0, massive_event().0, massive_event().1),
            ],
        ),
        (
            "instants distincts : massif à 10 j, masse-test à 20 j",
            vec![
                (10.0, massive_event().0, massive_event().1),
                (20.0, tm_event(1.0).0, tm_event(1.0).1),
            ],
        ),
    ];
    for (name, plan) in plans {
        let mut w = new_world(&fx, 2, default_policy());
        for (days, k, payload) in &plan {
            w.submit(kind(k), t(*days), payload.clone()).unwrap();
        }
        w.advance_to(t(45.0)).unwrap();
        let direct = w.state_hash();
        for e in w.event_log().iter() {
            assert_eq!(w.event_status(e.id), Some(EventStatus::Applied), "{name}");
        }
        w.check_field_consistency().unwrap();
        for back in [0.0, 5.0, 10.0, 15.0, 20.0, 25.0] {
            w.rewind_to(t(back)).unwrap();
            w.advance_to(t(45.0)).unwrap();
            assert_eq!(
                w.state_hash(),
                direct,
                "{name} : restauration à +{back} j puis rejeu"
            );
        }
        // Fils : mêmes bits.
        let mut other = new_world(&fx, 6, default_policy());
        for (days, k, payload) in &plan {
            other.submit(kind(k), t(*days), payload.clone()).unwrap();
        }
        assert_eq!(digest_after(&mut other, t(45.0)), direct, "{name} : 6 fils");
    }
}

#[test]
fn e5_without_a_primary_the_panel_has_no_heliocentric_state() {
    let fx = Fixture::load();
    let mut w = new_world(&fx, 2, default_policy());
    assert!(w.state_of(EARTH).unwrap().distance_to_sun_m.is_some());
    w.submit(kind("remove-body"), t(20.0), remove(SUN)).unwrap();
    w.advance_to(t(40.0)).unwrap();
    for id in [EARTH, MOON, tm_ids(&w)[0]] {
        let s = w.state_of(id).unwrap();
        assert!(s.heliocentric.is_none(), "{id:?}");
        assert!(s.distance_to_sun_m.is_none(), "{id:?}");
    }
    assert!(
        w.state_at(EARTH, t(30.0))
            .unwrap()
            .distance_to_sun_m
            .is_none()
    );
    assert_eq!(w.regions()[0].primary, None);
    // L'état local reste lisible et change avec le temps.
    assert_ne!(state_bits(&w, EARTH), Vec::<u64>::new());
}

#[test]
fn t18_the_report_of_a_massive_event_carries_the_out_of_domain_marks() {
    let fx = Fixture::load();
    let mut w = new_world(&fx, 2, default_policy());
    let gm = set_gm(&w, SUN, 3.0);
    let e = w.submit(kind("modify-body"), t(20.0), gm).unwrap();
    let report = w.advance_to(t(30.0)).unwrap();
    assert_eq!(w.event_status(e), Some(EventStatus::Applied));
    let warnings: Vec<String> = report
        .reports
        .iter()
        .flat_map(|(_, r)| r.warnings.iter().map(|k| k.0.to_string()))
        .collect();
    // Soleil x 3 : primaire au-delà de 2 GM nominal (condition 6) ; l'étoile reste dans 0,179 à 31 M☉ (condition 1 non).
    assert!(
        warnings.contains(&"event-warning-test-mass-accuracy".to_owned()),
        "{warnings:?}"
    );
    assert!(
        !warnings.contains(&"event-warning-star-mass-range".to_owned()),
        "{warnings:?}"
    );
    // Un retrait sans rien de hors domaine ne marque rien.
    let mut quiet = new_world(&fx, 2, default_policy());
    quiet
        .submit(kind("remove-body"), t(20.0), remove(MERCURY))
        .unwrap();
    let report = quiet.advance_to(t(30.0)).unwrap();
    assert!(report.reports.iter().all(|(_, r)| r.warnings.is_empty()));
}

#[test]
fn the_host_brings_the_clock_to_te_after_a_massive_event() {
    use pandora_world::HostNotice;
    use pandora_world::host::{HostCommand, spawn};
    use std::time::{Duration, Instant};

    let fx = Fixture::load();
    let mut w = new_world(&fx, 2, default_policy());
    w.submit(kind("remove-body"), t(5.0), remove(JUPITER))
        .unwrap();
    let host = spawn(w, Fixture::load().root, Arc::new(Fixture::load().ds)).unwrap();
    // Horloge lente (1 j/s) : la production avance de 0,25 s d'avance par rapport à la date présentée.
    host.send(HostCommand::SetWarp(86_400.0)).unwrap();
    let begun = Instant::now();
    let mut applied = false;
    while begun.elapsed() < Duration::from_secs(60) && !applied {
        applied = host
            .notices()
            .iter()
            .any(|n| matches!(n, HostNotice::EventApplied(_)));
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(applied, "événement massif appliqué par l'hôte");
    // Dès l'application, la date présentée est au moins `t_e` (jamais avant l'anneau vidé).
    let (present, _) = host.present_tdb_s();
    assert!(
        present >= t(5.0) - 1.0e-6,
        "date présentée {present} avant t_e"
    );
    let mut frame = FrameState {
        t_tdb_s: 0.0,
        objects: Vec::new(),
        test_mass_positions: Vec::new(),
        fidelity_by_region: Vec::new(),
    };
    assert!(host.latest_into(present, &mut frame) || frame.t_tdb_s >= t(5.0));
    assert!(frame.objects.iter().all(|o| o.id != JUPITER));
    host.stop().unwrap();
}
