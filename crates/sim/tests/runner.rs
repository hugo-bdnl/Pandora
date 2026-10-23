//! `sim::runner` : fil physique, anneau de polynômes, bornage d'horloge (spec 002 F10) et CA-15 côté runner.
//! Tous les tests contiennent « runner » dans leur nom (le harnais les retrouve ainsi).
//!
//! Le runner ne lit aucune horloge (D5) : l'instant cible vient de l'appelant (`set_target_tdb_s`, ici piloté par
//! `Instant` dans le test). Attentes sur l'horloge murale : bornées par des délais généreux (20 s) ; aucune
//! assertion ne dépend d'une cadence précise, seulement de l'ordre des événements.

mod common;

use std::time::{Duration, Instant};

use common::*;
use pandora_sim::constants::JULIAN_YEAR_S;
use pandora_sim::runner::{self, Handle, LEAD_S, clock_target_tdb_s};
use pandora_sim::{
    BodyState, ForceKernel, ForceModel, Ias15, Ias15Config, Integrator, State, state_hash,
};

const TIMEOUT: Duration = Duration::from_secs(20);

fn wait_until(handle: &Handle, mut done: impl FnMut(&Handle) -> bool) {
    let start = Instant::now();
    while !done(handle) {
        assert!(
            start.elapsed() < TIMEOUT,
            "délai dépassé : {:?}",
            handle.stats()
        );
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn ias15(config: Ias15Config) -> Ias15 {
    Ias15::new(config).expect("configuration")
}

/// Soleil + Terre, instant initial 1000 s.
fn mini_state() -> State {
    let body = |gm, p, v| BodyState {
        gm_m3_per_s2: gm,
        radius_m: 1.0,
        position_m: p,
        velocity_m_per_s: v,
    };
    State {
        t_tdb_s: 1000.0,
        bodies: vec![
            body(1.32712440041279e20, [0.0; 3], [0.0; 3]),
            body(
                3.986004418e14,
                [1.495978707e11, 0.0, 0.0],
                [0.0, 29784.7, 0.0],
            ),
        ],
    }
}

#[test]
fn runner_final_state_is_bit_identical_to_a_free_integrator_after_the_same_steps() {
    let scene = r1_scene();
    for (kernel, threads) in [(ForceKernel::Pairwise, 1), (ForceKernel::PerTarget, 3)] {
        let config = Ias15Config {
            threads,
            ..Ias15Config::default()
        };
        let model = ForceModel {
            kernel,
            solar_1pn: true,
        };
        let handle = runner::start(ias15(config), scene.state.clone(), model).expect("démarrage");
        handle.set_target_tdb_s(year(&scene, 200.0)).expect("cible");
        wait_until(&handle, |h| h.stats().steps >= 400);
        let end = handle.stop().expect("arrêt");
        assert!(end.steps >= 400);
        let reference = free_after(&scene.state, model, config, end.steps);
        assert_eq!(
            state_hash(&end.state),
            state_hash(&reference.state()),
            "{kernel:?}, {threads} fil(s), {} pas",
            end.steps
        );
    }
}

#[test]
fn runner_samples_equal_the_dense_output_of_a_free_integrator() {
    let scene = r1_scene();
    let n = scene.state.bodies.len();
    let handle = runner::start(
        ias15(Ias15Config::default()),
        scene.state.clone(),
        forces(true),
    )
    .expect("démarrage");
    let horizon = year(&scene, 1.0);
    handle.set_target_tdb_s(horizon).expect("cible");
    wait_until(&handle, |h| h.stats().t_sim_tdb_s >= horizon);
    let mut free = started(&scene.state, true);
    let mut out = vec![[0.0; 3]; n];
    for k in 0..=20 {
        let t = scene.epoch_tdb_s + (horizon - scene.epoch_tdb_s) * f64::from(k) / 20.0;
        let sample = handle.sample_into(t, &mut out).expect("échantillon");
        assert!(!sample.clamped, "t = {t}");
        if k == 0 {
            continue; // l'époque est servie telle quelle, sans pas à évaluer
        }
        let (expected, _) = dense_at(&mut free, t, n);
        for (body, (a, b)) in out.iter().zip(&expected).enumerate() {
            assert_eq!(
                a.map(f64::to_bits),
                b.map(f64::to_bits),
                "corps {body}, k = {k}"
            );
        }
    }
    assert_eq!(handle.stats().clamp_count, 0);
}

#[test]
fn runner_clamps_requests_beyond_the_production_and_counts_them() {
    let scene = r1_scene();
    let n = scene.state.bodies.len();
    let handle = runner::start(
        ias15(Ias15Config::default()),
        scene.state.clone(),
        forces(true),
    )
    .expect("démarrage");
    handle.set_target_tdb_s(year(&scene, 0.05)).expect("cible");
    wait_until(&handle, |h| h.stats().steps >= 5);
    let mut out = vec![[0.0; 3]; n];
    let far = year(&scene, 50.0);
    let sample = handle.sample_into(far, &mut out).expect("futur");
    assert!(sample.clamped);
    assert!(out.iter().flatten().all(|v| v.is_finite()));
    handle.sample_into(far, &mut out).expect("futur");
    let before_epoch = handle
        .sample_into(scene.epoch_tdb_s - 1.0e6, &mut out)
        .expect("avant l'époque");
    assert!(before_epoch.clamped);
    assert!(handle.stats().clamp_count >= 3);
}

#[test]
fn runner_production_stops_at_the_target_and_resumes_when_it_moves() {
    let scene = r1_scene();
    let handle = runner::start(
        ias15(Ias15Config::default()),
        scene.state.clone(),
        forces(true),
    )
    .expect("démarrage");
    let first = year(&scene, 0.5);
    handle.set_target_tdb_s(first).expect("cible");
    wait_until(&handle, |h| h.stats().t_sim_tdb_s >= first);
    std::thread::sleep(Duration::from_millis(100));
    let stopped = handle.stats();
    // Un seul pas d'avance au plus sur la cible (les pas ne sont jamais coupés), puis plus rien.
    assert!(
        stopped.t_sim_tdb_s < first + 0.05 * JULIAN_YEAR_S,
        "le fil s'emballe : {stopped:?}"
    );
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(handle.stats().steps, stopped.steps, "production au repos");
    handle.set_target_tdb_s(year(&scene, 1.0)).expect("cible");
    wait_until(&handle, |h| h.stats().steps > stopped.steps);
    handle.stop().expect("arrêt");
}

#[test]
fn runner_rejects_an_invalid_target_and_a_wrong_output_size() {
    let handle = runner::start(ias15(Ias15Config::default()), mini_state(), forces(true))
        .expect("démarrage");
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(handle.set_target_tdb_s(bad).is_err(), "{bad}");
    }
    assert!(handle.sample_into(1000.0, &mut [[0.0; 3]; 3]).is_err());
    handle.stop().expect("arrêt");
}

#[test]
fn runner_serves_the_epoch_and_clamps_the_future() {
    let handle = runner::start(ias15(Ias15Config::default()), mini_state(), forces(true))
        .expect("démarrage");
    let mut p = [[0.0; 3]; 2];
    handle.sample_into(1000.0, &mut p).expect("époque");
    assert_eq!(p[1], [1.495978707e11, 0.0, 0.0]);
    let far = handle.sample_into(1.0e12, &mut p).expect("futur");
    assert!(far.clamped);
    assert!(handle.stats().clamp_count >= 1);
}

fn wait_steps(handle: &Handle, n: u64) {
    wait_until(handle, |h| h.stats().steps >= n);
}

#[test]
fn runner_frozen_time_makes_exactly_one_first_step() {
    // Cible par défaut = époque (temps figé) : le premier pas est inconditionnel (état « prêt »), puis plus rien.
    let handle = runner::start(ias15(Ias15Config::default()), mini_state(), forces(true))
        .expect("démarrage");
    wait_steps(&handle, 1);
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(handle.stats().steps, 1);
    assert_eq!(handle.stop().expect("arrêt").steps, 1);
}

#[test]
fn runner_tiny_target_offset_still_makes_the_first_step_unconditionally() {
    // Cible = époque + 1e-30 s : arrondie à l'époque ; sans premier pas inconditionnel rien n'est jamais produit.
    let handle = runner::start(ias15(Ias15Config::default()), mini_state(), forces(true))
        .expect("démarrage");
    handle.set_target_tdb_s(1000.0 + 1e-30).expect("cible");
    wait_steps(&handle, 1);
    assert!(handle.stats().t_sim_tdb_s > 1000.0);
    handle.stop().expect("arrêt");
}

#[test]
fn runner_refuses_a_nan_step_and_publishes_nothing() {
    let mut state = mini_state();
    state.bodies[1].position_m = [0.0; 3]; // Terre sur le Soleil : accélération 0/0
    let handle =
        runner::start(ias15(Ias15Config::default()), state, forces(true)).expect("démarrage");
    handle.set_target_tdb_s(1.0e9).expect("cible");
    wait_until(&handle, Handle::is_finished);
    assert_eq!(handle.stats().steps, 0);
    let mut p = [[0.0; 3]; 2];
    handle.sample_into(1000.0, &mut p).expect("époque");
    assert!(p.iter().flatten().all(|v| v.is_finite()));
    assert!(handle.stop().is_err());
}

#[test]
fn runner_clock_driven_state_equals_a_free_run_for_the_same_number_of_steps() {
    // CA-15 à la lettre : runner piloté par l'horloge (1 an/s, `clock_target_tdb_s`) PENDANT 6 s, puis comparé à une
    // intégration libre en pas naturels jusqu'au même nombre de pas : hachage d'état identique bit à bit.
    let scene = r1_scene();
    let started_at = Instant::now();
    let handle = runner::start(
        ias15(Ias15Config::default()),
        scene.state.clone(),
        forces(true),
    )
    .expect("démarrage");
    while started_at.elapsed() < Duration::from_secs(6) {
        let target = clock_target_tdb_s(
            scene.epoch_tdb_s,
            JULIAN_YEAR_S,
            started_at.elapsed().as_secs_f64(),
        );
        handle.set_target_tdb_s(target).expect("cible");
        std::thread::sleep(Duration::from_millis(5));
    }
    let end = handle.stop().expect("arrêt");
    assert!(end.steps > 1000, "{} pas", end.steps);
    // Le fil ne dépasse jamais l'horloge de plus que l'avance (+ un pas) : environ 6 ans, pas davantage.
    let years = (end.state.t_tdb_s - scene.epoch_tdb_s) / JULIAN_YEAR_S;
    assert!(years > 3.0 && years < 6.0 + LEAD_S + 0.1, "{years} ans");
    let free = free_after(
        &scene.state,
        forces(true),
        Ias15Config::default(),
        end.steps,
    );
    assert_eq!(
        state_hash(&end.state),
        state_hash(&free.state()),
        "{} pas",
        end.steps
    );
}

#[test]
fn runner_dropping_the_handle_stops_the_thread() {
    let handle = runner::start(
        ias15(Ias15Config::default()),
        r1_scene().state,
        forces(true),
    )
    .expect("démarrage");
    drop(handle); // ne doit ni bloquer ni laisser de fil
}

#[test]
fn runner_float_environment_is_checked_at_thread_start() {
    // D6 : le démarrage réussit seulement si FTZ et DAZ valent 0 sur le fil physique et sur le pool de forces.
    let config = Ias15Config {
        threads: 2,
        ..Ias15Config::default()
    };
    let model = ForceModel {
        kernel: ForceKernel::PerTarget,
        solar_1pn: true,
    };
    let handle = runner::start(ias15(config), r1_scene().state, model).expect("D6 respecté");
    handle.stop().expect("arrêt");
    assert!(pandora_sim::fp_env::check().is_ok());
}

#[test]
fn runner_rejects_an_inconsistent_configuration_at_start() {
    // Plusieurs fils avec le noyau par paires : refusé (le noyau par paires est séquentiel).
    let config = Ias15Config {
        threads: 4,
        ..Ias15Config::default()
    };
    assert!(runner::start(ias15(config), r1_scene().state, forces(true)).is_err());
}
