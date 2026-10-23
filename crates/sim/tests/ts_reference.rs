//! Fidélité du portage contre la référence TS (`tests/fixtures/reference-ts/`), `TOL-20`, et coût (pas par an et
//! itérations moyennes à ± 5 % du TS).
//!
//! `r1`, 1PN, noyau `pairwise`, 1 fil, ε = 1e-9. La référence échantillonne chaque année julienne par SORTIE DENSE du
//! pas naturel qui contient l'instant (la suite de pas n'est jamais coupée) ; ce test fait de même.
//! Seuils : `TOL-20` de `docs/physics/tolerances.md` = 1 m à + 1 an, 1 km à + 100 ans ; alerte (non éliminatoire)
//! si > 1 m à + 100 ans. Les hachages D7 de l'état initial et des échantillons sont comparés à ceux du TS et
//! rapportés (écart à l'arrondi près seulement attendu après plusieurs années : `TOL-20` fait foi).

mod common;

use common::*;
use pandora_sim::{Integrator, State};

const TOL_20_PLUS_1Y_M: f64 = 1.0;
const TOL_20_PLUS_100Y_M: f64 = 1_000.0;
const COST_RELATIVE_BAND: f64 = 0.05;

struct Run {
    max_err_by_year: Vec<Vec<f64>>,
    sha_equal_by_year: Vec<bool>,
    steps: u64,
    mean_iterations: f64,
    rejections: u64,
}

fn run_against(scene_rel: &str, scene: &Scene, years: usize) -> (Run, Json) {
    let reference = json(scene_rel);
    let samples = reference.get("samples").array();
    assert_eq!(samples.len(), years + 1);
    let n = scene.state.bodies.len();
    let mut it = started(&scene.state, true);
    let mut run = Run {
        max_err_by_year: vec![vec![0.0; n]],
        sha_equal_by_year: vec![true],
        steps: 0,
        mean_iterations: 0.0,
        rejections: 0,
    };
    // k = 0 : l'état initial est la scène elle-même ; son hachage D7 doit être celui de la référence.
    assert_eq!(
        hash_hex(&scene.state),
        samples[0].get("stateSha256").str(),
        "hachage D7 de l'état initial"
    );
    for (k, sample) in samples.iter().enumerate().skip(1) {
        let t = year(scene, k as f64);
        let (pos, vel) = dense_at(&mut it, t, n);
        assert_eq!(sample.get("tTdbS").f64(), t, "instant de l'échantillon {k}");
        let mut state: State = it.state();
        state.t_tdb_s = t;
        for (i, b) in state.bodies.iter_mut().enumerate() {
            b.position_m = pos[i];
            b.velocity_m_per_s = vel[i];
        }
        let errs: Vec<f64> = sample
            .get("bodies")
            .array()
            .iter()
            .enumerate()
            .map(|(i, rb)| dist(pos[i], rb.get("positionM").vec3()))
            .collect();
        run.max_err_by_year.push(errs);
        run.sha_equal_by_year
            .push(hash_hex(&state) == sample.get("stateSha256").str());
        assert_eq!(
            sample.get("stepsSoFar").u64(),
            it.accepted_step_count(),
            "pas cumulés à l'année {k} (référence TS contre Rust)"
        );
    }
    run.steps = it.accepted_step_count();
    run.mean_iterations = it.iteration_count() as f64 / run.steps as f64;
    run.rejections = it.rejection_count();
    (run, reference)
}

fn report(label: &str, scene: &Scene, run: &Run, years: &[usize]) {
    println!("--- {label} : écart de position au TS (m), par corps");
    print!("{:<22}", "corps");
    for y in years {
        print!("{:>14}", format!("+{y} an(s)"));
    }
    println!();
    for (i, id) in scene.ids.iter().enumerate().take(20) {
        print!("{id:<22}");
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
    let (run, reference) = run_against("reference-ts/r1-100y.json", &scene, 100);
    report("r1, 100 ans", &scene, &run, &[1, 10, 100]);
    let max_at = |y: usize| run.max_err_by_year[y].iter().cloned().fold(0.0, f64::max);
    println!(
        "TOL-20 max sur les corps : +1 an {:.3e} m (seuil {TOL_20_PLUS_1Y_M} m), +10 ans {:.3e} m, +100 ans {:.3e} m (seuil {TOL_20_PLUS_100Y_M} m ; alerte si > 1 m)",
        max_at(1),
        max_at(10),
        max_at(100)
    );
    let ts_steps = reference.get("stepCount").u64();
    let ts_iter = reference.get("meanIterations").f64();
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
                scene.ids[i]
            );
        }
    }
    assert!(
        ((run.steps as f64) / (ts_steps as f64) - 1.0).abs() <= COST_RELATIVE_BAND,
        "coût : pas"
    );
    assert!(
        (run.mean_iterations / ts_iter - 1.0).abs() <= COST_RELATIVE_BAND,
        "coût : itérations"
    );
}

#[test]
fn bench_10y_matches_the_ts_reference() {
    let scene = bench_scene();
    let (run, reference) = run_against("reference-ts/bench-10y.json", &scene, 10);
    report("bench (300 corps), 10 ans", &scene, &run, &[1, 10]);
    let max_at = |y: usize| run.max_err_by_year[y].iter().cloned().fold(0.0, f64::max);
    let ts_steps = reference.get("stepCount").u64();
    println!(
        "TOL-20 bench : max +1 an {:.3e} m (seuil {TOL_20_PLUS_1Y_M} m), +10 ans {:.3e} m ; pas Rust {} contre TS {ts_steps}",
        max_at(1),
        max_at(10),
        run.steps
    );
    assert!(max_at(1) <= TOL_20_PLUS_1Y_M, "bench +1 an");
    assert!(max_at(10) <= TOL_20_PLUS_100Y_M, "bench +10 ans");
    assert!(
        ((run.steps as f64) / (ts_steps as f64) - 1.0).abs() <= COST_RELATIVE_BAND,
        "coût : pas (bench)"
    );
}
