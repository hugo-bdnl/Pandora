//! T19 (d) et (f) (evenements-corps-massifs.md § 6.4 et § 10.2, D165).
//!
//! (d) `TOL-53b`, version 2 : masses-tests à la règle de l'étoile compagne, + 20 ans, contre trois références `dt_max` =
//! 1/8, 1/16 et 1/32 j sur la même trajectoire massive. `e` : écart de la règle à la référence 1/16 j ;
//! `λ = max(1, Λ/Λ⁰)` : amplification d'un déplacement initial de 1 m à la référence, rapportée à la scène sans étoile ;
//! `N` : plus grand écart entre deux références. (A), par masse-test : `e <= max(40 m x λ, 10 N)`. (B), sur les 72 cas :
//! `n_e <= n_N + 3 √(n_N + 1)`, nombres de masses-tests où `e`, `N` dépassent `40 m x λ`. Domaine : masse-test vivante,
//! jamais, sur les trois références, à moins de `0,3 au x (M/M☉)^(1/3)` de l'étoile, 0,1 au du Soleil ni 3 rayons de Hill
//! d'une planète. Un contact massif fusionne les corps (masse et quantité de mouvement conservées), règle réévaluée.
//!
//! (f) Rattrapage d'une masse-test ajoutée : son tronçon porte le plafond local.

// Scène d'E1.1 (14 corps) : celle de la mesure du § 6.4.
mod p5a_common;
mod p5b_physics_common;
mod support;

use std::sync::atomic::{AtomicUsize, Ordering};

use p5b_physics_common::*;
use pandora_sim::constants::{DEFAULT_EPS, ECLIPTIC_J2000_OBLIQUITY_ARCSEC};
use pandora_sim::det_math::{cbrt, pow};
use pandora_sim::integrator::step_natural;
use pandora_sim::{TestMassConfig, TestMassPropagator, TestMassSet};

const TOL_53B_M: f64 = 40.0;
/// Facteur du plancher de prévisibilité `N` (`TOL-53b` (A)).
const FLOOR_FACTOR: f64 = 10.0;
/// `dt_max` des trois références, la première étant la référence de `e` et de `Λ`.
const REFERENCE_DT_MAX_S: [f64; 3] = [DAY_S / 16.0, DAY_S / 8.0, DAY_S / 32.0];
/// Rang de la règle et de la mutation dans les jeux intégrés, après les références.
const RULE: usize = 3;
const MUTATION: usize = 4;
const YEARS: f64 = 20.0;
const BLOCK_S: f64 = 32.0 * DAY_S;
const MASSES: usize = 40;
/// 1 M⊕, m^3/s^2 (valeur de la sonde du § 6.4) ; rayons des corps ajoutés, m.
const PLANET_GM: f64 = 3.986_004e14;
const PLANET_RADIUS_M: f64 = 6.371e6;
const STAR_RADIUS_M: f64 = 6.957e8;

fn solar() -> (Vec<BodyState>, Vec<StateVector>) {
    let fx = Fixture::load_e11();
    let build = massive_only(&region_build(&fx, t0()));
    let tms = synthetic_test_masses(&build.bodies[0]);
    let bodies = build
        .bodies
        .iter()
        .map(|b| BodyState {
            position_m: b.state.position_m,
            velocity_m_per_s: b.state.velocity_m_per_s,
            gm_m3_per_s2: b.gm_m3_per_s2,
            radius_m: b.radius_m,
        })
        .collect();
    (bodies, tms)
}

/// Corps sur une orbite de l'écliptique autour du Soleil `sun`.
fn in_ecliptic(sun: &BodyState, gm: f64, radius_m: f64, a_m: f64, e: f64, m: f64) -> BodyState {
    let (x, v) = orbit(sun.gm_m3_per_s2 + gm, a_m, e, 0.0, 0.0, 0.0, m);
    let eps = ECLIPTIC_J2000_OBLIQUITY_ARCSEC / 3600.0 * std::f64::consts::PI / 180.0;
    let (s, c) = (sin(eps), cos(eps));
    let tilt = |u: V| [u[0], c * u[1] - s * u[2], s * u[1] + c * u[2]];
    let (x, v) = (tilt(x), tilt(v));
    BodyState {
        position_m: std::array::from_fn(|k| sun.position_m[k] + x[k]),
        velocity_m_per_s: std::array::from_fn(|k| sun.velocity_m_per_s[k] + v[k]),
        gm_m3_per_s2: gm,
        radius_m,
    }
}

