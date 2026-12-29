//! Lot A5a d'E2.2a : visiteurs réels et inventés dans le monde du produit (EF-38, EF-39 ; spec 006, CA-247 à CA-250).

mod e22a_visitors_common;
mod p8b_common;

use e22a_visitors_common::*;
use p8b_common::*;
use pandora_content::creator::visitor_mass_kg;
use pandora_data::visitors::FIRST_VISITOR_OBJECT_ID;
use pandora_events::EventError;
use pandora_model::{DynamicsRole, ObjectId};
use pandora_sim::constants::{AU_M, DAY_S};
use pandora_sim::det_math;
use pandora_sim::hyperbola::read_arrival;
use pandora_world::{EventStatus, World};
use serde_json::{Value, json};

fn reals() -> Vec<ObjectId> {
    (0..3)
        .map(|k| ObjectId(FIRST_VISITOR_OBJECT_ID + k))
        .collect()
}

#[test]
fn ca247_without_a_visitor_of_interest_every_other_body_keeps_its_bits() {
    let (mut with, mut without) = (env().world(4), Env::load().world(4));
    assert_eq!(with.real_visitors(), reals());
    assert!(without.real_visitors().is_empty(), "TX-62");
    assert_eq!(
        with.objects().iter().count(),
        without.objects().iter().count() + 3
    );
    let t = t0() + 400.0 * DAY_S;
    run(&mut with, t);
    run(&mut without, t);
    assert_eq!(all_bits(&with, &reals()), all_bits(&without, &[]));
    for id in reals() {
        assert_eq!(with.non_gravity_scale(id), Some(1.0));
    }
}

#[test]
fn ca248_the_three_control_lines_are_posed_like_their_preview_and_read_back() {
    let lines = [
        LINE,
        Line {
            v_inf_km_s: 58.0,
            longitude_deg: 250.0,
            latitude_deg: -35.0,
            q_au: 0.05,
            passage_days: 60.0,
            side_deg: 200.0,
        },
        Line {
            v_inf_km_s: 1.0,
            longitude_deg: 0.0,
            latitude_deg: 90.0,
            q_au: 5.0,
            passage_days: 4_000.0,
            side_deg: 0.0,
        },
    ];
    let env = env();
    let mut w = env.world(4);
    for line in lines {
        let want = preview(&w, &payload(&w, line, 1.0e9)).expect("aperçu");
        assert!(!want.massive);
        let (_, id) = spawn(&mut w, line, 1.0e9);
        let t = w.time_tdb_s();
        let got = w.local_state_of(id, t).expect("état");
        assert_eq!(got, want.pose.state, "aperçu et pose : mêmes bits");
        let sun = w.local_state_of(ObjectId(SUN), t).unwrap();
        let (read, e) = read_arrival(
            pandora_sim::constants::GM_SUN_M3_PER_S2,
            std::array::from_fn(|k| got.position_m[k] - sun.position_m[k]),
            std::array::from_fn(|k| got.velocity_m_per_s[k] - sun.velocity_m_per_s[k]),
        )
        .expect("relecture");
        let relative = |a: f64, b: f64| ((a - b) / b).abs();
        println!(
            "CA-248 : v_inf {:.2e}, q {:.2e}, t_q {:.2e} s, e {e:.6}, déviation {:.4} deg",
            relative(read.v_inf_m_per_s, line.v_inf_km_s * 1.0e3),
            relative(read.periapsis_m, line.q_au * AU_M),
            (read.since_periapsis_s + line.passage_days * DAY_S).abs(),
            want.pose.deflection_rad.to_degrees(),
        );
        assert!(relative(read.v_inf_m_per_s, line.v_inf_km_s * 1.0e3) < 1.0e-8);
        assert!(relative(read.periapsis_m, line.q_au * AU_M) < 1.0e-8);
        let direction = |lon: f64, lat: f64| {
            let (cb, sb) = (det_math::cos(lat), det_math::sin(lat));
            [cb * det_math::cos(lon), cb * det_math::sin(lon), sb]
        };
        let got_from = direction(read.source_longitude_rad, read.source_latitude_rad);
        let want_from = direction(
            line.longitude_deg.to_radians(),
            line.latitude_deg.to_radians(),
        );
        for k in 0..3 {
            assert!((got_from[k] - want_from[k]).abs() < 1.0e-9, "provenance");
        }
        let turn = std::f64::consts::TAU;
        let side = (read.side_rad - line.side_deg.to_radians()).rem_euclid(turn);
        assert!(side.min(turn - side) < 1.0e-9, "côté : {side}");
        assert!((read.since_periapsis_s + line.passage_days * DAY_S).abs() < 1.0);
        assert!(
            w.non_gravity_scale(id).is_none(),
            "pas de force non gravitationnelle"
        );
    }
}

