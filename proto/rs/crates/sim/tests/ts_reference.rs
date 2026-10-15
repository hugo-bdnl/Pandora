//! CA-11 : fidélité du portage contre la référence TS (`proto/shared/reference/ts/`), TOL-20, et CA-12 (coût).
//!
//! `r1`, 1PN, noyau `pairwise`, 1 fil, ε = 1e-9. La référence échantillonne chaque année julienne par SORTIE DENSE du
//! pas naturel qui contient l'instant (la suite de pas n'est jamais coupée) ; ce test fait de même.
//! Seuils : TOL-20 = 1 m à + 1 an, 1 km à + 100 ans ; alerte (non éliminatoire) si > 1 m à + 100 ans.
//! CA-12 : pas par an et itérations moyennes à ± 5 % du TS.

mod common;

use common::*;
use pandora_sim::{State, state_hash, to_hex};
use serde_json::Value;

const TOL_20_PLUS_1Y_M: f64 = 1.0;
const TOL_20_PLUS_100Y_M: f64 = 1_000.0;
const CA_12_RELATIVE_BAND: f64 = 0.05;

fn vec3(v: &Value) -> [f64; 3] {
    let a = v.as_array().expect("tableau");
    [
        a[0].as_f64().expect("f64"),
        a[1].as_f64().expect("f64"),
        a[2].as_f64().expect("f64"),
    ]
}

struct Run {
    max_err_by_year: Vec<Vec<f64>>,
    steps_by_year: Vec<u64>,
    sha_equal_by_year: Vec<bool>,
    steps: u64,
    mean_iterations: f64,
    rejections: u64,
}

fn run_against(scene_rel: &str, scene: &pandora_sim::Scene, years: usize) -> (Run, Value) {
    let reference = json(scene_rel);
    let samples = reference["samples"].as_array().expect("samples");
    assert_eq!(samples.len(), years + 1);
    let n = scene.bodies.len();
    let mut it = started(&scene.initial_state(), true);
    let mut run = Run {
        max_err_by_year: vec![vec![0.0; n]],
        steps_by_year: vec![0],
        sha_equal_by_year: vec![true],
        steps: 0,
        mean_iterations: 0.0,
        rejections: 0,
    };
    // k = 0 : l'état initial est la scène elle-même ; son hachage D7 doit être celui de la référence.
    let sha0 = to_hex(state_hash(&scene.initial_state()));
    assert_eq!(
        sha0,
        samples[0]["stateSha256"].as_str().expect("sha"),
        "hachage D7 de l'état initial"
    );
    for (k, sample) in samples.iter().enumerate().skip(1) {
        let t = year(scene, k as f64);
        let (pos, vel) = dense_at(&mut it, t, n);
        assert_eq!(
            sample["tTdbS"].as_f64().expect("t"),
            t,
            "instant de l'échantillon {k}"
        );
        let mut state: State = it.state().expect("état");
        state.t_tdb_s = t;
        for (i, b) in state.bodies.iter_mut().enumerate() {
            b.position_m = pos[i];
            b.velocity_m_per_s = vel[i];
        }
        let errs: Vec<f64> = sample["bodies"]
            .as_array()
            .expect("corps")
            .iter()
            .enumerate()
            .map(|(i, rb)| dist(pos[i], vec3(&rb["positionM"])))
            .collect();
        run.max_err_by_year.push(errs);
        run.steps_by_year
            .push(it.accepted_step_count().expect("pas"));
        run.sha_equal_by_year
            .push(to_hex(state_hash(&state)) == sample["stateSha256"].as_str().expect("sha"));
        assert_eq!(
            sample["stepsSoFar"].as_u64().expect("pas"),
            run.steps_by_year[k],
            "pas cumulés à l'année {k} (référence TS contre Rust)"
        );
    }
    run.steps = it.accepted_step_count().expect("pas");
    run.mean_iterations = it.iteration_count().expect("it") as f64 / run.steps as f64;
    run.rejections = it.rejection_count().expect("rej");
    (run, reference)
}

