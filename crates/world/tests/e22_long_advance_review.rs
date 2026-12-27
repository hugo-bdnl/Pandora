//! Lot A1.4 d'E2.2a, suites de revue (ADR-0033 § 3).
//!
//! | Test | Point |
//! |---|---|
//! | `cancelling_a_long_advance_through_the_host_goes_back_to_the_start` | 1 |
//! | `two_chained_advances_replay_like_live` | 2 |
//! | `meteors_hit_the_earth_europa_and_jupiter_during_a_long_advance` | 3 |
//! | `a_meteor_from_afar_wakes_the_frozen_jupiter_system` | 3 |
//! | `a_system_refreezes_once_the_followed_body_has_left` | refigeage |
//! | `cancelling_a_loaded_advance_says_the_event_is_historical` | 1 |
//! | `an_intruder_just_after_the_departure_gives_the_same_bits_when_redone` | 4 |
//! | `a_scenario_that_would_install_a_suspended_state_is_refused` | 5 (a) |
//! | `a_kicked_sun_does_not_drag_the_asteroids` | 5 (c) |
//! | `the_estimate_counts_the_threshold_from_the_presented_date` | 5 (b) |
//! | `an_asteroid_replaced_inside_a_planet_collides_on_arrival` | 7 |

mod p8b_common;

use std::sync::Arc;
use std::time::{Duration, Instant};

use p8b_common::*;
use pandora_data::{FIRST_RUNTIME_OBJECT_ID, load};
use pandora_events::EventEnvelope;
use pandora_model::{EventId, ObjectId, StateVector};
use pandora_sim::constants::{DAY_S, JULIAN_YEAR_S};
use pandora_sim::kepler::{elements_from_state, icrf_to_ecliptic};
use pandora_world::host::{HostCommand, HostHandle, HostNotice, NOTICE_ADVANCE_ERASED, spawn};
use pandora_world::{EventStatus, LONG_ADVANCE_KIND, World};
use serde_json::{Value, json};

const BLOCK_S: f64 = 32.0 * DAY_S;

fn run(w: &mut World, target: f64) {
    run_by(w, target, BLOCK_S);
}

fn run_by(w: &mut World, target: f64, slice_s: f64) {
    while w.time_tdb_s() < target {
        w.advance_to(target.min(w.time_tdb_s() + slice_s))
            .expect("avance");
    }
}

fn long_payload(until: f64, follow_moons: bool) -> Value {
    json!({ "until_tdb_s": until, "follow_moons": follow_moons })
}

fn long(w: &mut World, until: f64, follow_moons: bool) -> EventId {
    w.submit(
        kind(LONG_ADVANCE_KIND),
        w.time_tdb_s(),
        long_payload(until, follow_moons),
    )
    .expect("saisie")
}

fn by_horizons(w: &World, ids: &[&str]) -> ObjectId {
    w.objects()
        .iter()
        .find(|o| o.horizons_id.as_deref().is_some_and(|h| ids.contains(&h)))
        .expect("corps")
        .id
}

fn state(w: &World, id: ObjectId) -> StateVector {
    w.local_state_of(id, w.time_tdb_s()).expect("état")
}

fn statuses(w: &World) -> Vec<(String, u64, Option<EventStatus>)> {
    w.event_log()
        .iter()
        .map(|e| {
            (
                e.kind.0.clone(),
                e.epoch_tdb_s.to_bits(),
                w.event_status(e.id),
            )
        })
        .collect()
}

fn meteor(k: u64, trajectory: Value) -> Value {
    json!({ "object": FIRST_RUNTIME_OBJECT_ID + k, "kind": "meteor", "name": "Tir", "region": 0,
        "mass_kg": 1.0e6, "radius_m": 10.0, "trajectory": trajectory })
}

fn aimed(target: ObjectId, impact_epoch_tdb_s: f64, speed: f64) -> Value {
    json!({ "frame": "aimed", "target": target.0, "impact_epoch_tdb_s": impact_epoch_tdb_s,
        "impact_speed_m_per_s": speed, "arrival_direction": [0.0, 0.6, 0.8], "impact_parameter": 0.0, "azimuth_rad": 0.0 })
}

fn free_meteor() -> Value {
    meteor(
        0,
        json!({ "frame": "barycentric", "state": {
        "position_m": [3.0e11, 0.0, 0.0], "velocity_m_per_s": [0.0, 2.0e4, 0.0] } }),
    )
}

// ---------------------------------------------------------------------------------------------- 1. annulation par l'hôte

