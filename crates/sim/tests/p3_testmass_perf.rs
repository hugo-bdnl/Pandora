//! Lot P3 : coût des masses-tests à pas découplés (ENF-05 : >= 1 an simulé par seconde réelle ; ENF-03 : démarrage <= 5 s).
//!
//! Mesure INDICATIVE (pas la campagne Q3) : `#[ignore]`, à lancer avec
//! `cargo nextest run -p pandora-sim --locked --run-ignored only -E 'binary(p3_testmass_perf)' --no-capture`.
//! Elle écrit ses chiffres sur la sortie standard ; aucun seuil n'est affirmé (l'horloge ne doit pas faire échouer
//! la suite). Les nombres de sous-pas et d'évaluations, eux, sont déterministes et affirmés dans `p3_testmass_scheme`.

mod common;
mod p3_harness;

use std::time::Instant;

use common::{r1_scene, year};
use p3_harness::{Harness, Options, heliocentric_population};

fn population(n: usize) -> (Vec<[f64; 3]>, Vec<[f64; 3]>) {
    let scene = r1_scene();
    let sun = &scene.state.bodies[0];
    // Composition proche de la scène de référence : ceinture principale, Kuiper, croiseuses de Mars.
    let (belt, kuiper, crossers) = (n * 80 / 100, n * 15 / 100, n - n * 80 / 100 - n * 15 / 100);
    let mut out = (Vec::new(), Vec::new());
    for (x, v) in [
        heliocentric_population(sun, belt, 9001, (2.1, 3.3), 0.2, 10.0),
        heliocentric_population(sun, kuiper, 9002, (30.0, 50.0), 0.15, 20.0),
        heliocentric_population(sun, crossers, 9003, (1.9, 2.7), 0.45, 15.0),
    ] {
        out.0.extend(x);
        out.1.extend(v);
    }
    out
}

fn run(n: usize, shards: usize, years: f64) {
    let scene = r1_scene();
    let (xs, vs) = population(n);
    let mut h = Harness::new(
        &scene.state,
        &xs,
        &vs,
        &Options {
            shards,
            drop_ring: true,
            ..Options::default()
        },
    );
    // Chauffe : le premier bloc (départ des pas d'essai).
    h.advance(year(&scene, 0.1));
    let before = h.prop.stats();
    let start = Instant::now();
    h.advance(year(&scene, 0.1 + years));
    let wall = start.elapsed().as_secs_f64();
    let s = h.prop.stats();
    let steps = (s.steps - before.steps) as f64;
    let evals = (s.force_evals - before.force_evals) as f64;
    println!(
        "n = {n:>6}, k = {shards}: {:.3} s par an simulé ({:.2} ans/s), {:.2} sous-pas/an/masse-test, {:.1} évaluations/sous-pas, \
         {:.0} ns par évaluation (cumulé sur les fils), {:.2} µs par sous-pas",
        wall / years,
        years / wall,
        steps / years / n as f64,
        evals / steps,
        wall * shards as f64 * 1e9 / evals,
        wall * shards as f64 * 1e6 / steps
    );
}

#[test]
#[ignore = "mesure de performance indicative"]
fn cost_per_simulated_year() {
    for n in [18, 1000, 10_000] {
        run(n, 1, if n >= 10_000 { 1.0 } else { 2.0 });
    }
    for shards in [2, 4, 6] {
        run(10_000, shards, 1.0);
    }
}

#[test]
#[ignore = "mesure de performance indicative"]
fn cost_of_the_massive_side_and_of_the_start() {
    let scene = r1_scene();
    // Côté massif seul (14 corps, 1PN) : un an.
    let mut h = Harness::new(&scene.state, &[], &[], &Options::default());
    let start = Instant::now();
    h.advance(year(&scene, 1.0));
    let wall = start.elapsed().as_secs_f64();
    println!(
        "massif seul : {wall:.4} s par an simulé, {} pas par an, {:.1} µs par pas (anneau compris)",
        h.massive_steps,
        wall * 1e6 / h.massive_steps as f64
    );
    // Démarrage : 10^4 masses-tests propagées sur 183 j (pire écart à l'époque de départ, § 3.2).
    let (xs, vs) = population(10_000);
    let start = Instant::now();
    let mut h = Harness::new(
        &scene.state,
        &xs,
        &vs,
        &Options {
            shards: 6,
            ..Options::default()
        },
    );
    h.advance(year(&scene, 183.0 / 365.25));
    println!(
        "démarrage : 10 000 masses-tests propagées sur 183 j (k = 6) : {:.3} s",
        start.elapsed().as_secs_f64()
    );
}

/// Temps de chaque fragment du partage statique à k = 6 (plages contiguës de `n.div_ceil(6)` particules) : chaque
/// plage est propagée seule sur un fil (le résultat d'une particule ne dépend pas des autres), pendant un an après la
/// chauffe, moins le coût du côté massif seul (mesuré à vide). Le mur d'un bloc à k fils est le plus lent des
/// fragments : le rapport max / moyenne borne ce que le partage statique perd.
#[test]
#[ignore = "mesure de performance indicative"]
fn time_per_fragment_at_k6() {
    let (n, k, years) = (10_000_usize, 6_usize, 1.0);
    let scene = r1_scene();
    let (xs, vs) = population(n);
    let wall_of = |range: std::ops::Range<usize>| -> f64 {
        let mut h = Harness::new(
            &scene.state,
            &xs[range.clone()],
            &vs[range],
            &Options {
                shards: 1,
                drop_ring: true,
                ..Options::default()
            },
        );
        h.advance(year(&scene, 0.1));
        let start = Instant::now();
        h.advance(year(&scene, 0.1 + years));
        start.elapsed().as_secs_f64()
    };
    let massive_only = wall_of(0..0);
    let size = n.div_ceil(k);
    let mut times = Vec::new();
    for f in 0..n.div_ceil(size) {
        let range = f * size..((f + 1) * size).min(n);
        let count = range.len();
        let wall = wall_of(range);
        let net = wall - massive_only;
        println!(
            "fragment {f} ({count} particules) : {wall:.3} s par an simulé, dont {net:.3} s de masses-tests ({:.1} µs par particule)",
            net * 1e6 / count as f64
        );
        times.push(net);
    }
    let (max, sum) = times
        .iter()
        .fold((0.0_f64, 0.0_f64), |(m, s), t| (m.max(*t), s + t));
    let mean = sum / times.len() as f64;
    println!(
        "côté massif seul : {massive_only:.3} s par an ; fragments : max {max:.3} s, moyenne {mean:.3} s, max/moyenne {:.2} ; \
         mur attendu à k = {k} : {:.3} s par an simulé ({:.2} ans/s), accélération idéale {:.2}x contre {:.2}x par le plus lent",
        max / mean,
        massive_only + max,
        1.0 / (massive_only + max),
        (massive_only + sum) / (massive_only + mean),
        (massive_only + sum) / (massive_only + max),
    );
}