#[derive(Clone, Copy, Debug)]
struct Case {
    /// Distance de l'étoile, au ; `None` : scène sans étoile (`Λ⁰`).
    star_au: Option<f64>,
    /// Masse de l'étoile, M☉.
    solar: f64,
    planet: bool,
    /// Anomalie moyenne de l'étoile, degrés.
    phase_deg: f64,
}

fn case(star_au: f64, solar: f64, planet: bool, phase_deg: f64) -> Case {
    Case {
        star_au: Some(star_au),
        solar,
        planet,
        phase_deg,
    }
}

fn scene(base: &[BodyState], case: Case) -> Vec<BodyState> {
    let mut b = base.to_vec();
    let sun = b[0].clone();
    if case.planet {
        let (a, e) = (2.5 * AU_M, 0.4);
        b.push(in_ecliptic(&sun, PLANET_GM, PLANET_RADIUS_M, a, e, 0.0));
    }
    if let Some(au) = case.star_au {
        let gm = case.solar * GM_SUN_M3_PER_S2;
        // Rayon de la sonde du § 10.2 (valeur de test : il ne sert qu'aux fusions).
        let exponent = if case.solar > 1.0 { 0.57 } else { 0.8 };
        let radius = STAR_RADIUS_M * pow(case.solar, exponent);
        let m = case.phase_deg.to_radians();
        b.push(in_ecliptic(&sun, gm, radius, au * AU_M, 0.0, m));
    }
    b
}

/// Un jeu de masses-tests intégré avec son propre `dt_max` sur la trajectoire massive commune.
struct Run {
    /// `None` : la règle (réévaluée à chaque fusion).
    imposed_dt_max_s: Option<f64>,
    without_pair_caps: bool,
    state: Vec<StateVector>,
    dead: Vec<bool>,
}

impl Run {
    fn new(imposed_dt_max_s: Option<f64>, state: Vec<StateVector>) -> Self {
        Self {
            imposed_dt_max_s,
            without_pair_caps: false,
            dead: vec![false; state.len()],
            state,
        }
    }

    fn propagator(&self, bodies: &[BodyState], t_tdb_s: f64) -> TestMassPropagator {
        let mut params = default_step_params(t_tdb_s, DEFAULT_EPS);
        params.dt_max_test_mass_s = self
            .imposed_dt_max_s
            .unwrap_or_else(|| test_mass_dt_max_s(bodies, Some(0)));
        let config = TestMassConfig::new(
            bodies.iter().map(|b| b.gm_m3_per_s2).collect(),
            bodies.iter().map(|b| b.radius_m).collect(),
            Some(0),
            true,
            params,
        );
        let x: Vec<V> = self.state.iter().map(|s| s.position_m).collect();
        let v: Vec<V> = self.state.iter().map(|s| s.velocity_m_per_s).collect();
        let set = TestMassSet::from_states(&x, &v).expect("masses-tests");
        let mut p = TestMassPropagator::new(set, config).expect("propagateur");
        if self.without_pair_caps {
            p.disable_pair_caps_for_mutation_test();
        }
        p
    }

    /// Reprend l'état du propagateur ; une masse-test en contact part loin du système et sort du domaine.
    fn harvest(&mut self, p: &TestMassPropagator) {
        for c in p.contacts() {
            self.dead[c.particle] = true;
        }
        for (i, s) in self.state.iter_mut().enumerate() {
            let (x, v) = p.validated_state(i);
            *s = if self.dead[i] {
                StateVector {
                    position_m: [1.0e15, 1.0e15 + i as f64, 0.0],
                    velocity_m_per_s: [0.0; 3],
                }
            } else {
                StateVector {
                    position_m: x,
                    velocity_m_per_s: v,
                }
            };
        }
    }
}

/// Premier couple de corps massifs qui se recouvrent pendant le pas massif courant.
fn contact_in_step(massive: &Ias15, bodies: &[BodyState]) -> Option<(usize, usize)> {
    let p = massive.step_polynomial();
    let n = bodies.len();
    let (mut x, mut v) = (vec![0.0; 3 * n], vec![0.0; 3 * n]);
    for q in 0..=8 {
        let t = (p.t0_tdb_s + p.dt_s * f64::from(q) / 8.0).min(p.t1_tdb_s);
        p.evaluate_into(t, &mut x, &mut v).expect("polynôme");
        for i in 0..n {
            for j in i + 1..n {
                let d: V = std::array::from_fn(|c| x[3 * i + c] - x[3 * j + c]);
                if norm(d) < bodies[i].radius_m + bodies[j].radius_m {
                    return Some((i, j));
                }
            }
        }
    }
    None
}