fn refused(w: &mut World, p: &Value, key: &str) {
    let (hash, objects) = (w.state_hash(), w.objects().iter().count());
    let previewed: EventError = preview(w, p).expect_err("aperçu refusé");
    assert_eq!(previewed.message_key(), key, "aperçu : {previewed:?}");
    let t = w.time_tdb_s();
    match w.submit(kind("spawn-body"), t, p.clone()) {
        Err(e) => println!("refus {key} : {e:?}"),
        Ok(id) => {
            w.advance_to(t).expect("application");
            assert!(
                matches!(w.event_status(id), Some(EventStatus::Skipped(_))),
                "{:?}",
                w.event_status(id)
            );
        }
    }
    assert_eq!(w.state_hash(), hash, "état intact");
    assert_eq!(w.objects().iter().count(), objects);
}

#[test]
fn ca249_refusals_leave_the_state_intact() {
    let env = env();
    let mut w = env.world(2);
    let slow = payload(
        &w,
        Line {
            v_inf_km_s: 0.999,
            ..LINE
        },
        1.0e9,
    );
    refused(&mut w, &slow, "event-visitor-too-slow");
    let mut bad = payload(&w, LINE, 1.0e9);
    bad["trajectory"]["periapsis_m"] = json!(0.0);
    refused(&mut w, &bad, "event-out-of-bounds");
    let mut bad = payload(&w, LINE, 1.0e9);
    bad["trajectory"]["source_latitude_rad"] = json!(1.6);
    refused(&mut w, &bad, "event-out-of-bounds");
    let fast = payload(
        &w,
        Line {
            v_inf_km_s: 40_000.0,
            ..LINE
        },
        1.0e9,
    );
    refused(&mut w, &fast, "event-out-of-bounds");
    let far = payload(
        &w,
        Line {
            passage_days: 1.0e10,
            ..LINE
        },
        1.0e9,
    );
    refused(&mut w, &far, "event-out-of-bounds");
}

fn by_horizons(w: &World, id: &str) -> ObjectId {
    w.objects()
        .iter()
        .find(|o| o.horizons_id.as_deref() == Some(id))
        .expect("corps")
        .id
}

#[test]
fn ca249_only_a_star_or_a_remnant_is_a_centre() {
    let env = env();
    let mut w = env.world(2);
    let (earth, jupiter) = (by_horizons(&w, "399").0, by_horizons(&w, "599").0);
    for centre in [
        json!({ "body": earth }),
        json!({ "body": jupiter }),
        json!({ "pair": [SUN, jupiter] }),
    ] {
        let mut p = payload(
            &w,
            Line {
                v_inf_km_s: 5.0,
                ..LINE
            },
            1.0e9,
        );
        p["trajectory"]["center"] = centre;
        refused(&mut w, &p, "event-invalid-payload");
    }
}

