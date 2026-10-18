//! `sim::runner` : fil physique, anneau de polynômes, bornage d'horloge (spec 002 F10) et CA-15 côté runner.
//! Tous les tests contiennent « runner » dans leur nom (le harnais les retrouve ainsi).
//!
//! Attentes sur l'horloge murale : bornées par des délais généreux (20 s) ; aucune assertion ne dépend d'une
//! cadence précise, seulement de l'ordre des événements.

mod common;

use std::time::{Duration, Instant};

use common::*;
use pandora_sim::runner::{self, Handle, LEAD_S};
use pandora_sim::{ForceKernel, Ias15, Ias15Config, Scene, state_hash};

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

fn reference_after(scene: &Scene, config: Ias15Config, steps: u64) -> Ias15 {
    let mut it = Ias15::new(config).expect("configuration");
    it.reset(&scene.initial_state()).expect("reset");
    for _ in 0..steps {
        it.step().expect("pas");
    }
    it
}

#[test]
fn runner_final_state_is_bit_identical_to_a_free_integrator_after_the_same_steps() {
    let scene = r1_scene();
    for (kernel, threads) in [(ForceKernel::Pairwise, 1), (ForceKernel::PerTarget, 3)] {
        let config = Ias15Config {
            kernel,
            threads,
            ..Ias15Config::default()
        };
        let handle = runner::start(scene.clone(), config, 200.0).expect("démarrage");
        wait_until(&handle, |h| h.stats().steps >= 400);
        let end = handle.stop().expect("arrêt");
        assert!(end.steps >= 400);
        let reference = reference_after(&scene, config, end.steps);
        assert_eq!(
            state_hash(&end.state),
            state_hash(&reference.state().expect("état")),
            "{kernel:?}, {threads} fil(s), {} pas",
            end.steps
        );
    }
}

#[test]
fn runner_samples_equal_the_dense_output_of_a_free_integrator() {
    let scene = r1_scene();
    let n = scene.bodies.len();
    let handle = runner::start(scene.clone(), Ias15Config::default(), 4.0).expect("démarrage");
    let horizon = year(&scene, 1.0);
    wait_until(&handle, |h| h.stats().t_sim >= horizon);
    let mut free = started(&scene.initial_state(), true);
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
    let n = scene.bodies.len();
    let handle = runner::start(scene.clone(), Ias15Config::default(), 0.5).expect("démarrage");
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
fn runner_production_is_paced_by_the_warp_and_reports_a_busy_ratio() {
    let scene = r1_scene();
    let warp = 1.0; // an simulé par seconde murale
    let started_at = Instant::now();
    let handle = runner::start(scene.clone(), Ias15Config::default(), warp).expect("démarrage");
    std::thread::sleep(Duration::from_millis(600));
    let stats = handle.stats();
    let elapsed = started_at.elapsed().as_secs_f64();
    let produced_years = (stats.t_sim - scene.epoch_tdb_s) / pandora_sim::constants::JULIAN_YEAR_S;
    // Au plus l'horloge + l'avance (+ un pas, négligeable devant 0,05 an).
    assert!(
        produced_years <= warp * (elapsed + LEAD_S) + 0.05,
        "le fil s'emballe : {produced_years} ans en {elapsed} s"
    );
    assert!(stats.steps > 0, "le fil doit produire");
    assert!(
        (0.0..=1.0).contains(&stats.busy_ratio),
        "{}",
        stats.busy_ratio
    );
    handle.stop().expect("arrêt");
}

#[test]
fn runner_clock_driven_state_equals_run_until_the_same_step() {
    // CA-15 à la lettre : runner piloté par l'horloge à 1 an/s PENDANT 10 s, puis comparé à une intégration libre
    // en pas naturels (celle de `run`) jusqu'au même nombre de pas : hachage d'état identique bit à bit.
    let scene = r1_scene();
    let started_at = Instant::now();
    let handle = runner::start(scene.clone(), Ias15Config::default(), 1.0).expect("démarrage");
    std::thread::sleep(Duration::from_secs(10) - started_at.elapsed());
    let stats = handle.stats();
    let end = handle.stop().expect("arrêt");
    assert!(started_at.elapsed() >= Duration::from_secs(10));
    assert!(
        end.steps >= stats.steps && end.steps > 1000,
        "{} pas",
        end.steps
    );
    // Le fil ne dépasse jamais l'horloge de plus que l'avance (+ un pas) : environ 10 ans, pas davantage.
    let years = (end.state.t_tdb_s - scene.epoch_tdb_s) / pandora_sim::constants::JULIAN_YEAR_S;
    assert!(years > 5.0 && years < 10.0 + LEAD_S + 0.1, "{years} ans");
    let free = reference_after(&scene, Ias15Config::default(), end.steps);
    assert_eq!(
        state_hash(&end.state),
        state_hash(&free.state().expect("état")),
        "{} pas",
        end.steps
    );
}

#[test]
fn runner_dropping_the_handle_stops_the_thread() {
    let handle = runner::start(r1_scene(), Ias15Config::default(), 1.0).expect("démarrage");
    drop(handle); // ne doit ni bloquer ni laisser de fil
}

#[test]
fn runner_float_environment_is_checked_at_thread_start() {
    // D6 : le démarrage réussit seulement si FTZ et DAZ valent 0 sur le fil physique et sur le pool de forces.
    let config = Ias15Config {
        kernel: ForceKernel::PerTarget,
        threads: 2,
        ..Ias15Config::default()
    };
    let handle = runner::start(r1_scene(), config, 1.0).expect("D6 respecté");
    handle.stop().expect("arrêt");
    assert!(pandora_sim::fp_env::check().is_ok());
}

#[test]
fn runner_rejects_an_inconsistent_configuration_at_start() {
    let bad = Ias15Config {
        kernel: ForceKernel::Pairwise,
        threads: 4,
        ..Ias15Config::default()
    };
    assert!(runner::start(r1_scene(), bad, 1.0).is_err());
}