fn host_on(world: World, env: &Env) -> HostHandle {
    let data = Arc::new(load(&env.root).expect("données"));
    let host = spawn(world, env.root.clone(), data).expect("hôte");
    host.send(HostCommand::Pause(true)).unwrap();
    let mut last = f64::NAN;
    loop {
        std::thread::sleep(Duration::from_millis(30));
        let time = host.time_tdb_s();
        if host.clock().is_paused() && time == last {
            return host;
        }
        last = time;
    }
}

fn wait_for(host: &HostHandle, seen: &mut Vec<HostNotice>, pred: impl Fn(&[HostNotice]) -> bool) {
    let begun = Instant::now();
    loop {
        seen.extend(host.notices());
        if pred(seen) {
            return;
        }
        assert!(
            begun.elapsed() < Duration::from_secs(120),
            "attente : {seen:?}"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn done(seen: &[HostNotice]) -> bool {
    seen.iter()
        .any(|n| matches!(n, HostNotice::Progress { replay_fraction } if *replay_fraction >= 1.0))
}

fn erased(seen: &[HostNotice]) -> usize {
    seen.iter()
        .filter(|n| matches!(n, HostNotice::Notice { key, .. } if key.0 == NOTICE_ADVANCE_ERASED))
        .count()
}

#[test]
fn cancelling_a_long_advance_through_the_host_goes_back_to_the_start() {
    let env = Env::load();
    let host = host_on(env.world(4), &env);
    let start = host.present_tdb_s().0;
    let target = start + 101.0 * JULIAN_YEAR_S;
    host.send(HostCommand::AdvanceTo {
        t_tdb_s: target,
        follow_moons: false,
    })
    .unwrap();
    let mut seen = Vec::new();
    wait_for(&host, &mut seen, done);
    let (id, epoch) = host
        .event_log()
        .iter()
        .find(|e| e.kind.0 == LONG_ADVANCE_KIND)
        .map(|e| (e.id, e.epoch_tdb_s))
        .expect("avance au journal");
    // L'export d'après l'arrivée se relit : sa date présentée n'est pas avant la fin de l'avance.
    let path = std::env::temp_dir().join(format!("pandora-a14-{}.pscn", std::process::id()));
    seen.clear();
    host.send(HostCommand::Export(path.clone())).unwrap();
    host.send(HostCommand::Import(path.clone())).unwrap();
    wait_for(&host, &mut seen, done);
    assert!(
        !seen
            .iter()
            .any(|n| matches!(n, HostNotice::Rejected { .. } | HostNotice::Fatal { .. })),
        "{seen:?}"
    );
    seen.clear();
    host.send(HostCommand::Cancel(id)).unwrap();
    wait_for(&host, &mut seen, done);
    std::thread::sleep(Duration::from_millis(500));
    seen.extend(host.notices());
    assert_eq!(erased(&seen), 1, "TX-32 une fois : {seen:?}");
    assert!(host.clock().is_paused());
    assert_eq!(host.present_tdb_s().0, epoch, "horloge au départ");
    assert_eq!(host.time_tdb_s(), epoch, "le calcul ne repart pas seul");
    assert!(host.event_log().is_empty());
    host.send(HostCommand::Rewind(epoch)).unwrap();
    seen.clear();
    wait_for(&host, &mut seen, done);
    assert_eq!(erased(&seen), 0, "pas de seconde notice");
}

// ---------------------------------------------------------------------------------------------- 2. avances enchaînées

#[test]
fn two_chained_advances_replay_like_live() {
    let env = Env::load();
    let (first, second) = (t0() + 2.0 * JULIAN_YEAR_S, t0() + 4.0 * JULIAN_YEAR_S);
    let play = |with_earlier: bool| {
        let mut w = env.world(2);
        // En direct aussi l'événement est saisi puis retiré aussitôt : mêmes identifiants d'événement.
        let earlier = w
            .submit(kind("spawn-body"), t0() + DAY_S, free_meteor())
            .unwrap();
        if !with_earlier {
            w.cancel(earlier).unwrap();
        }
        // Un événement ordinaire daté pile de la fin de la première avance.
        w.submit(
            kind("spawn-body"),
            first,
            meteor(
                1,
                json!({ "frame": "barycentric", "state": {
                    "position_m": [-3.0e11, 0.0, 0.0], "velocity_m_per_s": [0.0, -2.0e4, 0.0] } }),
            ),
        )
        .unwrap();
        run(&mut w, t0() + 2.0 * DAY_S);
        long(&mut w, first, false);
        run(&mut w, first);
        long(&mut w, second, false);
        run(&mut w, second);
        (w, earlier)
    };
    let (mut live, earlier) = play(true);
    assert!(
        statuses(&live)
            .iter()
            .all(|s| s.2 == Some(EventStatus::Applied)),
        "{:?}",
        statuses(&live)
    );
    let (scenario, _) = through_file(&live, second, "chained");
    let (mut imported, _) = import(&env, &scenario, 6);
    run(&mut imported, second);
    assert_eq!(statuses(&imported), statuses(&live), "après import");
    assert_eq!(imported.state_hash(), live.state_hash(), "après import");

    live.cancel(earlier).expect("annulation");
    let (direct, _) = play(false);
    assert_eq!(statuses(&live), statuses(&direct), "après annulation");
    assert_eq!(live.state_hash(), direct.state_hash(), "après annulation");
}

// ---------------------------------------------------------------------------------------------- 3. météores

/// Impacts d'une avance longue jusqu'à `until` après la saisie du météore.
fn impacts(
    env: &Env,
    threads: usize,
    follow_moons: bool,
    target_horizons: &str,
    flight_s: f64,
    speed: f64,
    slice_s: f64,
) -> Vec<EventEnvelope> {
    let mut w = env.world(threads);
    let target = by_horizons(&w, &[target_horizons]);
    let t_e = t0() + 20.0 * DAY_S;
    let until = t_e + flight_s + 60.0 * DAY_S;
    w.submit(
        kind("spawn-body"),
        t_e,
        meteor(0, aimed(target, t_e + flight_s, speed)),
    )
    .unwrap();
    long(&mut w, until, follow_moons);
    run_by(&mut w, until, slice_s);
    simulation_events(&w, "impact")
}

fn same_impact(env: &Env, target: &str, flight_s: f64, speed: f64, tolerance_s: f64) {
    let all = impacts(env, 2, true, target, flight_s, speed, BLOCK_S);
    assert_eq!(all.len(), 1, "référence {target} : {all:?}");
    let one = impacts(env, 1, false, target, flight_s, speed, BLOCK_S);
    // Six fils et un autre découpage de l'avance.
    let six = impacts(env, 6, false, target, flight_s, speed, 1.7 * DAY_S);
    assert_eq!(one.len(), 1, "{target} : {one:?}");
    assert_eq!(
        signature(&one[0]),
        signature(&six[0]),
        "{target} : fils et découpage"
    );
    let gap = (one[0].epoch_tdb_s - all[0].epoch_tdb_s).abs();
    let bodies = |e: &EventEnvelope| {
        let w = env.world(1);
        let id = by_horizons(&w, &[target]).0.to_string();
        assert!(
            e.payload.to_string().contains(&id),
            "{target} absent de {}",
            e.payload
        );
    };
    bodies(&one[0]);
    bodies(&all[0]);
    println!("impact {target} : écart {gap:.3} s à « tout suivi »");
    assert!(gap <= tolerance_s, "{target} : {gap} s");
}

#[test]
fn meteors_hit_the_earth_europa_and_jupiter_during_a_long_advance() {
    let env = Env::load();
    // La vitesse d'impact dépasse la vitesse de libération (59,5 km/s pour Jupiter).
    for (target, speed) in [("399", 1.5e4), ("502", 1.5e4), ("599", 6.5e4)] {
        same_impact(&env, target, 2.0 * DAY_S, speed, 1.0);
    }
}

#[test]
fn a_meteor_from_afar_wakes_the_frozen_jupiter_system() {
    let env = Env::load();
    // 200 jours à 65 km/s : hors de la couronne P-B (1,6 au) au départ. Les lunes reprennent à la place gardée : Jupiter
    // s'écarte de quelques centaines de km de la visée.
    same_impact(&env, "599", 200.0 * DAY_S, 6.5e4, 120.0);
}

#[test]
fn a_system_refreezes_once_the_followed_body_has_left() {
    let env = Env::load();
    let (t_e, until) = (t0() + DAY_S, t0() + 2.0 * JULIAN_YEAR_S);
    // Jupiter frôlé à 0,67 au : entrée vers le jour 60, sortie vers le jour 220.
    let play = |threads: usize, slice_s: f64| {
        let mut w = env.world(threads);
        let jupiter = by_horizons(&w, &["599"]);
        let flyby = json!({ "frame": "relative", "reference": jupiter.0, "state": {
            "position_m": [-4.0e11, 0.0, 1.0e11], "velocity_m_per_s": [3.0e4, 0.0, 0.0] } });
        w.submit(kind("spawn-body"), t_e, meteor(0, flyby)).unwrap();
        long(&mut w, until, false);
        let moves = |w: &mut World, day: f64| {
            let offsets = |w: &World| {
                w.moon_offsets()
                    .into_iter()
                    .find(|(p, _)| *p == jupiter)
                    .expect("Jupiter")
                    .1
                    .rho_m
            };
            run_by(w, t0() + day * DAY_S, slice_s);
            let before = offsets(w);
            run_by(w, t0() + (day + 1.0) * DAY_S, slice_s);
            offsets(w) != before
        };
        assert!(!moves(&mut w, 30.0), "figé avant le passage");
        assert!(moves(&mut w, 130.0), "calculé pendant le passage");
        assert!(!moves(&mut w, 400.0), "refigé après le passage");
        let kept = w.moon_offsets();
        run_by(&mut w, until, slice_s);
        assert!(simulation_events(&w, "impact").is_empty());
        (
            w,
            kept.into_iter().map(|(_, o)| o.rho_m).collect::<Vec<_>>(),
        )
    };
    let (mut one, kept) = play(1, BLOCK_S);
    let (six, kept_six) = play(6, 1.7 * DAY_S);
    assert_eq!(kept, kept_six, "même configuration refigée");
    assert_eq!(one.state_hash(), six.state_hash(), "fils et découpage");
    one.rewind_to(t0()).unwrap();
    long(&mut one, until, false);
    run(&mut one, until);
    assert_eq!(one.state_hash(), six.state_hash(), "refaire l'avance");
}

#[test]
fn cancelling_a_loaded_advance_says_the_event_is_historical() {
    let env = Env::load();
    let target = t0() + 3.0 * JULIAN_YEAR_S;
    let mut w = env.world(1);
    let id = long(&mut w, target, false);
    run(&mut w, target);
    let game = w
        .to_game(&pandora_world::GameMeta {
            app_version: "0.0.0-test".to_owned(),
            build_id: "test-build".to_owned(),
            settings: meta(t0()).settings,
            view: None,
        })
        .expect("enregistrement");
    let loaded = World::from_game(registries(), &env.build(1, Default::default()), &game, &[])
        .expect("relecture")
        .0;
    let host = host_on(loaded, &env);
    host.notices();
    host.send(HostCommand::Cancel(id)).unwrap();
    let mut seen = Vec::new();
    wait_for(&host, &mut seen, |s| {
        s.iter().any(|n| matches!(n, HostNotice::Rejected { .. }))
    });
    assert!(
        seen.iter()
            .any(|n| matches!(n, HostNotice::Rejected { key, .. }
            if key.0 == "world-event-historical")),
        "{seen:?}"
    );
}

// ---------------------------------------------------------------------------------------------- 4. intrus proche

#[test]
fn an_intruder_just_after_the_departure_gives_the_same_bits_when_redone() {
    let env = Env::load();
    let t_e = t0() + DAY_S;
    let intruder = |w: &mut World| {
        let jupiter = by_horizons(w, &["599"]);
        w.submit(
            kind("create-body"),
            t_e,
            json!({ "object": 0, "region": 0, "name": "Intrus", "body": "planet", "mass_kg": 6.0e24,
                "ice_fraction": 0.0, "gas_fraction": 0.0,
                "trajectory": { "frame": "relative", "reference": jupiter.0, "state": {
                    "position_m": [0.0, 0.0, 8.0e10], "velocity_m_per_s": [3.0e2, 0.0, -3.0e3] } } }),
        )
        .unwrap();
    };
    // L'instant de la rupture, tout suivi.
    let mut reference = env.world(2);
    intruder(&mut reference);
    run(&mut reference, t_e + 200.0 * DAY_S);
    let crossing = simulation_events(&reference, "dissolve-subsystem")[0].epoch_tdb_s;
    // Départ un jour avant : le global, produit en avance, a déjà passé la rupture.
    assert!(
        crossing > t_e + DAY_S,
        "intrus dehors à la création : {crossing}"
    );
    let departure = crossing - DAY_S;
    let target = departure + JULIAN_YEAR_S;
    let mut w = env.world(2);
    intruder(&mut w);
    run(&mut w, departure);
    long(&mut w, target, false);
    let offsets = |w: &World| -> Vec<(ObjectId, Vec<[f64; 3]>)> {
        w.moon_offsets()
            .into_iter()
            .map(|(p, o)| (p, o.rho_m))
            .collect()
    };
    w.advance_to(departure + 600.0).unwrap();
    let frozen = offsets(&w);
    w.advance_to(departure + 1_200.0).unwrap();
    assert_eq!(offsets(&w), frozen, "figé tant que l'intrus est dehors");
    run(&mut w, target);
    let dissolved = simulation_events(&w, "dissolve-subsystem");
    assert_eq!(dissolved.len(), 1, "{dissolved:?}");
    let arrival = w.state_hash();
    w.rewind_to(departure).unwrap();
    assert!(w.event_log().iter().all(|e| e.kind.0 != LONG_ADVANCE_KIND));
    long(&mut w, target, false);
    run(&mut w, target);
    assert_eq!(w.state_hash(), arrival, "la refaire rend les mêmes bits");
}

// ---------------------------------------------------------------------------------------------- 5. mineurs

#[test]
fn a_scenario_that_would_install_a_suspended_state_is_refused() {
    let env = Env::load();
    let target = t0() + 3.0 * JULIAN_YEAR_S;
    let mut w = env.world(1);
    long(&mut w, target, false);
    run(&mut w, target);
    let (good, _) = through_file(&w, target, "suspended");
    let refused = |s: &pandora_scenario::Scenario| {
        World::from_scenario(
            registries(),
            &env.build(1, Default::default()),
            s,
            &mut |_| {},
        )
        .is_err()
    };
    assert!(!refused(&good));
    let mut inside = good.clone();
    inside.present_tdb_s = t0() + JULIAN_YEAR_S;
    assert!(refused(&inside), "époque < présent < fin");
    let mut too_far = good.clone();
    too_far.events[0].payload["until_tdb_s"] = json!(pandora_world::time::SIM_MAX_TDB_S + 1.0);
    assert!(refused(&too_far), "fin au-delà de la borne");
    // Une avance planifiée suspendrait le monde en lecture normale.
    let mut planned = good.clone();
    planned.events[0].epoch_tdb_s = target + 10.0;
    planned.events[0].payload["until_tdb_s"] = json!(target + JULIAN_YEAR_S);
    assert!(refused(&planned), "présent < époque < fin");

    let game = w
        .to_game(&pandora_world::GameMeta {
            app_version: "0.0.0-test".to_owned(),
            build_id: "test-build".to_owned(),
            settings: meta(t0()).settings,
            view: None,
        })
        .expect("enregistrement");
    let load =
        |g: &_| World::from_game(registries(), &env.build(1, Default::default()), g, &[]).map(drop);
    load(&game).expect("partie saine");
    let mut bad = game.clone();
    bad.header.events[0].payload["until_tdb_s"] = json!(target + 1.0);
    assert!(load(&bad).is_err(), "partie : fin après l'instant du monde");
}

#[test]
fn a_kicked_sun_does_not_drag_the_asteroids() {
    let env = Env::load();
    let t_e = t0() + JULIAN_YEAR_S;
    let target = t0() + 3.0 * JULIAN_YEAR_S;
    let mut reference = env.world(1);
    let sun = by_horizons(&reference, &["10"]);
    run(&mut reference, t_e);
    let mut kicked = state(&reference, sun);
    kicked.velocity_m_per_s[0] += 1.0e3;
    let mut w = env.world(1);
    let asteroid = w
        .objects()
        .iter()
        .find(|o| o.category.0 == "test_mass")
        .map(|o| o.id)
        .unwrap();
    let axis = |w: &World| {
        let (a, s) = (state(w, asteroid), state(w, sun));
        let sub =
            |a: [f64; 3], b: [f64; 3]| icrf_to_ecliptic([a[0] - b[0], a[1] - b[1], a[2] - b[2]]);
        let mu = w.objects().get(sun).unwrap().properties[&pandora_model::PropertyKey::new("gm")]
            .value_si;
        elements_from_state(
            sub(a.position_m, s.position_m),
            sub(a.velocity_m_per_s, s.velocity_m_per_s),
            mu,
            w.time_tdb_s(),
        )
        .expect("lié")
        .a_m
    };
    let departure = axis(&w);
    let modify = json!({ "object": sun.0, "state": kicked });
    reference
        .submit(kind("modify-body"), t_e, modify.clone())
        .unwrap();
    reference.advance_to(t_e).unwrap();
    let followed = axis(&reference);
    assert!(
        (followed / departure - 1.0).abs() > 1.0e-3,
        "le Soleil a bougé seul : {followed} contre {departure}"
    );
    w.submit(kind("modify-body"), t_e, modify).unwrap();
    long(&mut w, target, false);
    run(&mut w, target);
    let arrival = axis(&w);
    assert!(
        (arrival / followed - 1.0).abs() <= 1.0e-2,
        "ellipses relues : {arrival} contre {followed} (départ {departure})"
    );
}

#[test]
fn the_estimate_counts_the_threshold_from_the_presented_date() {
    let env = Env::load();
    let host = host_on(env.world(4), &env);
    // Quelques jours d'horloge : le calcul garde alors de l'avance sur la date présentée.
    host.send(HostCommand::SetWarp(1.0e7)).unwrap();
    host.send(HostCommand::Pause(false)).unwrap();
    std::thread::sleep(Duration::from_millis(500));
    host.send(HostCommand::Pause(true)).unwrap();
    std::thread::sleep(Duration::from_millis(500));
    let present = host.present_tdb_s().0;
    let lead_s = host.time_tdb_s() - present;
    assert!(
        lead_s > 0.0,
        "le calcul précède la date présentée : {lead_s}"
    );
    // Plus de 100 ans après la date présentée, moins après le calcul.
    let target = present + 100.0 * JULIAN_YEAR_S + lead_s / 2.0;
    let estimate = |follow_moons| {
        host.estimate_advance_s(target, follow_moons)
            .recv_timeout(Duration::from_secs(60))
            .expect("fil d'estimation")
            .expect("estimation")
    };
    let (kept, followed) = (estimate(false), estimate(true));
    println!("avance {lead_s:.0} s : lunes gardées {kept:.1} s, suivies {followed:.1} s");
    assert!(followed > 2.0 * kept, "{kept} contre {followed}");
}

// ---------------------------------------------------------------------------------------------- 7. contact à l'arrivée

#[test]
fn an_asteroid_replaced_inside_a_planet_collides_on_arrival() {
    let env = Env::load();
    let until = t0() + 2.0 * JULIAN_YEAR_S;
    let mut reference = env.world(1);
    let asteroid = reference
        .objects()
        .iter()
        .find(|o| o.category.0 == "test_mass")
        .map(|o| o.id)
        .unwrap();
    long(&mut reference, until, false);
    run(&mut reference, until);
    let a = state(&reference, asteroid);
    // Une planète lancée une heure avant l'arrivée vers la place qu'aura l'astéroïde.
    let flight_s = 3_600.0;
    let mut v = a.velocity_m_per_s;
    v[0] += 1.0e4;
    let p = a.position_m;
    let position = [
        p[0] - v[0] * flight_s,
        p[1] - v[1] * flight_s,
        p[2] - v[2] * flight_s,
    ];
    let wall = |until_of_advance: f64| {
        let mut w = env.world(1);
        w.submit(
            kind("create-body"),
            until - flight_s,
            json!({ "object": 0, "region": 0, "name": "Mur", "body": "planet", "mass_kg": 6.0e24,
                "ice_fraction": 0.0, "gas_fraction": 0.0,
                "trajectory": { "frame": "barycentric", "state": {
                    "position_m": position, "velocity_m_per_s": v } } }),
        )
        .unwrap();
        let id = long(&mut w, until_of_advance, false);
        w.advance_to(until - flight_s).unwrap();
        assert!(
            simulation_events(&w, "impact").is_empty(),
            "rien avant l'arrivée"
        );
        w.advance_to(until).unwrap();
        (w, id)
    };
    // À l'arrivée, puis par « arrêter ici » à la même date : le contact est traité sans avancer davantage.
    let (mut arrived, _) = wall(until);
    // Retour exact à l'arrivée : l'impact y est toujours.
    let arrival = arrived.state_hash();
    arrived.advance_to(until + DAY_S).unwrap();
    arrived.rewind_to(until).unwrap();
    assert_eq!(arrived.state_hash(), arrival, "retour à l'arrivée");
    let (mut stopped, id) = wall(until + JULIAN_YEAR_S);
    stopped.stop_long_advance(id).unwrap();
    for w in [arrived, stopped] {
        let hits = simulation_events(&w, "impact");
        assert_eq!(hits.len(), 1, "contact vérifié à l'arrivée : {hits:?}");
        assert_eq!(hits[0].epoch_tdb_s, until);
    }
}
