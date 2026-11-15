//! Parallélisme déterministe du noyau `per-target` (D4 ; base de CA-23 côté `sim`).
//!
//! L'état final doit être bit-identique pour 1, 2, 3 et 6 fils, et identique à celui du noyau `pairwise`
//! (l'ordre de sommation par corps est le même). L'accélération (6 fils / 1 fil >= 3 sur `bench`, release) est
//! mesurée par le test `ca23_speedup_*`, ignoré par défaut car dépendant de la charge de la machine :
//! `cargo nextest run -p pandora-sim --release --run-ignored only ca23_speedup`.

mod common;

use std::time::Instant;

use common::*;
use pandora_sim::{ForceKernel, ForceModel, Ias15, Ias15Config, Integrator};

/// (hachage D7, pas, durée murale) après `years` années par pas naturels.
fn run(scene: &Scene, kernel: ForceKernel, threads: usize, years: f64) -> (String, u64, f64) {
    let mut it = Ias15::new(Ias15Config {
        threads,
        ..Ias15Config::default()
    })
    .expect("configuration");
    it.reset(
        &scene.state,
        ForceModel {
            kernel,
            solar_1pn: true,
        },
    )
    .expect("reset");
    let start = Instant::now();
    it.advance_past(year(scene, years)).expect("avance");
    let wall = start.elapsed().as_secs_f64();
    (hash_hex(&it.state()), it.accepted_step_count(), wall)
}

#[test]
fn state_is_bit_identical_for_1_2_3_6_threads_on_bench() {
    let scene = bench_scene();
    let (reference, steps, _) = run(&scene, ForceKernel::Pairwise, 1, 1.0);
    for threads in [1, 2, 3, 6] {
        let (hash, n, _) = run(&scene, ForceKernel::PerTarget, threads, 1.0);
        println!(
            "D4 bench 1 an, per-target, {threads} fil(s) : {} ({n} pas)",
            &hash[..16]
        );
        assert_eq!(hash, reference, "{threads} fil(s) contre pairwise");
        assert_eq!(n, steps);
    }
}

#[test]
fn state_is_bit_identical_for_1_2_3_6_threads_on_r1_10_years() {
    let scene = r1_scene();
    let (reference, _, _) = run(&scene, ForceKernel::Pairwise, 1, 10.0);
    for threads in [1, 2, 3, 6] {
        let (hash, _, _) = run(&scene, ForceKernel::PerTarget, threads, 10.0);
        assert_eq!(hash, reference, "r1, {threads} fil(s)");
    }
}

#[test]
fn more_threads_than_bodies_and_invalid_configurations() {
    let scene = r1_scene();
    let (reference, _, _) = run(&scene, ForceKernel::Pairwise, 1, 1.0);
    let (hash, _, _) = run(&scene, ForceKernel::PerTarget, 20, 1.0);
    assert_eq!(hash, reference, "20 fils pour 14 corps");
    // 0 fil : refusé à la création.
    assert!(
        Ias15::new(Ias15Config {
            threads: 0,
            ..Ias15Config::default()
        })
        .is_err(),
        "0 fil"
    );
    // Plusieurs fils avec le noyau par paires (séquentiel) : refusé au `reset`, qui reçoit le noyau.
    let mut it = Ias15::new(Ias15Config {
        threads: 2,
        ..Ias15Config::default()
    })
    .expect("2 fils");
    let pairwise = ForceModel {
        kernel: ForceKernel::Pairwise,
        solar_1pn: true,
    };
    assert!(
        it.reset(&scene.state, pairwise).is_err(),
        "pairwise séquentiel"
    );
}

#[test]
fn snapshot_restore_is_bit_identical_across_pools() {
    let scene = r1_scene();
    let model = ForceModel {
        kernel: ForceKernel::PerTarget,
        solar_1pn: true,
    };
    let make = |threads| {
        Ias15::new(Ias15Config {
            threads,
            ..Ias15Config::default()
        })
        .expect("intégrateur")
    };
    let mut a = make(3);
    a.reset(&scene.state, model).expect("reset");
    a.advance_past(year(&scene, 1.0)).expect("avance");
    let snapshot = a.snapshot();
    let mut b = make(2);
    b.restore(&snapshot);
    a.advance_past(year(&scene, 3.0)).expect("a");
    b.advance_past(year(&scene, 3.0)).expect("b");
    assert_eq!(hash_hex(&a.state()), hash_hex(&b.state()));
}

#[test]
#[ignore = "mesure de performance : dépend de la charge de la machine, à lancer en release (CA-23 : bench, 10 ans) ; mesure au repos par qa via le harnais"]
fn ca23_speedup_with_6_threads_is_at_least_3_on_bench() {
    let scene = bench_scene();
    // CA-23 : scène `bench`, 10 ans.
    let years = 10.0;
    let (h1, _, t1) = run(&scene, ForceKernel::PerTarget, 1, years);
    let mut table = vec![(1, t1)];
    for threads in [2, 3, 6] {
        let (h, _, t) = run(&scene, ForceKernel::PerTarget, threads, years);
        assert_eq!(h, h1);
        table.push((threads, t));
    }
    for (threads, t) in &table {
        println!(
            "CA-23 bench {years} ans per-target {threads} fil(s) : {t:.3} s, accélération {:.2}",
            t1 / t
        );
    }
    let speedup6 = t1 / table[3].1;
    assert!(speedup6 >= 3.0, "accélération à 6 fils : {speedup6:.2} < 3");
}
