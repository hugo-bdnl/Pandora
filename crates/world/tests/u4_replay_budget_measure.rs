//! Mesure du coût d'une tentative de sous-pas de masse-test au rejeu d'un fichier (revue U4, budget unique), pour
//! calibrer `replay_substep_cost` de `crates/world/src/region/replay_budget.rs`. `#[ignore]` : mesure, pas contrôle.
//!
//! ```text
//! CARGO_BUILD_JOBS=4 cargo nextest run -p pandora-world --locked --run-ignored ignored-only \
//!   -E 'test(u4_replay_budget_measure)' --no-capture
//! ```
//!
//! Pour chaque nombre `N` de corps massifs et chaque régime (orbite autour du Soleil : tables de nœuds partagées ;
//! orbite de 560 s autour d'un corps léger : tables privées, le cas le plus cher par sous-pas), une région de `N` corps
//! et de `M` masses-tests valide un bloc de 32 j ; le temps des masses-tests est la différence avec la même région sans
//! masse-test, divisé par les tentatives (`stats().steps + stats().rejections`). L'unité de coût est 0,19 us (une
//! évaluation de paire, `replay_step_cost`).

use std::time::Instant;

use pandora_model::{DynamicsRole, ObjectId, StateVector};
use pandora_sim::constants::{AU_M, DEFAULT_EPS, GM_SUN_M3_PER_S2};
use pandora_sim::det_math::{cos, sin};
use pandora_sim::{ForceKernel, ForceModel, Ias15, Ias15Config};
use pandora_world::region::nbody::default_step_params;
use pandora_world::region::{NBodyRegion, RegionPropagator};
use pandora_world::world::{RegionBody, RegionBuild};

const UNIT_US: f64 = 0.19;

fn circular(gm: f64, a_m: f64, phase: f64) -> StateVector {
    let v = (gm / a_m).sqrt();
    StateVector {
        position_m: [a_m * cos(phase), a_m * sin(phase), 0.0],
        velocity_m_per_s: [-v * sin(phase), v * cos(phase), 0.0],
    }
}

fn body(id: u64, role: DynamicsRole, state: StateVector, gm: f64, radius_m: f64) -> RegionBody {
    RegionBody {
        id: ObjectId(id),
        role,
        state,
        gm_m3_per_s2: gm,
        radius_m,
    }
}

/// Soleil, `n - 1` corps légers espacés de 2 % (le premier, `host`, à 1 au), puis `m` masses-tests autour du Soleil
/// (`around_host` faux) ou du corps léger `host` à `orbit_m` de lui (vrai).
fn build(n: usize, m: usize, around_host: bool, host_gm: f64, orbit_m: f64) -> RegionBuild {
    let rest = StateVector {
        position_m: [0.0; 3],
        velocity_m_per_s: [0.0; 3],
    };
    let mut bodies = vec![body(
        0,
        DynamicsRole::Massive,
        rest,
        GM_SUN_M3_PER_S2,
        7.0e8,
    )];
    let (mut a_m, mut phase) = (AU_M, 0.0);
    let mut host = rest;
    for id in 1..n as u64 {
        let state = circular(GM_SUN_M3_PER_S2, a_m, phase);
        if id == 1 {
            host = state;
        }
        let gm = if id == 1 { host_gm } else { 1.0e9 };
        bodies.push(body(id, DynamicsRole::Massive, state, gm, 1.0e3));
        (a_m, phase) = (a_m * 1.02, phase + 2.399_963);
    }
    for k in 0..m {
        let ang = 0.7 * k as f64;
        let state = if around_host {
            let rel = circular(host_gm, orbit_m, ang);
            StateVector {
                position_m: std::array::from_fn(|i| host.position_m[i] + rel.position_m[i]),
                velocity_m_per_s: std::array::from_fn(|i| {
                    host.velocity_m_per_s[i] + rel.velocity_m_per_s[i]
                }),
            }
        } else {
            circular(GM_SUN_M3_PER_S2, (2.5 + 0.02 * k as f64) * AU_M, ang)
        };
        bodies.push(body(
            1_000 + k as u64,
            DynamicsRole::TestMass,
            state,
            0.0,
            0.0,
        ));
    }
    RegionBuild {
        non_gravity: Vec::new(),
        flat_planets: Default::default(),
        zonal: None,
        systems: None,
        t0_tdb_s: 0.0,
        grid_epoch_tdb_s: 0.0,
        primary: Some(ObjectId(0)),
        solar_1pn: true,
        test_mass_categories: Vec::new(),
        bodies,
    }
}

fn run(build: &RegionBuild) -> (f64, u64, u64) {
    let mut region = NBodyRegion::new(
        build,
        Ias15::new(Ias15Config::default()).unwrap(),
        ForceModel {
            kernel: ForceKernel::Pairwise,
            solar_1pn: true,
        },
        default_step_params(0.0, DEFAULT_EPS),
        1,
    )
    .unwrap();
    let start = Instant::now();
    region.advance_to(1.0).unwrap();
    let us = start.elapsed().as_secs_f64() * 1.0e6;
    let stats = region.propagator().stats();
    (us, stats.steps, stats.rejections)
}

#[test]
#[ignore = "mesure"]
fn u4_replay_budget_measure_substep_cost() {
    println!("regime;N;M;tentatives;us_par_tentative;unites_par_tentative;us_par_particule");
    let cases = [
        ("soleil", false, 0.0, 400_usize, [2_usize, 14, 60, 120]),
        ("hote-560s", true, 4.3e4, 4, [2, 14, 60, 120]),
    ];
    for (label, around_host, orbit_m, m, sizes) in cases {
        for n in sizes {
            let (empty_us, _, _) = run(&build(n, 0, around_host, 1.0e10, orbit_m));
            let (us, steps, rejections) = run(&build(n, m, around_host, 1.0e10, orbit_m));
            let attempts = (steps + rejections).max(1);
            let per = (us - empty_us) / attempts as f64;
            println!(
                "{label};{n};{m};{attempts};{per:.2};{:.1};{:.1}",
                per / UNIT_US,
                (us - empty_us) / m as f64
            );
        }
    }
}
