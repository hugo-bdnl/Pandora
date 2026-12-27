//! Lot A1.4 d'E2.2a : avance longue, suspension, réveil, retour arrière (ADR-0033 § 3, D183, D184).
//!
//! Le monde accepte un `long-advance` de toute durée (le seuil de 100 ans est celui de l'hôte) : les preuves courantes
//! emploient quelques années, les durées des critères sont au niveau lent.
//!
//! | Test | CA |
//! |---|---|
//! | `ca219_planets_keep_their_bits_and_moons_their_place` (5 ans ; lent : 200 ans) | 219 |
//! | `ca219_a_stopped_advance_has_the_bits_of_a_shorter_one` (5 ans ; lent : 1 000 ans) | 219 |
//! | `ca220_asteroids_are_placed_on_their_departure_ellipse` (300 ans ; lent : 3 000, 10 000) | 220, TOL-98 (c) |
//! | `ca221_a_planned_event_applies_on_a_complete_world` | 221 |
//! | `ca221_an_intruder_wakes_the_moons_of_jupiter` | 221 |
//! | `ca221_an_approaching_intruder_wakes_the_frozen_system` | 221 |
//! | `ca222_back_to_the_start_erases_the_advance` | 222 |
//! | `a_saved_game_with_a_long_advance_continues_like_the_uninterrupted_one` | ADR-0033 Vérification 12 |
//! | `the_host_suspends_beyond_a_hundred_years` (seul) | 217, 222 |

mod p8b_common;

use std::sync::Arc;
use std::time::{Duration, Instant};

use p8b_common::*;
use pandora_data::{FIRST_RUNTIME_OBJECT_ID, load};
use pandora_model::{ObjectId, StateVector};
use pandora_sim::constants::{AU_M, DAY_S, JULIAN_YEAR_S};
use pandora_sim::kepler::{
    ConicElements, JupiterResonance, elements_from_state, icrf_to_ecliptic, mean_longitude_rad,
};
use pandora_world::host::{
    HostCommand, HostHandle, HostNotice, NOTICE_ADVANCE_ERASED, ScenarioConfig, spawn,
};
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::{EventStatus, GameMeta, LONG_ADVANCE_KIND, World, WorldError};
use serde_json::json;

const BLOCK_S: f64 = 32.0 * DAY_S;

fn run(w: &mut World, target: f64) {
    while w.time_tdb_s() < target {
        w.advance_to(target.min(w.time_tdb_s() + BLOCK_S))
            .expect("avance");
    }
}