/// Un visiteur lourd posé à 5 × 10⁷ m du centre de Jupiter (relu depuis l'état voulu) : EF-50 le dit.
#[test]
fn ef50_a_heavy_visitor_posed_inside_jupiter_is_warned() {
    let env = env();
    let w = env.world(2);
    let t = w.time_tdb_s();
    let jupiter = by_horizons(&w, "599");
    let (j, sun) = (
        w.local_state_of(jupiter, t).unwrap(),
        w.local_state_of(ObjectId(SUN), t).unwrap(),
    );
    let mu = pandora_sim::constants::GM_SUN_M3_PER_S2;
    let r: [f64; 3] = std::array::from_fn(|k| {
        j.position_m[k] - sun.position_m[k] + if k == 0 { 5.0e7 } else { 0.0 }
    });
    let v = [2.0e4, 3.0e4, 1.0e4];
    let (arrival, _) = read_arrival(mu, r, v).expect("hyperbole");
    let line = Line {
        v_inf_km_s: arrival.v_inf_m_per_s / 1.0e3,
        longitude_deg: arrival.source_longitude_rad.to_degrees(),
        latitude_deg: arrival.source_latitude_rad.to_degrees(),
        q_au: arrival.periapsis_m / AU_M,
        passage_days: -arrival.since_periapsis_s / DAY_S,
        side_deg: arrival.side_rad.to_degrees(),
    };
    let seen = preview(&w, &payload(&w, line, 1.0e20)).expect("aperçu");
    assert!(seen.massive);
    let stability = &seen.evaluation.stability;
    println!(
        "EF-50 : {:?}, systèmes dérangés {:?}",
        stability.warnings, seen.evaluation.intruded_systems
    );
    let id = seen.evaluation.body.object.id;
    assert!(stability.warnings.iter().any(|w| w.bodies.contains(&id)));
    let far = preview(&w, &payload(&w, LINE, 1.0e20)).expect("aperçu");
    assert!(far.evaluation.stability.warnings.is_empty());
}

#[test]
fn ca249_the_mass_threshold_keeps_planets_bit_identical_below_it() {
    let env = env();
    let (mut plain, mut light, mut heavy) = (env.world(4), env.world(4), env.world(4));
    let below = 1.0e16_f64.next_down();
    assert!(
        !preview(&light, &payload(&light, LINE, below))
            .unwrap()
            .massive
    );
    let massive = preview(&heavy, &payload(&heavy, LINE, 1.0e16)).unwrap();
    assert!(massive.massive);
    let (_, small) = spawn(&mut light, LINE, below);
    let (_, big) = spawn(&mut heavy, LINE, 1.0e16);
    assert_eq!(
        heavy.local_state_of(big, t0()).unwrap(),
        massive.pose.state,
        "massif : aperçu et pose"
    );
    let role = |w: &World, id: ObjectId| {
        let category = &w.objects().get(id).unwrap().category;
        registries()
            .categories
            .get(category)
            .unwrap()
            .dynamics_role()
    };
    assert!(role(&light, small) == DynamicsRole::TestMass);
    assert!(role(&heavy, big) == DynamicsRole::Massive);
    for w in [&mut plain, &mut light] {
        run(w, t0() + 300.0 * DAY_S);
    }
    assert_eq!(all_bits(&light, &[small]), all_bits(&plain, &[]));
    run(&mut heavy, t0() + 300.0 * DAY_S);
    let jupiter = |w: &World| {
        let id = by_horizons(w, "599");
        bits(w, id)
    };
    assert_ne!(jupiter(&heavy), jupiter(&plain), "un visiteur lourd attire");
    let mass = visitor_mass_kg(200.0, 500.0);
    assert!((mass - 500.0 * std::f64::consts::PI / 6.0 * 8.0e6).abs() < 1.0);
}

#[test]
fn ca250_a_periapsis_under_the_sun_is_accepted_and_announced_then_cancel_restores() {
    let env = env();
    let (mut w, mut plain) = (env.world(4), env.world(4));
    let grazing = Line {
        q_au: 0.001,
        ..LINE
    };
    let seen = preview(&w, &payload(&w, grazing, 1.0e9)).expect("accepté, TX-61");
    assert_eq!(seen.pose.impact_expected, Some(ObjectId(SUN)));
    assert_eq!(
        preview(&w, &payload(&w, LINE, 1.0e9))
            .unwrap()
            .pose
            .impact_expected,
        None
    );
    let (event, id) = spawn(&mut w, grazing, 1.0e9);
    assert!(w.local_state_of(id, t0()).is_some());
    run(&mut w, t0() + 40.0 * DAY_S);
    w.cancel(event).expect("annulation");
    run(&mut plain, w.time_tdb_s());
    assert!(w.objects().get(id).is_none());
    assert_eq!(all_bits(&w, &[]), all_bits(&plain, &[]));
}
