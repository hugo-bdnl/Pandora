//! Lot A5a : le système solaire au niveau analytique avec les visiteurs réels (ENF-22, `TOL-106` : saut < 1 m).

mod e22a_visitors_common;
mod p8b_common;

use e22a_visitors_common::*;
use p8b_common::*;
use pandora_data::visitors::FIRST_VISITOR_OBJECT_ID;
use pandora_model::{Fidelity, ObjectId};
use pandora_sim::constants::{DAY_S, GM_SUN_M3_PER_S2, JULIAN_YEAR_S};
use pandora_sim::det_math;
use pandora_sim::hyperbola::{arrival_state, read_arrival};
use pandora_world::solar_initial_conditions;
use pandora_world::{EventStatus, LONG_ADVANCE_KIND, World};
use serde_json::json;

const NOT_MODELLED: &str = "event-warning-fidelity-not-modelled";
const NON_GRAVITY: &str = "event-warning-fidelity-non-gravity";
/// `TOL-106` (b) : 1I, 2I, 3I de 1976 à 2076.
const TOL_106_JUMP_M: f64 = 5.0;

fn reals() -> [ObjectId; 3] {
    std::array::from_fn(|k| ObjectId(FIRST_VISITOR_OBJECT_ID + k as u64))
}

fn level(w: &mut World, to: Fidelity) -> (EventStatus, Vec<String>) {
    let t = w.time_tdb_s();
    let level = serde_json::to_value(to).unwrap();
    let id = w
        .submit(
            kind("set-fidelity"),
            t,
            json!({ "region": 0, "level": level }),
        )
        .expect("saisie");
    let report = w.advance_to(t).expect("application");
    let warnings = report
        .reports
        .iter()
        .flat_map(|(_, r)| r.warnings.iter().map(|k| k.0.to_string()))
        .collect();
    (w.event_status(id).expect("statut"), warnings)
}

fn relative(w: &World, id: ObjectId) -> ([f64; 3], [f64; 3]) {
    let t = w.time_tdb_s();
    let (b, s) = (
        w.local_state_of(id, t).expect("objet"),
        w.local_state_of(ObjectId(SUN), t).expect("Soleil"),
    );
    (
        std::array::from_fn(|k| b.position_m[k] - s.position_m[k]),
        std::array::from_fn(|k| b.velocity_m_per_s[k] - s.velocity_m_per_s[k]),
    )
}

fn positions(w: &World) -> Vec<(ObjectId, [f64; 3])> {
    all_bits(w, &[])
        .into_iter()
        .map(|(id, b)| (id, std::array::from_fn(|k| f64::from_bits(b[k]))))
        .collect()
}

/// Bascule et rend le plus grand saut de position d'un visiteur réel.
fn jump_to_analytic(w: &mut World) -> f64 {
    let before = positions(w);
    let (status, warnings) = level(w, Fidelity::Analytic);
    assert_eq!(status, EventStatus::Applied);
    assert!(warnings.iter().any(|k| k == NOT_MODELLED), "{warnings:?}");
    assert!(warnings.iter().any(|k| k == NON_GRAVITY), "{warnings:?}");
    let after = positions(w);
    assert_eq!(before.len(), after.len());
    reals()
        .iter()
        .map(|id| {
            let of = |all: &[(ObjectId, [f64; 3])]| all.iter().find(|(i, _)| i == id).unwrap().1;
            let (a, b) = (of(&before), of(&after));
            (0..3)
                .map(|k| (a[k] - b[k]) * (a[k] - b[k]))
                .sum::<f64>()
                .sqrt()
        })
        .fold(0.0, f64::max)
}

#[test]
fn the_real_visitors_go_analytic_without_a_jump_and_follow_their_hyperbola() {
    let env = env();
    let mut w = env.world(4);
    run(&mut w, t0() + 100.0 * DAY_S);
    let jump = jump_to_analytic(&mut w);
    println!("TOL-106 : saut maximal des visiteurs réels {jump:.3e} m");
    assert!(jump < TOL_106_JUMP_M);
    let read = |w: &World, id| {
        let (r, v) = relative(w, id);
        read_arrival(GM_SUN_M3_PER_S2, r, v).expect("hyperbole").0
    };
    let first: Vec<_> = reals().map(|id| read(&w, id)).to_vec();
    assert!(reals().iter().all(|id| w.non_gravity_scale(*id).is_none()));
    // Le primaire dérive en ligne droite : la trajectoire relative à lui reste la même hyperbole.
    let start = w.time_tdb_s();
    run(&mut w, start + 3_000.0 * DAY_S);
    for (id, then) in reals().into_iter().zip(first) {
        let now = read(&w, id);
        let drift = |a: f64, b: f64| ((a - b) / b).abs();
        assert!(drift(now.v_inf_m_per_s, then.v_inf_m_per_s) < 1.0e-3);
        assert!(drift(now.periapsis_m, then.periapsis_m) < 1.0e-2);
    }
}

