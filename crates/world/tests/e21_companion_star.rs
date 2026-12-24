//! T19 (d) (evenements-corps-massifs.md § 6.4 et § 10.2, D165) : `TOL-53b`, masses-tests à la règle de l'étoile compagne
//! contre `dt_max` = 1/16 j sur la même trajectoire massive, + 20 ans.
//!
//! `TOL-53b` : `|Δr| <= 40 m x max(1, Λ/Λ⁰)` par masse-test ; `Λ` : plus grand écart final de trois copies déplacées de
//! 1 m en x, y, z au départ, à la référence ; `Λ⁰` : idem dans la scène sans étoile. Domaine : masse-test vivante, jamais à
//! moins de 0,3 au de l'étoile, 0,1 au du Soleil ni 3 rayons de Hill d'une planète. Un contact massif fusionne les corps
//! (masse et quantité de mouvement conservées) et la règle est réévaluée.

// Scène d'E1.1 (14 corps) : celle de la mesure du § 6.4.
mod p5a_common;
mod p5b_physics_common;
mod support;

use p5b_physics_common::*;
use pandora_sim::constants::{DEFAULT_EPS, ECLIPTIC_J2000_OBLIQUITY_ARCSEC};
use pandora_sim::integrator::step_natural;
use pandora_sim::{TestMassConfig, TestMassPropagator, TestMassSet};

const TOL_53B_M: f64 = 40.0;
const YEARS: f64 = 20.0;
const BLOCK_S: f64 = 32.0 * DAY_S;
const REFERENCE_DT_MAX_S: f64 = DAY_S / 16.0;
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

#[derive(Clone, Copy)]
struct Case {
    star_au: Option<f64>,
    planet: bool,
    /// Anomalie moyenne de l'étoile : `phase` x 45°.
    phase: usize,
}

fn scene(base: &[BodyState], case: Case) -> Vec<BodyState> {
    let mut b = base.to_vec();
    let sun = b[0].clone();
    if case.planet {
        let (a, e) = (2.5 * AU_M, 0.4);
        b.push(in_ecliptic(&sun, PLANET_GM, PLANET_RADIUS_M, a, e, 0.0));
    }
    if let Some(au) = case.star_au {
        let m = case.phase as f64 * std::f64::consts::FRAC_PI_4;
        let gm = GM_SUN_M3_PER_S2;
        b.push(in_ecliptic(&sun, gm, STAR_RADIUS_M, au * AU_M, 0.0, m));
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
        let mut config = TestMassConfig::new(
            bodies.iter().map(|b| b.gm_m3_per_s2).collect(),
            bodies.iter().map(|b| b.radius_m).collect(),
            Some(0),
            true,
            params,
        );
        config.shards = std::thread::available_parallelism().map_or(1, usize::from);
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

/// Masses-tests (les `MASSES` premières) restées dans le domaine de `TOL-53b`, lues jour par jour sur `p`.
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
                        0.3 * AU_M
                    } else {
                        let ratio = gm / (3.0 * bodies[0].gm_m3_per_s2);
                        3.0 * pandora_sim::det_math::cbrt(ratio) * norm(sub(at[j], at[0]))
                    };
                    *flag |= norm(sub(x[i], at[j])) < limit;
                }
            }
        }
        t += DAY_S;
    }
}

/// Intègre le massif sur 20 ans et tous les `runs` dessus ; rend les masses-tests sorties du domaine (lues sur `runs[0]`).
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
            watch_domain(&props[0], &bodies, t - BLOCK_S, t, &mut near);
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

struct Harness {
    base: Vec<BodyState>,
    tms: Vec<StateVector>,
    /// `Λ⁰` sans et avec la planète.
    quiet: [Option<Vec<f64>>; 2],
}

impl Harness {
    fn new() -> Self {
        let (base, tms) = solar();
        Self {
            base,
            tms,
            quiet: [None, None],
        }
    }

    fn quiet_amplification(&mut self, planet: bool) -> Vec<f64> {
        let slot = usize::from(planet);
        if self.quiet[slot].is_none() {
            let case = Case {
                star_au: None,
                planet,
                phase: 0,
            };
            let mut runs = [Run::new(Some(REFERENCE_DT_MAX_S), with_shadows(&self.tms))];
            integrate(scene(&self.base, case), &mut runs);
            self.quiet[slot] = Some(amplification(&runs[0]));
        }
        self.quiet[slot].clone().expect("calculé")
    }

    /// Pire écart normalisé à la référence, m, de la règle (avec, puis éventuellement sans plafond local).
    fn worst_m(&mut self, case: Case, mutation: bool) -> Vec<f64> {
        let quiet = self.quiet_amplification(case.planet);
        let mut runs = vec![
            Run::new(Some(REFERENCE_DT_MAX_S), with_shadows(&self.tms)),
            Run::new(None, self.tms.clone()),
        ];
        if mutation {
            let mut run = Run::new(None, self.tms.clone());
            run.without_pair_caps = true;
            runs.push(run);
        }
        let near = integrate(scene(&self.base, case), &mut runs);
        let amp = amplification(&runs[0]);
        runs[1..]
            .iter()
            .map(|run| {
                let mut worst = 0.0_f64;
                let mut inside = 0;
                for i in 0..MASSES {
                    if near[i] || run.dead[i] || runs[0].dead[i] {
                        continue;
                    }
                    inside += 1;
                    let gap = norm(sub(run.state[i].position_m, runs[0].state[i].position_m));
                    worst = worst.max(gap / (amp[i] / quiet[i]).max(1.0));
                }
                eprintln!(
                    "T19 (d) étoile {:?} au, planète {}, k={}, plafond local {} : pire normalisé {worst:.3} m \
                     sur {inside} masses-tests",
                    case.star_au,
                    case.planet,
                    case.phase,
                    !run.without_pair_caps
                );
                assert!(inside >= MASSES / 2, "domaine presque vide : {inside}");
                worst
            })
            .collect()
    }
}

#[test]
fn t19_d_tol_53b_at_10_and_30_au_and_the_mutation_fails_it() {
    let mut h = Harness::new();
    for au in [10.0, 30.0] {
        for planet in [false, true] {
            for phase in [0, 4] {
                let case = Case {
                    star_au: Some(au),
                    planet,
                    phase,
                };
                let worst = h.worst_m(case, false)[0];
                assert!(worst <= TOL_53B_M, "{au} au, k={phase} : {worst} m");
            }
        }
    }
    // Mutation : plafond local à +infini, étoile à 10 au, k = 2. Sans cet essai, le test ne prouve rien.
    let case = Case {
        star_au: Some(10.0),
        planet: false,
        phase: 2,
    };
    let worst = h.worst_m(case, true);
    assert!(worst[0] <= TOL_53B_M, "règle, k=2 : {} m", worst[0]);
    assert!(
        worst[1] > TOL_53B_M,
        "mutation non détectée : {} m",
        worst[1]
    );
}

#[test]
#[ignore = "banc : les 64 cas du § 6.4, profil release"]
fn t19_d_tol_53b_full_grid_of_64_cases() {
    let mut h = Harness::new();
    let mut failures = Vec::new();
    for au in [2.0, 5.0, 10.0, 30.0] {
        for planet in [false, true] {
            for phase in 0..8 {
                let case = Case {
                    star_au: Some(au),
                    planet,
                    phase,
                };
                let worst = h.worst_m(case, false)[0];
                if worst > TOL_53B_M || worst.is_nan() {
                    failures.push((au, planet, phase, worst));
                }
            }
        }
    }
    assert!(failures.is_empty(), "hors de TOL-53b : {failures:?}");
}