/// Saisit un `long-advance` à l'instant du monde.
fn long(w: &mut World, until: f64, follow_moons: bool) -> pandora_model::EventId {
    w.submit(
        kind(LONG_ADVANCE_KIND),
        w.time_tdb_s(),
        json!({ "until_tdb_s": until, "follow_moons": follow_moons }),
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

fn bits(s: StateVector) -> [u64; 6] {
    let (p, v) = (s.position_m, s.velocity_m_per_s);
    [p[0], p[1], p[2], v[0], v[1], v[2]].map(f64::to_bits)
}

/// Le global : tout corps massif hors des systèmes de lunes (Soleil, planètes sans lunes suivies, Pluton, Lune, Cérès,
/// Pallas, Vesta), puis le barycentre de chaque système de lunes.
fn global_bits(w: &World) -> Vec<(ObjectId, [u64; 6])> {
    let systems = w.moon_offsets();
    let planets: Vec<ObjectId> = systems.iter().map(|(p, _)| *p).collect();
    let moons = w
        .objects()
        .iter()
        .filter(|o| o.category.0 == "moon" && o.horizons_id.as_deref() != Some("301"))
        .map(|o| o.id)
        .collect::<Vec<_>>();
    w.objects()
        .iter()
        .filter(|o| {
            o.category.0 != "test_mass" && !moons.contains(&o.id) && !planets.contains(&o.id)
        })
        .map(|o| (o.id, bits(state(w, o.id))))
        .chain(systems.iter().map(|(p, o)| (*p, bits(o.barycentre))))
        .collect()
}

type Offsets = Vec<(ObjectId, Vec<[u64; 3]>, Vec<[u64; 3]>)>;

fn offsets(w: &World) -> Offsets {
    let bits = |v: &[[f64; 3]]| v.iter().map(|x| x.map(f64::to_bits)).collect();
    w.moon_offsets()
        .iter()
        .map(|(planet, o)| (*planet, bits(&o.rho_m), bits(&o.drho_m_per_s)))
        .collect()
}

fn moons_stay(years_long: f64) {
    let env = Env::load();
    let target = t0() + years_long * JULIAN_YEAR_S;
    let mut all = env.world(4);
    run(&mut all, target);

    let mut followed = env.world(4);
    long(&mut followed, target, true);
    run(&mut followed, target);

    let mut kept = env.world(4);
    long(&mut kept, target, false);
    kept.advance_to(kept.time_tdb_s()).unwrap();
    let departure = offsets(&kept);
    assert!(!departure.is_empty(), "des systèmes de lunes");
    run(&mut kept, target);

    let reference = global_bits(&all);
    assert!(reference.len() >= 10, "{}", reference.len());
    assert_eq!(global_bits(&followed), reference, "lunes suivies");
    assert_eq!(global_bits(&kept), reference, "lunes gardées");
    assert_eq!(offsets(&kept), departure, "lunes gardées : même place");
    assert_ne!(offsets(&followed), departure, "lunes suivies : calculées");
    assert_eq!(
        offsets(&followed),
        offsets(&all),
        "lunes suivies : mêmes bits"
    );
    // Tout est revenu au calcul : une année de plus est possible et chaque astre est lisible.
    run(&mut kept, target + JULIAN_YEAR_S);
    for o in kept.objects().iter() {
        state(&kept, o.id);
    }
}

#[test]
fn ca219_planets_keep_their_bits_and_moons_their_place() {
    moons_stay(5.0);
}

#[test]
fn ca219_two_hundred_years_planets_keep_their_bits_and_moons_their_place() {
    moons_stay(200.0);
}

fn stopped_is_shorter(planned: f64, stop: f64) {
    let env = Env::load();
    let (planned, stop) = (t0() + planned * JULIAN_YEAR_S, t0() + stop * JULIAN_YEAR_S);
    let mut stopped = env.world(1);
    let id = long(&mut stopped, planned, false);
    run(&mut stopped, stop);
    stopped.stop_long_advance(id).expect("arrêt");
    let mut direct = env.world(6);
    long(&mut direct, stop, false);
    run(&mut direct, stop);
    assert_eq!(stopped.state_hash(), direct.state_hash(), "à l'arrêt");
    assert_eq!(stopped.event_log(), direct.event_log());
    run(&mut stopped, stop + JULIAN_YEAR_S);
    run(&mut direct, stop + JULIAN_YEAR_S);
    assert_eq!(stopped.state_hash(), direct.state_hash(), "un an après");
}

#[test]
fn ca219_a_stopped_advance_has_the_bits_of_a_shorter_one() {
    stopped_is_shorter(20.0, 5.0);
}

#[test]
fn ca219_a_thousand_years_stopped_has_the_bits_of_a_shorter_advance() {
    stopped_is_shorter(1_000.0, 300.0);
}

fn angle(a: f64) -> f64 {
    (a - (a / std::f64::consts::TAU).round() * std::f64::consts::TAU).abs()
}

fn heliocentric(w: &World, id: ObjectId) -> Option<ConicElements> {
    let sun = by_horizons(w, &["10"]);
    let (b, s) = (state(w, id), state(w, sun));
    let sub = |a: [f64; 3], b: [f64; 3]| icrf_to_ecliptic([a[0] - b[0], a[1] - b[1], a[2] - b[2]]);
    let mu = w.objects().get(sun)?.properties[&pandora_model::PropertyKey::new("gm")].value_si;
    elements_from_state(
        sub(b.position_m, s.position_m),
        sub(b.velocity_m_per_s, s.velocity_m_per_s),
        mu,
        w.time_tdb_s(),
    )
    .ok()
}

/// `λ_J` héliocentrique, lue sur le même corps que le code (la planète), avec `μ☉ + μ_J`.
fn jupiter_longitude(w: &World) -> f64 {
    let (sun, jupiter) = (by_horizons(w, &["10"]), by_horizons(w, &["599"]));
    let (b, s) = (state(w, jupiter), state(w, sun));
    let sub = |a: [f64; 3], b: [f64; 3]| icrf_to_ecliptic([a[0] - b[0], a[1] - b[1], a[2] - b[2]]);
    let gm = |id| {
        w.objects().get(id).unwrap().properties[&pandora_model::PropertyKey::new("gm")].value_si
    };
    let el = elements_from_state(
        sub(b.position_m, s.position_m),
        sub(b.velocity_m_per_s, s.velocity_m_per_s),
        gm(sun) + gm(jupiter),
        w.time_tdb_s(),
    )
    .expect("Jupiter liée");
    mean_longitude_rad(&el)
}

/// TOL-98 (c) : `a, e, i, Ω, ω` de départ à 1e-9 (relatif pour `a`).
fn asteroids_keep_their_ellipse(years_long: f64) {
    let env = Env::load();
    let target = t0() + years_long * JULIAN_YEAR_S;
    let mut w = env.world(4);
    let asteroids: Vec<ObjectId> = w
        .objects()
        .iter()
        .filter(|o| o.category.0 == "test_mass")
        .map(|o| o.id)
        .collect();
    let departure: Vec<_> = asteroids
        .iter()
        .filter_map(|&id| Some((id, heliocentric(&w, id)?)))
        .collect();
    assert!(departure.len() >= 10, "{}", departure.len());
    let jupiter_departure = jupiter_longitude(&w);
    long(&mut w, target, false);
    let begun = Instant::now();
    run(&mut w, target);
    let elapsed_s = begun.elapsed().as_secs_f64();
    let (mut worst, mut trojans, mut worst_phase) = (0.0_f64, 0, 0.0_f64);
    let dt = w.time_tdb_s() - t0();
    let jupiter_arrival = jupiter_longitude(&w);
    for (id, before) in &departure {
        let after = heliocentric(&w, *id).expect("astéroïde lié à l'arrivée");
        let errors = [
            (after.a_m - before.a_m).abs() / before.a_m,
            (after.e - before.e).abs(),
            angle(after.i_rad - before.i_rad),
            angle(after.raan_rad - before.raan_rad),
            angle(after.arg_periapsis_rad - before.arg_periapsis_rad),
        ];
        worst = errors.into_iter().fold(worst, f64::max);
        // Troyens : `λ − λ_J` conservé ; les autres : `M = M₀ + √(μ☉/a³) Δt`.
        let phase = match JupiterResonance::of(before) {
            JupiterResonance::Trojan => {
                trojans += 1;
                angle(
                    (mean_longitude_rad(&after) - jupiter_arrival)
                        - (mean_longitude_rad(before) - jupiter_departure),
                )
            }
            JupiterResonance::Hilda => angle(
                (3.0 * jupiter_arrival - 2.0 * mean_longitude_rad(&after))
                    - (3.0 * jupiter_departure - 2.0 * mean_longitude_rad(before)),
            ),
            JupiterResonance::None => angle(
                after.mean_anomaly_at_epoch_rad
                    - before.mean_anomaly_at_epoch_rad
                    - (before.mu_m3_per_s2 / (before.a_m * before.a_m * before.a_m)).sqrt() * dt,
            ),
        };
        worst_phase = worst_phase.max(phase);
    }
    println!(
        "CA-220 : {years_long} ans, {} astéroïdes dont {trojans} troyens, pire écart {worst:.2e}, phase {worst_phase:.2e} rad, {elapsed_s:.1} s",
        departure.len()
    );
    assert!(trojans >= 2, "{trojans}");
    assert!(worst <= 1.0e-9, "{worst:e}");
    assert!(worst_phase <= 1.0e-6, "{worst_phase:e}");
}

#[test]
fn ca220_asteroids_are_placed_on_their_departure_ellipse() {
    asteroids_keep_their_ellipse(300.0);
}

#[test]
fn ca220_asteroids_at_three_thousand_years() {
    asteroids_keep_their_ellipse(3_000.0);
}

#[test]
fn ca220_asteroids_at_ten_thousand_years() {
    asteroids_keep_their_ellipse(10_000.0);
}

/// TOL-98 (c), résonances avec Jupiter : `λ − λ_J` (troyens) et `3λ_J − 2λ` (Hilda) conservés à 1e-6 rad.
#[test]
fn ca220_trojans_and_hildas_keep_their_resonance() {
    use pandora_sim::kepler::{
        JUPITER_MEAN_MOTION_RAD_PER_S as N_J, jupiter_longitude_advance_rad, replaced_elements,
        state_from_elements, wrap_two_pi,
    };
    let mu = pandora_sim::constants::GM_SUN_M3_PER_S2;
    let elements = |a_au: f64, m: f64| ConicElements {
        a_m: a_au * AU_M,
        e: 0.1,
        i_rad: 0.2,
        raan_rad: 1.0,
        arg_periapsis_rad: 2.0,
        mean_anomaly_at_epoch_rad: m,
        epoch_tdb_s: 0.0,
        mu_m3_per_s2: mu,
    };
    let jupiter_departure = 0.6;
    for (years_long, wander) in [(300.0, 0.05), (3_000.0, -2.7), (10_000.0, 0.2)] {
        let t = years_long * JULIAN_YEAR_S;
        // Jupiter à l'arrivée : son moyen mouvement publié, à un écart près (moins d'un demi-tour).
        let jupiter_arrival = wrap_two_pi(jupiter_departure + N_J * t + wander);
        let advance = jupiter_longitude_advance_rad(jupiter_departure, jupiter_arrival, t);
        // Non réduite, tours compris : une erreur d'un tour est invisible dans `3λ_J − 2λ`.
        let expected = N_J * t + wander;
        assert!(
            (advance - expected).abs() <= 1.0e-6,
            "{years_long} ans : Δλ_J {advance} au lieu de {expected}"
        );
        for (a_au, i, j) in [(5.2, 1.0, 1.0), (3.96, -2.0, 3.0)] {
            let before = elements(a_au, 0.3);
            let placed = replaced_elements(&before, Some(advance), t);
            let (r, v) = state_from_elements(&placed, t).unwrap();
            let after = elements_from_state(r, v, mu, t).unwrap();
            // Troyen : i λ − j λ_J = λ − λ_J ; Hilda : 3 λ_J − 2 λ.
            let resonant = |el: &ConicElements, jup: f64| {
                i * mean_longitude_rad(el) + if i > 0.0 { -j } else { j } * jup
            };
            let drift =
                angle(resonant(&after, jupiter_arrival) - resonant(&before, jupiter_departure));
            assert!(
                drift <= 1.0e-6,
                "a = {a_au} au, {years_long} ans : {drift:e} rad"
            );
        }
    }
}

#[test]
fn ca221_a_planned_event_applies_on_a_complete_world() {
    let env = Env::load();
    let target = t0() + 6.0 * JULIAN_YEAR_S;
    let t_e = t0() + 2.0 * JULIAN_YEAR_S + 0.5;
    let meteor = ObjectId(FIRST_RUNTIME_OBJECT_ID);
    let spawn_payload = json!({
        "object": meteor.0, "kind": "meteor", "name": "Tir", "region": 0,
        "mass_kg": 1.0e6, "radius_m": 10.0,
        "trajectory": { "frame": "barycentric", "state": {
            "position_m": [3.0e11, 0.0, 0.0], "velocity_m_per_s": [0.0, 2.0e4, 0.0] } },
    });
    let mut w = env.world(2);
    let planned = w.submit(kind("spawn-body"), t_e, spawn_payload).unwrap();
    long(&mut w, target, false);
    w.advance_to(t_e).unwrap();
    assert_eq!(w.event_status(planned), Some(EventStatus::Applied));
    let created = bits(state(&w, meteor));
    run(&mut w, target);
    assert_ne!(bits(state(&w, meteor)), created, "le météore est suivi");
}

#[test]
fn ca221_an_intruder_wakes_the_moons_of_jupiter() {
    let env = Env::load();
    let target = t0() + 3.0 * JULIAN_YEAR_S;
    let t_e = t0() + JULIAN_YEAR_S;
    let mut w = env.world(2);
    let jupiter = by_horizons(&w, &["599"]);
    let europa = by_horizons(&w, &["502"]);
    let planned = w
        .submit(
            kind("create-body"),
            t_e,
            json!({ "object": 0, "region": 0, "name": "Intrus", "body": "planet", "mass_kg": 6.0e24,
                "ice_fraction": 0.0, "gas_fraction": 0.0,
                "trajectory": { "frame": "relative", "reference": jupiter.0, "state": {
                    "position_m": [1.0e10, 0.0, 0.0], "velocity_m_per_s": [0.0, 1.0e3, 0.0] } } }),
        )
        .unwrap();
    long(&mut w, target, false);
    w.advance_to(t0()).unwrap();
    let systems = offsets(&w).len();
    run(&mut w, target);
    assert_eq!(w.event_status(planned), Some(EventStatus::Applied));
    assert!(
        w.event_log()
            .iter()
            .any(|e| e.kind.0 == "dissolve-subsystem"),
        "réveil puis dissolution"
    );
    assert_eq!(offsets(&w).len(), systems - 1);
    state(&w, europa);
}

/// L'intrus part hors de la sphère de Jupiter et y entre pendant la suspension : le système figé se réveille seul.
#[test]
fn ca221_an_approaching_intruder_wakes_the_frozen_system() {
    let env = Env::load();
    let (t_e, target) = (t0() + DAY_S, t0() + 4.0 * JULIAN_YEAR_S);
    let run_once = |threads: usize| {
        let mut w = env.world(threads);
        let jupiter = by_horizons(&w, &["599"]);
        w.submit(
            kind("create-body"),
            t_e,
            json!({ "object": 0, "region": 0, "name": "Intrus", "body": "planet", "mass_kg": 6.0e24,
                "ice_fraction": 0.0, "gas_fraction": 0.0,
                "trajectory": { "frame": "relative", "reference": jupiter.0, "state": {
                    "position_m": [0.0, 0.0, 8.0e10], "velocity_m_per_s": [0.0, 0.0, -3.0e3] } } }),
        )
        .unwrap();
        long(&mut w, target, false);
        w.advance_to(t_e).unwrap();
        w.advance_to(t_e + DAY_S).unwrap();
        let frozen = offsets(&w);
        run(&mut w, t_e + 30.0 * DAY_S);
        assert_eq!(offsets(&w), frozen, "figé tant que l'intrus est loin");
        run(&mut w, target);
        let breaks: Vec<_> = w
            .event_log()
            .iter()
            .filter(|e| e.kind.0 == "dissolve-subsystem")
            .map(signature)
            .collect();
        assert_eq!(breaks.len(), 1, "{breaks:?}");
        assert!(f64::from_bits(breaks[0].0) > t_e + 30.0 * DAY_S);
        (w.state_hash(), breaks)
    };
    assert_eq!(run_once(1), run_once(6));
}

#[test]
fn ca222_back_to_the_start_erases_the_advance() {
    let env = Env::load();
    let start = t0() + 0.5 * JULIAN_YEAR_S;
    let target = start + 5.0 * JULIAN_YEAR_S;
    let mut w = env.world(2);
    let later = w
        .submit(
            kind("set-fidelity"),
            target + 10.0,
            json!({ "region": 0, "level": "NBody" }),
        )
        .unwrap();
    run(&mut w, start);
    let departure = w.state_hash();
    let id = long(&mut w, target, false);
    run(&mut w, target);
    let arrival = w.state_hash();
    run(&mut w, target + 20.0);

    let inside = w.state_hash();
    assert!(matches!(
        w.rewind_to(start + JULIAN_YEAR_S),
        Err(WorldError::InsideLongAdvance { .. })
    ));
    assert!(matches!(
        w.submit(
            kind("remove-body"),
            start + JULIAN_YEAR_S,
            json!({ "object": 3 })
        ),
        Err(WorldError::InsideLongAdvance { .. })
    ));
    assert_eq!(w.state_hash(), inside, "état intact");

    // Une date d'après l'arrivée reste accessible sans rien effacer.
    w.rewind_to(target).expect("retour à l'arrivée");
    assert_eq!(w.state_hash(), arrival);
    assert!(w.take_erased_advance().is_none());

    w.cancel(id).expect("annulation");
    assert_eq!(w.time_tdb_s(), start);
    assert_eq!(w.state_hash(), departure, "bit-identique au départ");
    assert!(!w.event_log().contains(id), "avance effacée");
    assert_eq!(w.take_erased_advance(), Some(target));
    assert_eq!(w.event_status(later), Some(EventStatus::Pending));
    w.advance_to(start + DAY_S).unwrap();
    assert!(w.event_log().contains(later));

    w.rewind_to(start).unwrap();
    long(&mut w, target, false);
    run(&mut w, target);
    assert_eq!(w.state_hash(), arrival, "la refaire rend les mêmes bits");
    // Avant le départ : effacée aussi.
    w.rewind_to(t0()).unwrap();
    assert!(w.event_log().iter().all(|e| e.kind.0 != LONG_ADVANCE_KIND));
}

#[test]
fn a_saved_game_with_a_long_advance_continues_like_the_uninterrupted_one() {
    let env = Env::load();
    let target = t0() + 5.0 * JULIAN_YEAR_S;
    for follow_moons in [false, true] {
        let mut w = env.world(1);
        long(&mut w, target, follow_moons);
        w.advance_to(t0() + JULIAN_YEAR_S).unwrap();
        let game_meta = GameMeta {
            app_version: "0.0.0-test".to_owned(),
            build_id: "test-build".to_owned(),
            settings: meta(t0()).settings,
            view: None,
        };
        assert!(
            matches!(w.to_game(&game_meta), Err(WorldError::AdvanceInProgress)),
            "un état suspendu ne s'enregistre pas"
        );
        run(&mut w, target);
        let game = w.to_game(&game_meta).expect("enregistrement");
        let build = env.build(6, SnapshotPolicy::default());
        let mut loaded = World::from_game(registries(), &build, &game, &[])
            .expect("relecture")
            .0;
        assert_eq!(loaded.state_hash(), w.state_hash());
        run(&mut w, target + JULIAN_YEAR_S);
        run(&mut loaded, target + JULIAN_YEAR_S);
        assert_eq!(loaded.state_hash(), w.state_hash(), "un an après");
    }
}

// --------------------------------------------------------------------------------------------------------- hôte

fn host_on(world: World, env: &Env) -> HostHandle {
    let data = Arc::new(load(&env.root).expect("données"));
    let host = spawn(world, env.root.clone(), data).expect("hôte");
    host.set_scenario_config(ScenarioConfig {
        build_id: "test-build".to_owned(),
        ..ScenarioConfig::default()
    });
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
            begun.elapsed() < Duration::from_secs(600),
            "attente : {seen:?}"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn done(seen: &[HostNotice]) -> bool {
    seen.iter()
        .any(|n| matches!(n, HostNotice::Progress { replay_fraction } if *replay_fraction >= 1.0))
}

#[test]
fn the_host_suspends_beyond_a_hundred_years() {
    let env = Env::load();
    let host = host_on(env.world(4), &env);
    let start = host.present_tdb_s().0;
    let target = start + 101.0 * JULIAN_YEAR_S;
    let estimate = host
        .estimate_advance_s(target, false)
        .recv_timeout(Duration::from_secs(30))
        .ok()
        .flatten()
        .expect("estimation");
    let begun = Instant::now();
    host.send(HostCommand::AdvanceTo {
        t_tdb_s: target,
        follow_moons: false,
    })
    .unwrap();
    let mut seen = Vec::new();
    wait_for(&host, &mut seen, done);
    let measured = begun.elapsed().as_secs_f64();
    println!("101 ans, lunes gardées : estimé {estimate:.1} s, mesuré {measured:.1} s");
    assert!(estimate <= 2.0 * measured && measured <= 2.0 * estimate);
    assert_eq!(host.time_tdb_s(), target);
    let log = host.event_log();
    assert_eq!(
        log.iter().filter(|e| e.kind.0 == LONG_ADVANCE_KIND).count(),
        1
    );
    host.send(HostCommand::Rewind(start)).unwrap();
    seen.clear();
    wait_for(&host, &mut seen, |s| {
        s.iter()
            .any(|n| matches!(n, HostNotice::Notice { key, .. } if key.0 == NOTICE_ADVANCE_ERASED))
    });
    assert!(host.event_log().is_empty());
}