#[test]
fn an_analytic_system_with_visitors_saves_rewinds_reanchors_and_returns_to_n_body() {
    let env = env();
    let mut w = env.world(4);
    run(&mut w, t0() + 100.0 * DAY_S);
    jump_to_analytic(&mut w);
    let switched = w.time_tdb_s();
    run(&mut w, switched + 200.0 * DAY_S);

    let mut loaded = reload(&env, &mut w, 1);
    assert_eq!(loaded.state_hash(), w.state_hash());
    assert_eq!(all_bits(&loaded, &[]), all_bits(&w, &[]));
    let (scenario, warnings) = through_file(&w, w.time_tdb_s(), "visiteurs-analytique");
    assert!(warnings.is_empty(), "{warnings:?}");
    let (mut imported, _) = import(&env, &scenario, 4);
    run(&mut imported, w.time_tdb_s());
    assert_eq!(imported.state_hash(), w.state_hash(), "scénario");
    let later = switched + 400.0 * DAY_S;
    run(&mut w, later);
    run(&mut loaded, later);
    assert_eq!(loaded.state_hash(), w.state_hash());

    // Réancrage : une masse changée reprend toutes les coniques à état continu.
    let jupiter = w
        .objects()
        .iter()
        .find(|o| o.horizons_id.as_deref() == Some("599"))
        .unwrap()
        .clone();
    let gm = jupiter.properties[&pandora_model::PropertyKey::new("gm")].value_si;
    let before = positions(&w);
    w.submit(
        kind("modify-body"),
        later,
        json!({ "object": jupiter.id.0, "properties": [{ "key": "gm", "value_si": 1.1 * gm, "unit": "M3PerS2" }] }),
    )
    .expect("saisie");
    w.advance_to(later).expect("application");
    for ((id, a), (_, b)) in before.iter().zip(positions(&w)) {
        let jump = (0..3)
            .map(|k| (a[k] - b[k]) * (a[k] - b[k]))
            .sum::<f64>()
            .sqrt();
        let limit = if reals().contains(id) {
            TOL_106_JUMP_M
        } else {
            1.0
        };
        assert!(jump < limit, "réancrage {id:?} : {jump}");
    }
    let end = later + 100.0 * DAY_S;
    run(&mut w, end);
    let (hash, states) = (w.state_hash(), all_bits(&w, &[]));
    w.rewind_to(switched + 10.0 * DAY_S).expect("retour");
    run(&mut w, end);
    assert_eq!(w.state_hash(), hash);
    assert_eq!(all_bits(&w, &[]), states);

    let (status, _) = level(&mut w, Fidelity::NBody);
    assert_eq!(status, EventStatus::Applied);
    for id in reals() {
        assert_eq!(w.non_gravity_scale(id), Some(1.0), "la force revient");
    }
    let mut again = reload(&env, &mut w, 4);
    run(&mut w, end + 100.0 * DAY_S);
    run(&mut again, end + 100.0 * DAY_S);
    assert_eq!(all_bits(&again, &[]), all_bits(&w, &[]));
}

#[test]
fn visitors_far_away_after_a_long_advance_still_go_analytic() {
    let env = env();
    let mut w = env.world(4);
    let start = w.time_tdb_s();
    let until = start + 120.0 * JULIAN_YEAR_S;
    w.submit(
        kind(LONG_ADVANCE_KIND),
        start,
        json!({ "until_tdb_s": until, "follow_moons": false }),
    )
    .expect("saisie");
    run(&mut w, until);
    let jump = jump_to_analytic(&mut w);
    println!("TOL-106 après 120 ans : saut maximal {jump:.3e} m");
    assert!(jump < TOL_106_JUMP_M);
}

fn norm(a: [f64; 3]) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

fn jump_of(r: [f64; 3], v: [f64; 3]) -> f64 {
    let (arrival, _) = read_arrival(GM_SUN_M3_PER_S2, r, v).expect("hyperbole");
    let (back, _) = arrival_state(GM_SUN_M3_PER_S2, &arrival).expect("état");
    norm(std::array::from_fn(|k| back[k] - r[k]))
}

/// `TOL-106` (b) sur les états que le monde pose au 1er janvier de chaque année, et sur leurs voisins de 1976 et 2076.
#[test]
fn tol106_the_real_visitors_are_read_back_within_tolerance_from_1976_to_2076() {
    let env = env();
    let mut worst = [(0.0_f64, 0, 0); 3];
    let mut near = 0.0_f64;
    for year in 1976..=2076 {
        let t = pandora_data::calendar::jan_1_tdb_s(year);
        let init = solar_initial_conditions(&env.root, &env.ds, None, t, 4, &mut |_| {})
            .expect("conditions initiales");
        let of = |id: ObjectId| init.objects.iter().find(|(o, _)| o.id == id).unwrap().1;
        let sun = of(ObjectId(SUN));
        for (k, id) in reals().into_iter().enumerate() {
            let s = of(id);
            let r: [f64; 3] = std::array::from_fn(|c| s.position_m[c] - sun.position_m[c]);
            let v: [f64; 3] =
                std::array::from_fn(|c| s.velocity_m_per_s[c] - sun.velocity_m_per_s[c]);
            let jump = jump_of(r, v);
            if jump > worst[k].0 {
                worst[k] = (jump, year, (norm(r) / pandora_sim::constants::AU_M) as i64);
            }
            if year == 1976 || year == 2076 {
                for n in 0..20_000 {
                    let wobble = |c: usize, base: f64| {
                        base * (1.0 + 1.0e-9 * det_math::sin(f64::from(n * 7 + c as i32) * 1.7))
                    };
                    let rr = std::array::from_fn(|c| wobble(c, r[c]));
                    let vv = std::array::from_fn(|c| wobble(c + 3, v[c]));
                    near = near.max(jump_of(rr, vv));
                }
            }
        }
    }
    println!(
        "TOL-106 (b) : pires sauts (m, année, au) {worst:?} ; voisins de 1976 et 2076 : {near:.3} m"
    );
    assert!(worst.iter().all(|w| w.0 <= TOL_106_JUMP_M) && near <= TOL_106_JUMP_M);
}