fn merge(bodies: &mut Vec<BodyState>, i: usize, j: usize) {
    let (a, b) = (bodies[i].clone(), bodies[j].clone());
    let (ma, mb) = (a.gm_m3_per_s2, b.gm_m3_per_s2);
    let (keep, gone) = if i == 0 || ma >= mb { (i, j) } else { (j, i) };
    let mean = |u: V, w: V| std::array::from_fn(|c| (ma * u[c] + mb * w[c]) / (ma + mb));
    bodies[keep].position_m = mean(a.position_m, b.position_m);
    bodies[keep].velocity_m_per_s = mean(a.velocity_m_per_s, b.velocity_m_per_s);
    bodies[keep].gm_m3_per_s2 = ma + mb;
    bodies.remove(gone);
}

/// Marque les masses-tests (les `MASSES` premières de `p`) sorties du domaine de `TOL-53b`, lues jour par jour.
fn watch_domain(
    p: &TestMassPropagator,
    bodies: &[BodyState],
    from: f64,
    to: f64,
    near: &mut [bool],
) {
    let n = p.len();
    let mut x = vec![[0.0; 3]; n];
    let mut t = (from / DAY_S).ceil() * DAY_S;
    while t < to {
        if p.sample_into(t, &mut x).is_ok() {
            let at: Vec<V> = (0..bodies.len())
                .map(|j| p.ring().body_state_at(t, j).expect("anneau").0)
                .collect();
            for (i, flag) in near.iter_mut().enumerate() {
                *flag |= norm(sub(x[i], at[0])) < 0.1 * AU_M;
                for j in 1..bodies.len() {
                    let gm = bodies[j].gm_m3_per_s2;
                    let limit = if gm >= 0.08 * GM_SUN_M3_PER_S2 {
                        0.3 * AU_M * cbrt(gm / GM_SUN_M3_PER_S2)
                    } else {
                        let ratio = gm / (3.0 * bodies[0].gm_m3_per_s2);
                        3.0 * cbrt(ratio) * norm(sub(at[j], at[0]))
                    };
                    *flag |= norm(sub(x[i], at[j])) < limit;
                }
            }
        }
        t += DAY_S;
    }
}

/// Intègre le massif sur 20 ans et tous les `runs` dessus ; rend les masses-tests sorties du domaine, lues sur les trois
/// premiers jeux (les références).
fn integrate(mut bodies: Vec<BodyState>, runs: &mut [Run]) -> Vec<bool> {
    let forces = ForceModel {
        kernel: ForceKernel::Pairwise,
        solar_1pn: true,
    };
    let end = t0() + YEARS * JULIAN_YEAR_S;
    let mut near = vec![false; MASSES];
    let mut t_seg = t0();
    'segment: loop {
        let mut massive = Ias15::new(Ias15Config::default()).expect("intégrateur");
        let state = State {
            t_tdb_s: t_seg,
            bodies: bodies.clone(),
        };
        massive.reset(&state, forces).expect("état");
        let mut props: Vec<_> = runs.iter().map(|r| r.propagator(&bodies, t_seg)).collect();
        for block in 1.. {
            let t = t_seg + f64::from(block) * BLOCK_S;
            while massive.time_tdb_s() < t {
                step_natural(&mut massive).expect("pas massif");
                for p in &mut props {
                    p.push_polynomial(massive.step_polynomial())
                        .expect("anneau");
                }
                if let Some((i, j)) = contact_in_step(&massive, &bodies) {
                    let tc = massive.time_tdb_s();
                    for (run, p) in runs.iter_mut().zip(&mut props) {
                        let h = p.config().params.dt_max_test_mass_s;
                        let last = t_seg + ((tc - t_seg) / h).floor() * h;
                        if p.validated_time_tdb_s() + 1.0 < last {
                            p.advance_validated_to(last - 1.0e-2).expect("blocs");
                        }
                        p.propagate_exact_to(tc).expect("coupe");
                        run.harvest(p);
                    }
                    bodies = massive.state().bodies;
                    merge(&mut bodies, i, j);
                    t_seg = tc;
                    continue 'segment;
                }
            }
            for p in &mut props {
                p.advance_validated_to(t - 1.0e-2).expect("bloc");
            }
            for p in props.iter().take(REFERENCE_DT_MAX_S.len()) {
                watch_domain(p, &bodies, t - BLOCK_S, t, &mut near);
            }
            for p in &mut props {
                p.drop_ring_before(t - 1.0);
            }
            if t + BLOCK_S > end {
                for (run, p) in runs.iter_mut().zip(&props) {
                    run.harvest(p);
                }
                return near;
            }
        }
    }
}