fn report(label: &str, scene: &pandora_sim::Scene, run: &Run, years: &[usize]) {
    println!("--- {label} : écart de position au TS (m), par corps");
    print!("{:<22}", "corps");
    for y in years {
        print!("{:>14}", format!("+{y} an(s)"));
    }
    println!();
    for (i, b) in scene.bodies.iter().enumerate().take(20) {
        print!("{:<22}", b.id);
        for &y in years {
            print!("{:>14.6e}", run.max_err_by_year[y][i]);
        }
        println!();
    }
    println!(
        "hachages D7 identiques au TS à {}/{} échantillons",
        run.sha_equal_by_year.iter().filter(|b| **b).count(),
        run.sha_equal_by_year.len()
    );
}

#[test]
fn r1_100y_matches_the_ts_reference_within_tol_20() {
    let scene = r1_scene();
    let (run, reference) = run_against("reference/ts/r1-100y.json", &scene, 100);
    report("r1, 100 ans", &scene, &run, &[1, 10, 100]);
    let max_at = |y: usize| run.max_err_by_year[y].iter().cloned().fold(0.0, f64::max);
    println!(
        "max sur les corps : +1 an {:.3e} m (TOL-20 {TOL_20_PLUS_1Y_M} m), +10 ans {:.3e} m, +100 ans {:.3e} m (TOL-20 {TOL_20_PLUS_100Y_M} m ; alerte si > 1 m)",
        max_at(1),
        max_at(10),
        max_at(100)
    );
    // CA-12 : pas par an et itérations moyennes.
    let ts_steps = reference["stepCount"].as_u64().expect("stepCount");
    let ts_iter = reference["meanIterations"]
        .as_f64()
        .expect("meanIterations");
    println!(
        "pas : Rust {} contre TS {ts_steps} ; itérations moyennes : Rust {:.4} contre TS {ts_iter:.4} ; rejets Rust {}",
        run.steps, run.mean_iterations, run.rejections
    );
    for y in 1..=100 {
        assert!(
            run.max_err_by_year[y].iter().all(|e| e.is_finite()),
            "écart non fini à l'année {y}"
        );
    }
    for (y, tol) in [(1, TOL_20_PLUS_1Y_M), (100, TOL_20_PLUS_100Y_M)] {
        for (i, e) in run.max_err_by_year[y].iter().enumerate() {
            assert!(
                *e <= tol,
                "TOL-20 : {} à +{y} an(s) : {e} m > {tol} m",
                scene.bodies[i].id
            );
        }
    }
    assert!(
        ((run.steps as f64) / (ts_steps as f64) - 1.0).abs() <= CA_12_RELATIVE_BAND,
        "CA-12 pas"
    );
    assert!(
        (run.mean_iterations / ts_iter - 1.0).abs() <= CA_12_RELATIVE_BAND,
        "CA-12 itérations"
    );
}

#[test]
fn bench_10y_matches_the_ts_reference() {
    let scene = load_scene_bench();
    let (run, reference) = run_against("reference/ts/bench-10y.json", &scene, 10);
    report("bench (300 corps), 10 ans", &scene, &run, &[1, 10]);
    let max_at = |y: usize| run.max_err_by_year[y].iter().cloned().fold(0.0, f64::max);
    let ts_steps = reference["stepCount"].as_u64().expect("stepCount");
    println!(
        "max +1 an {:.3e} m, +10 ans {:.3e} m ; pas Rust {} contre TS {ts_steps}",
        max_at(1),
        max_at(10),
        run.steps
    );
    assert!(max_at(1) <= TOL_20_PLUS_1Y_M, "bench +1 an");
    assert!(max_at(10) <= TOL_20_PLUS_100Y_M, "bench +10 ans");
    assert!(
        ((run.steps as f64) / (ts_steps as f64) - 1.0).abs() <= CA_12_RELATIVE_BAND,
        "CA-12 pas (bench)"
    );
}

fn load_scene_bench() -> pandora_sim::Scene {
    pandora_sim::load_scene(&shared("data/scenes/bench-massive.json")).expect("bench-massive.json")
}
