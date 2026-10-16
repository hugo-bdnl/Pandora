//! CA-14 : parallélisme déterministe du noyau `per-target` (D4).
//!
//! L'état final doit être bit-identique pour 1, 2, 3 et 6 fils, et identique à celui du noyau `pairwise`
//! (l'ordre de sommation par corps est le même). L'accélération (6 fils / 1 fil >= 3 sur `bench`, release) est
//! mesurée par le test `ca14_speedup_*`, ignoré par défaut car dépendant de la charge de la machine :
//! `cargo nextest run -p pandora-sim --release --run-ignored only ca14_speedup`.

mod common;

use std::time::Instant;

use common::*;
use pandora_sim::{ForceKernel, Ias15, Ias15Config, Scene, state_hash, to_hex};

fn run(scene: &Scene, kernel: ForceKernel, threads: usize, years: f64) -> (String, u64, f64) {
    let config = Ias15Config {
        kernel,
        threads,
        ..Ias15Config::default()
    };
    let mut it = Ias15::new(config).expect("configuration");
    it.reset(&scene.initial_state()).expect("reset");
    let start = Instant::now();
    it.advance_past(year(scene, years)).expect("avance");
    let wall = start.elapsed().as_secs_f64();
    let state = it.state().expect("état");
    (
        to_hex(state_hash(&state)),
        it.accepted_step_count().expect("pas"),
        wall,
    )
}

fn bench_scene() -> Scene {
    pandora_sim::load_scene(&shared("data/scenes/bench-massive.json")).expect("bench-massive.json")
}

#[test]
fn ca14_state_is_bit_identical_for_1_2_3_6_threads_on_bench() {
    let scene = bench_scene();
    let (reference, steps, _) = run(&scene, ForceKernel::Pairwise, 1, 1.0);
    for threads in [1, 2, 3, 6] {
        let (hash, n, _) = run(&scene, ForceKernel::PerTarget, threads, 1.0);
        println!(
            "CA-14 bench 1 an, per-target, {threads} fil(s) : {} ({n} pas)",
            &hash[..16]
        );
        assert_eq!(hash, reference, "{threads} fil(s) contre pairwise");
        assert_eq!(n, steps);
    }
}

#[test]
fn ca14_state_is_bit_identical_for_1_2_3_6_threads_on_r1_10_years() {
    let scene = r1_scene();
    let (reference, _, _) = run(&scene, ForceKernel::Pairwise, 1, 10.0);
    for threads in [1, 2, 3, 6] {
        let (hash, _, _) = run(&scene, ForceKernel::PerTarget, threads, 10.0);
        assert_eq!(hash, reference, "r1, {threads} fil(s)");
    }
}

#[test]
fn ca14_more_threads_than_bodies_and_invalid_configurations() {
    let scene = r1_scene();
    let (reference, _, _) = run(&scene, ForceKernel::Pairwise, 1, 1.0);
    let (hash, _, _) = run(&scene, ForceKernel::PerTarget, 20, 1.0);
    assert_eq!(hash, reference, "20 fils pour 14 corps");
    let bad = |kernel, threads| {
        Ias15::new(Ias15Config {
            kernel,
            threads,
            ..Ias15Config::default()
        })
    };
    assert!(
        bad(ForceKernel::Pairwise, 2).is_err(),
        "pairwise est séquentiel"
    );
    assert!(bad(ForceKernel::PerTarget, 0).is_err(), "0 fil");
}

#[test]
fn ca14_snapshot_restore_is_bit_identical_across_pools() {
    let scene = r1_scene();
    let config = |threads| Ias15Config {
        kernel: ForceKernel::PerTarget,
        threads,
        ..Ias15Config::default()
    };
    let mut a = Ias15::new(config(3)).expect("a");
    a.reset(&scene.initial_state()).expect("reset");
    a.advance_past(year(&scene, 1.0)).expect("avance");
    let snapshot = a.snapshot().expect("snapshot");
    let mut b = Ias15::new(config(2)).expect("b");
    b.restore(&snapshot);
    a.advance_past(year(&scene, 3.0)).expect("a");
    b.advance_past(year(&scene, 3.0)).expect("b");
    assert_eq!(
        state_hash(&a.state().expect("a")),
        state_hash(&b.state().expect("b"))
    );
}

#[test]
#[ignore = "mesure de performance : dépend de la charge de la machine, à lancer en release"]
fn ca14_speedup_with_6_threads_is_at_least_3_on_bench() {
    let scene = bench_scene();
    let years = 2.0;
    let (h1, _, t1) = run(&scene, ForceKernel::PerTarget, 1, years);
    let mut table = vec![(1, t1)];
    for threads in [2, 3, 6] {
        let (h, _, t) = run(&scene, ForceKernel::PerTarget, threads, years);
        assert_eq!(h, h1);
        table.push((threads, t));
    }
    for (threads, t) in &table {
        println!(
            "CA-14 bench {years} ans per-target {threads} fil(s) : {t:.3} s, accélération {:.2}",
            t1 / t
        );
    }
    let speedup6 = t1 / table[3].1;
    assert!(speedup6 >= 3.0, "accélération à 6 fils : {speedup6:.2} < 3");
}