fn with_shadows(tms: &[StateVector]) -> Vec<StateVector> {
    let mut out = tms.to_vec();
    for axis in 0..3 {
        out.extend(tms.iter().map(|s| {
            let mut c = *s;
            c.position_m[axis] += 1.0;
            c
        }));
    }
    out
}

/// `Λ` de chaque masse-test : plus grand écart final de ses trois copies.
fn amplification(reference: &Run) -> Vec<f64> {
    let gap = |i: usize, k: usize| {
        let (a, b) = (&reference.state[k], &reference.state[i]);
        norm(sub(a.position_m, b.position_m))
    };
    (0..MASSES)
        .map(|i| (1..4).map(|a| gap(i, a * MASSES + i)).fold(0.0, f64::max))
        .collect()
}

/// `Λ⁰` : amplification dans la scène sans étoile, à la référence (sans la planète, puis avec).
fn quiet_amplification(base: &[BodyState], tms: &[StateVector], planet: bool) -> Vec<f64> {
    let quiet = Case {
        star_au: None,
        solar: 0.0,
        planet,
        phase_deg: 0.0,
    };
    let reference = Run::new(Some(REFERENCE_DT_MAX_S[0]), with_shadows(tms));
    let mut runs = [reference];
    integrate(scene(base, quiet), &mut runs);
    amplification(&runs[0])
}

/// `x > bound`, un NaN comptant comme un dépassement.
/// (Sans lui, un calcul non fini passerait le critère.)
fn above(x: f64, bound: f64) -> bool {
    x > bound || x.is_nan()
}

/// Bilan d'un jeu jugé (règle ou mutation) sur les masses-tests du domaine.
#[derive(Debug, Default)]
struct Score {
    judged: usize,
    /// Violations de (A).
    violations: usize,
    /// Masses-tests où `e`, puis `N`, dépassent `40 m x λ` (partie (B)).
    n_e: usize,
    n_n: usize,
    worst_e_over_lambda_m: f64,
    worst_n_over_lambda_m: f64,
    worst_raw_m: f64,
}

fn score(runs: &[Run], judged: usize, near: &[bool], lambda: &[f64]) -> Score {
    let mut out = Score::default();
    for i in 0..MASSES {
        let dead = runs[..REFERENCE_DT_MAX_S.len()].iter().any(|r| r.dead[i]);
        if near[i] || dead || runs[judged].dead[i] {
            continue;
        }
        let gap = |a: usize, b: usize| {
            norm(sub(
                runs[a].state[i].position_m,
                runs[b].state[i].position_m,
            ))
        };
        let e = gap(judged, 0);
        let floor = gap(1, 0).max(gap(2, 0)).max(gap(1, 2));
        let allowed = TOL_53B_M * lambda[i];
        out.judged += 1;
        out.violations += usize::from(above(e, allowed.max(FLOOR_FACTOR * floor)));
        out.n_e += usize::from(above(e, allowed));
        out.n_n += usize::from(floor > allowed);
        out.worst_e_over_lambda_m = out.worst_e_over_lambda_m.max(e / lambda[i]);
        out.worst_n_over_lambda_m = out.worst_n_over_lambda_m.max(floor / lambda[i]);
        out.worst_raw_m = out.worst_raw_m.max(e);
    }
    out
}

