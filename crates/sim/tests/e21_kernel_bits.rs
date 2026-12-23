//! Lot 0 d'E2.1 (D150) : l'optimisation du noyau massif ne change pas un bit.
//!
//! Les empreintes `FROZEN` ont été relevées avec le code d'AVANT l'optimisation (commit 9cab62f), sur 26, 36 et 300 corps
//! (les premiers de la scène `bench`), 1PN solaire et J2 terrestre actifs, limiteur de rencontre du produit. Elles couvrent
//! l'instantané complet de l'intégrateur (positions, vitesses, résidus compensés, polynôme, coefficients du prédicteur,
//! compteurs de pas), pas seulement l'état. Elles ne se régénèrent pas pour faire passer une optimisation : une différence
//! est un changement de résultat (parties, rejeu et fichiers figés en dépendent).

mod common;

use std::sync::Arc;

use common::*;
use pandora_sim::codec::StateCodec;
use pandora_sim::constants::JULIAN_YEAR_S;
use pandora_sim::{
    ForceKernel, ForceModel, Ias15, Ias15Config, IauPole, Integrator, State, ZonalBody,
    ZonalBodySpec, ZonalField,
};
use sha2::{Digest, Sha256};

const EARTH: usize = 3;
const MOON: usize = 4;

/// (corps, durée en années, pas acceptés, SHA-256 de l'instantané encodé).
const FROZEN: [(usize, f64, u64, &str); 3] = [
    (
        26,
        5.0,
        1437,
        "29aa192ec57078e399306b8b019b484a4da96488fecd9c433181ae8fcb976bc0",
    ),
    (
        36,
        5.0,
        1437,
        "e9ea03544beba6bd29639bb75b5b55d9223d67010e524a48c244d5a16afe1f90",
    ),
    (
        300,
        0.5,
        148,
        "d8bc5bee97884920079a488dca13575100aa019f1c8b187ea60d45680c3617a8",
    ),
];

fn earth_j2() -> Arc<ZonalField> {
    let pole = IauPole::new([0.0; 3], [90.0, 0.0, 0.0], vec![], vec![], vec![]).expect("pôle");
    let body = ZonalBody::new(ZonalBodySpec {
        index: EARTH,
        mu_alone_m3_per_s2: 3.986004355070227e14,
        folded_gm_m3_per_s2: 0.0,
        r_ref_m: 6_378_136.6,
        j2: 1.08262539e-3,
        j4: -1.6e-6,
        members: vec![MOON],
        delta_j2: 1.0e-5,
        delta_j4: 0.0,
        pole,
    })
    .expect("corps aplati");
    Arc::new(ZonalField::new(vec![body]).expect("champ"))
}

/// Intégrateur du produit (limiteur, J2, 1PN) sur les `n` premiers corps de `bench`, noyau `Pairwise`.
fn run(n: usize, years: f64, force_threads: usize) -> (u64, String) {
    let scene = bench_scene();
    let initial = State {
        t_tdb_s: scene.state.t_tdb_s,
        bodies: scene.state.bodies[..n].to_vec(),
    };
    let mut it = Ias15::new(Ias15Config {
        encounter_limiter: true,
        ..Ias15Config::default()
    })
    .expect("configuration");
    it.set_force_threads(force_threads).expect("fils");
    it.set_zonal(Some(earth_j2())).expect("zonal");
    it.reset(
        &initial,
        ForceModel {
            kernel: ForceKernel::Pairwise,
            solar_1pn: true,
        },
    )
    .expect("reset");
    it.advance_past(initial.t_tdb_s + years * JULIAN_YEAR_S)
        .expect("avance");
    let mut bytes = Vec::new();
    it.snapshot().encode(&mut bytes);
    (
        it.accepted_step_count(),
        pandora_sim::to_hex(Sha256::digest(&bytes).into()),
    )
}

#[test]
fn massive_integration_is_bit_identical_to_the_code_before_e21_at_1_and_6_threads() {
    let mut failures = Vec::new();
    for (n, years, steps, hash) in FROZEN {
        for threads in [1, 6] {
            let (got_steps, got_hash) = run(n, years, threads);
            println!("E21 bits n={n} fils={threads} pas={got_steps} {got_hash}");
            if (got_steps, got_hash.as_str()) != (steps, hash) {
                failures.push(format!("n={n} fils={threads}"));
            }
        }
    }
    assert!(failures.is_empty(), "résultat changé : {failures:?}");
}

/// Durée par pas à 1, 6 et 12 fils demandés selon l'effectif (`--release`, joué seul). Pour situer le seuil et le
/// plafond, abaisser d'abord `forces::PARALLEL_MIN_BODIES` et relever `forces::MAX_FORCE_THREADS` : sinon 12 fils en
/// donnent 6, et sous le seuil toutes les colonnes prennent le chemin à un fil.
#[test]
#[ignore = "mesure de performance, profil release, joué seul"]
fn e21_parallel_threshold() {
    for (n, years) in [(36, 20.0), (48, 20.0), (64, 12.0), (100, 8.0), (300, 1.0)] {
        for threads in [1, 6, 12] {
            let start = std::time::Instant::now();
            let (steps, _) = run(n, years, threads);
            let us = start.elapsed().as_secs_f64() * 1e6 / steps as f64;
            println!("E21 seuil n={n} fils={threads} us_par_pas={us:.1} pas={steps}");
        }
    }
}
