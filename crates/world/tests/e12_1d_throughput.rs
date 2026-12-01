//! Lot 1d d'E1.2 : débit ENF-05 (>= 1 an/s avec 10^4 masses-tests, un fil) du monde du produit (26 corps) à sous-systèmes,
//! comparé au bloc unique de 26 corps (0,57 an/s mesuré au lot 1a-1c ; prototype B0 : 1,205 an/s à un fil, D120).
//!
//! Banc `#[ignore]` (profil release, rondes alternées bloc / sous-systèmes sur la même machine, même charge) :
//! `cargo nextest run -p pandora-world --release --locked --run-ignored ignored-only -E 'test(e12_1d_throughput)' --no-capture`
//! Mesure seulement : le seuil ENF-05 est rapporté, pas affirmé (procédure D102 : aucun contournement si non atteint).

mod e12_1d_common;

use std::time::Instant;

use e12_1d_common::region::{concrete_region, product_region_build};
use e12_1d_common::{T0_TDB_S, product_world};
use pandora_sim::constants::DAY_S;
use pandora_sim::{Ias15, Integrator};
use pandora_world::region::RegionPropagator;

const YEAR_S: f64 = 365.25 * DAY_S;
const CHUNK_S: f64 = 0.25 * YEAR_S;
const ROUNDS: usize = 3;

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

fn bench(threads: usize) {
    let mut block = product_world(false, true, threads);
    let mut subs = product_world(true, true, threads);
    let (mut t_block, mut t_subs) = (T0_TDB_S, T0_TDB_S);
    let (mut rates_block, mut rates_subs) = (Vec::new(), Vec::new());
    for round in 0..ROUNDS {
        // Alternance : l'ordre change à chaque ronde pour que la dérive de la machine ne favorise personne.
        let order: [bool; 2] = if round % 2 == 0 {
            [false, true]
        } else {
            [true, false]
        };
        for with_systems in order {
            let (world, t) = if with_systems {
                (&mut subs, &mut t_subs)
            } else {
                (&mut block, &mut t_block)
            };
            *t += CHUNK_S;
            let start = Instant::now();
            world.advance_to(*t).expect("avance");
            let rate = (CHUNK_S / YEAR_S) / start.elapsed().as_secs_f64();
            if with_systems {
                rates_subs.push(rate);
            } else {
                rates_block.push(rate);
            }
        }
    }
    println!(
        "THROUGHPUT threads={threads} bloc={:.3} an/s (rondes {rates_block:.3?}) sous-systèmes={:.3} an/s (rondes {rates_subs:.3?})",
        median(rates_block.clone()),
        median(rates_subs.clone()),
    );
}

#[test]
#[ignore = "banc de débit : profil release, voir le doc du fichier"]
fn e12_1d_throughput_one_thread() {
    bench(1);
}

#[test]
#[ignore = "banc de débit : profil release, voir le doc du fichier"]
fn e12_1d_throughput_six_threads() {
    bench(6);
}

/// Médiane, en ns, du coût d'un appel de `clone_once` (lots de `BATCH` appels, `BATCHES` lots, le résultat est consommé).
fn clone_ns(mut clone_once: impl FnMut() -> usize) -> f64 {
    const BATCH: usize = 2_000;
    const BATCHES: usize = 15;
    let mut sink = 0_usize;
    let mut samples = Vec::new();
    for _ in 0..BATCHES {
        let start = Instant::now();
        for _ in 0..BATCH {
            sink = sink.wrapping_add(clone_once());
        }
        samples.push(start.elapsed().as_secs_f64() * 1e9 / BATCH as f64);
    }
    std::hint::black_box(sink);
    median(samples)
}

/// Mesure SÉPARÉE du coût du clonage de l'état de l'intégrateur (`Core::clone()`, contenu d'un instantané de reprise, un par pas du
/// global et un par pas de chaque sous-système) : nanosecondes par instantané, pas par an, et part du temps d'une année de la région
/// sans masse-test. Pas de mesure officielle d'ENF-05 : sa campagne est refaite sur une machine au repos.
#[test]
#[ignore = "banc de débit : profil release, voir le doc du fichier"]
fn e12_1d_core_clone_cost_per_step() {
    let build = product_region_build();
    let mut region = concrete_region(&build);
    let start = Instant::now();
    region.advance_to(T0_TDB_S + YEAR_S).expect("une année");
    let year_s = start.elapsed().as_secs_f64();
    let global_steps = region.massive().accepted_step_count();
    let global_ns = clone_ns(|| {
        let snapshot = Ias15::snapshot(region.massive());
        std::hint::black_box(&snapshot);
        1
    });
    let mut clone_total_s = global_steps as f64 * global_ns * 1e-9;
    println!(
        "CORE-CLONE global : {} corps, {global_steps} pas par an, {global_ns:.0} ns par instantané ({:.4} s par an)",
        region.massive().state().bodies.len(),
        global_steps as f64 * global_ns * 1e-9
    );
    for sys in region.subsystem_integrators() {
        let steps = sys.accepted_step_count();
        let ns = clone_ns(|| {
            let snapshot = sys.snapshot();
            std::hint::black_box(&snapshot);
            1
        });
        clone_total_s += steps as f64 * ns * 1e-9;
        println!(
            "CORE-CLONE sous-système de {} membres : {steps} pas par an, {ns:.0} ns par instantané ({:.4} s par an)",
            sys.members(),
            steps as f64 * ns * 1e-9
        );
    }
    println!(
        "CORE-CLONE total : {clone_total_s:.3} s de clonage sur {year_s:.3} s pour une année de région sans masse-test, soit {:.1} % (an/s de la région : {:.3})",
        100.0 * clone_total_s / year_s,
        1.0 / year_s
    );
}