/// Les cas en parallèle (un fil chacun, un fragment par propagateur) : `(règle, mutation)` dans l'ordre de `cases`.
fn run_cases(cases: &[Case]) -> Vec<(Score, Score)> {
    let (base, tms) = solar();
    let quiet: Vec<Vec<f64>> = std::thread::scope(|s| {
        let handles = [false, true].map(|planet| {
            let (base, tms) = (&base, &tms);
            s.spawn(move || quiet_amplification(base, tms, planet))
        });
        handles.map(|h| h.join().expect("scène sans étoile")).into()
    });
    let judge = |c: Case| {
        let mut runs = vec![
            Run::new(Some(REFERENCE_DT_MAX_S[0]), with_shadows(&tms)),
            Run::new(Some(REFERENCE_DT_MAX_S[1]), tms.clone()),
            Run::new(Some(REFERENCE_DT_MAX_S[2]), tms.clone()),
            Run::new(None, tms.clone()),
            Run::new(None, tms.clone()),
        ];
        runs[MUTATION].without_pair_caps = true;
        let near = integrate(scene(&base, c), &mut runs);
        let calm = &quiet[usize::from(c.planet)];
        let lambda: Vec<f64> = amplification(&runs[0])
            .iter()
            .zip(calm)
            .map(|(a, q)| (a / q).max(1.0))
            .collect();
        let rule = score(&runs, RULE, &near, &lambda);
        let mutation = score(&runs, MUTATION, &near, &lambda);
        eprintln!("T19 (d) {c:?}\n  règle    {rule:?}\n  mutation {mutation:?}");
        (rule, mutation)
    };
    let next = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let mut done: Vec<(usize, (Score, Score))> = std::thread::scope(|s| {
        let workers: Vec<_> = (0..threads.min(cases.len()))
            .map(|_| {
                s.spawn(|| {
                    let mut mine = Vec::new();
                    loop {
                        let k = next.fetch_add(1, Ordering::Relaxed);
                        let Some(&c) = cases.get(k) else {
                            return mine;
                        };
                        mine.push((k, judge(c)));
                    }
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|w| w.join().expect("cas"))
            .collect()
    });
    done.sort_by_key(|d| d.0);
    done.into_iter().map(|d| d.1).collect()
}

/// Les six cas du § 10.2 ; `true` : `TOL-53` brute (40 m) exigée aussi.
#[test]
fn t19_d_tol_53b_v2_six_cases_and_the_mutation_fails_each_of_them() {
    let six = [
        (case(5.0, 1.0, false, 270.0), false), // le défaut de la version 1
        (case(2.0, 1.0, true, 101.25), false), // planète, impacts
        (case(5.0, 0.5, false, 11.25), false), // étoile légère
        (case(10.0, 1.0, false, 90.0), true),  // ancien cas de mutation
        (case(10.0, 20.0, false, 11.25), false), // étoile lourde
        (case(30.0, 3.0, false, 11.25), true), // loin
    ];
    let cases: Vec<Case> = six.iter().map(|c| c.0).collect();
    for ((c, raw_tol_53), (rule, mutation)) in six.into_iter().zip(run_cases(&cases)) {
        assert!(rule.judged >= MASSES / 2, "{c:?} : domaine presque vide");
        assert_eq!(rule.violations, 0, "{c:?} : (A) violé, {rule:?}");
        if raw_tol_53 {
            assert!(rule.worst_raw_m <= TOL_53B_M, "{c:?} : TOL-53, {rule:?}");
        }
        assert!(
            mutation.violations > 0,
            "{c:?} : mutation non détectée, {mutation:?}"
        );
    }
}

/// Les 72 cas annoncés du § 6.4 : parties (A) et (B) ; la mutation doit échouer sur l'ensemble.
#[test]
#[ignore = "banc : les 72 cas du § 6.4"]
fn t19_d_tol_53b_v2_full_grid_of_72_cases() {
    let phases = [11.25, 101.25, 191.25, 281.25];
    let mut cases = Vec::new();
    for au in [2.0, 5.0, 10.0, 30.0] {
        for solar in [0.5, 1.0, 3.0, 20.0] {
            cases.extend(phases.map(|p| case(au, solar, false, p)));
        }
    }
    for au in [2.0, 5.0] {
        cases.extend(phases.map(|p| case(au, 1.0, true, p)));
    }
    assert_eq!(cases.len(), 72);
    let scores = run_cases(&cases);
    let sum = |f: fn(&(Score, Score)) -> usize| scores.iter().map(f).sum::<usize>();
    let (violations, n_e, n_n) = (sum(|s| s.0.violations), sum(|s| s.0.n_e), sum(|s| s.0.n_n));
    let bound = n_n as f64 + 3.0 * (n_n as f64 + 1.0).sqrt();
    let mutation = sum(|s| s.1.violations);
    eprintln!(
        "TOL-53b : jugées {}, (A) {violations}, n_e {n_e}, n_N {n_n}, borne {bound:.1}, mutation {mutation}",
        sum(|s| s.0.judged)
    );
    assert_eq!(violations, 0, "(A)");
    assert!(n_e as f64 <= bound, "(B)");
    assert!(mutation > 0, "mutation non détectée");
}

// ------------------------------------------------------------------------------------------------- T19 (f)

/// Corps sur une orbite du plan de référence autour de `centre`.
fn around(centre: &BodyState, gm: f64, radius_m: f64, a_au: f64, e: f64, m: f64) -> BodyState {
    let mu = centre.gm_m3_per_s2 + gm;
    let (x, v) = orbit(mu, a_au * AU_M, e, 0.0, 0.0, 0.0, m);
    BodyState {
        position_m: std::array::from_fn(|k| centre.position_m[k] + x[k]),
        velocity_m_per_s: std::array::from_fn(|k| centre.velocity_m_per_s[k] + v[k]),
        gm_m3_per_s2: gm,
        radius_m,
    }
}

/// Soleil au repos, étoile à 3 au, corps lourd très excentrique autour d'elle (péricentre à `t0` + 21,3 j).
fn catch_up_scene() -> Vec<BodyState> {
    const GM_J: f64 = 1.267e17; // valeur de test, pas une constante physique
    let sun = BodyState {
        position_m: [0.0; 3],
        velocity_m_per_s: [0.0; 3],
        gm_m3_per_s2: GM_SUN_M3_PER_S2,
        radius_m: STAR_RADIUS_M,
    };
    let star = around(&sun, GM_SUN_M3_PER_S2, 1.0, 3.0, 0.0, 0.0);
    let a_m = 0.34 * AU_M;
    let n = ((GM_SUN_M3_PER_S2 + GM_J) / (a_m * a_m * a_m)).sqrt();
    let j = around(&star, GM_J, 1.0, 0.34, 0.99, -n * 21.3 * DAY_S);
    vec![sun, star, j]
}

/// Masse-test ajoutée à `t0` + 4,3 j et lue à + 32 j ; rend sa position et ses sous-pas. `caught_up` : ajout après que
/// l'état commun a atteint + 32 j (rattrapage seul) ; sinon état commun coupé à + 4,3 j puis propagé (étalon).
fn add_late(dt_max_s: f64, caught_up: bool, pair_caps: bool) -> (V, u64) {
    let bodies = catch_up_scene();
    let witness = StateVector {
        position_m: [30.0 * AU_M, 0.0, 0.0],
        velocity_m_per_s: [0.0, 5000.0, 0.0],
    };
    let mut run = Run::new(Some(dt_max_s), vec![witness]);
    run.without_pair_caps = !pair_caps;
    let mut p = run.propagator(&bodies, t0());
    let mut massive = Ias15::new(Ias15Config::default()).expect("intégrateur");
    let state = State {
        t_tdb_s: t0(),
        bodies: bodies.clone(),
    };
    let forces = ForceModel {
        kernel: ForceKernel::Pairwise,
        solar_1pn: true,
    };
    massive.reset(&state, forces).expect("état");
    while massive.time_tdb_s() < t0() + 33.0 * DAY_S {
        step_natural(&mut massive).expect("pas massif");
        p.push_polynomial(massive.step_polynomial())
            .expect("anneau");
    }
    let (added_at, end) = (t0() + 4.3 * DAY_S, t0() + 32.0 * DAY_S);
    if caught_up {
        p.advance_validated_to(end - 1.0e-2).expect("bloc");
    } else {
        p.propagate_exact_to(added_at).expect("coupe");
    }
    let sun = &bodies[0];
    let new = around(sun, 0.0, 0.0, 2.5, 0.1, 1.0);
    let before = p.stats().steps;
    let i = p
        .add_particle(added_at, new.position_m, new.velocity_m_per_s)
        .expect("ajout");
    let substeps = p.stats().steps - before;
    if !caught_up {
        p.propagate_exact_to(end).expect("suite");
    }
    assert!((p.validated_time_tdb_s() - end).abs() < 1.0e-3);
    (p.validated_state(i).0, substeps)
}

#[test]
fn t19_f_a_test_mass_added_in_the_past_is_caught_up_under_the_local_cap() {
    let (standard, _) = add_late(DAY_S / 16.0, false, true);
    let (rule, rule_steps) = add_late(32.0 * DAY_S, true, true);
    let (mutation, mutation_steps) = add_late(32.0 * DAY_S, true, false);
    let (gap, broken) = (norm(sub(rule, standard)), norm(sub(mutation, standard)));
    eprintln!(
        "T19 (f) règle {gap:.3e} m ({rule_steps} sous-pas), mutation {broken:.1} m ({mutation_steps} sous-pas)"
    );
    assert!(gap <= 1.0, "rattrapage : {gap} m");
    assert!(broken > TOL_53B_M, "mutation non détectée : {broken} m");
    assert_eq!((rule_steps, mutation_steps), (17, 3));
}
