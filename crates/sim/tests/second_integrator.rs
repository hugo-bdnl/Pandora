//! CA-28 (ENF-10) : un second intégrateur se branche sans modifier le reste du code.
//!
//! Ce fichier est le SEUL ajout : un `Leapfrog` (saute-mouton à pas fixe, ordre 2) qui implémente
//! `pandora_sim::Integrator` en réutilisant les noyaux de forces publics (`pandora_sim::forces`). Il passe ensuite
//! par le code générique existant (`integrator::advance_past`, `runner::start`) sans qu'aucun fichier de `src/` ne
//! change. La preuve par diff (aucun autre fichier modifié) est consignée dans le rapport du lot P1.
//!
//! Cet intégrateur n'a pas de `TOL-xx` : c'est un test d'interface. Les erreurs sont affichées pour comparaison
//! avec IAS15 (qui doit être nettement meilleur à coût comparable).

mod common;

use std::time::{Duration, Instant};

use common::*;
use pandora_sim::constants::{AU_M, GM_SUN_M3_PER_S2};
use pandora_sim::forces::{ForceScratch, accelerations};
use pandora_sim::integrator::advance_past;
use pandora_sim::runner;
use pandora_sim::{
    BodyState, ForceKernel, ForceModel, Ias15, Integrator, SimError, State, StepPolynomial,
    StepResult,
};

/// Saute-mouton « kick-drift-kick » à pas fixe. Sortie dense : polynôme d'accélération constante (b = 0), exact aux
/// positions de début et de fin de pas.
struct Leapfrog {
    dt_s: f64,
    model: ForceModel,
    scratch: ForceScratch,
    t_s: f64,
    gm: Vec<f64>,
    radii_m: Vec<f64>,
    pos: Vec<f64>,
    vel: Vec<f64>,
    acc: Vec<f64>,
    poly: StepPolynomial,
}

#[derive(Clone)]
struct LeapfrogSnapshot {
    t_s: f64,
    pos: Vec<f64>,
    vel: Vec<f64>,
    acc: Vec<f64>,
    poly: StepPolynomial,
}

impl Leapfrog {
    fn new(dt_s: f64) -> Self {
        Self {
            dt_s,
            model: forces(false),
            scratch: ForceScratch::new(0),
            t_s: 0.0,
            gm: Vec::new(),
            radii_m: Vec::new(),
            pos: Vec::new(),
            vel: Vec::new(),
            acc: Vec::new(),
            poly: StepPolynomial::zeroed(0),
        }
    }

    fn accelerate(&mut self) {
        accelerations(
            &mut self.scratch,
            self.model,
            None,
            &self.gm,
            &self.pos,
            &self.vel,
            &mut self.acc,
        );
    }
}

impl Integrator for Leapfrog {
    type Snapshot = LeapfrogSnapshot;

    fn reset(&mut self, initial: &State, forces: ForceModel) -> Result<(), SimError> {
        if forces.kernel != ForceKernel::Pairwise {
            return Err(SimError::Invalid(
                "Leapfrog : noyau Pairwise seulement".into(),
            ));
        }
        let n = initial.bodies.len();
        self.model = forces;
        self.scratch = ForceScratch::new(n);
        self.t_s = initial.t_tdb_s;
        self.gm = initial.bodies.iter().map(|b| b.gm_m3_per_s2).collect();
        self.radii_m = initial.bodies.iter().map(|b| b.radius_m).collect();
        self.pos = initial.bodies.iter().flat_map(|b| b.position_m).collect();
        self.vel = initial
            .bodies
            .iter()
            .flat_map(|b| b.velocity_m_per_s)
            .collect();
        self.acc = vec![0.0; 3 * n];
        self.poly = StepPolynomial::zeroed(3 * n);
        self.accelerate();
        Ok(())
    }

    fn step_toward(&mut self, t_tdb_s: f64) -> Result<StepResult, SimError> {
        let remaining = t_tdb_s - self.t_s;
        if remaining.is_nan() || remaining <= 0.0 {
            return Err(SimError::Invalid("Leapfrog : cible passée".into()));
        }
        let dt = self.dt_s.min(remaining);
        let t_start = self.t_s;
        // Polynôme du pas : état de début, accélération de début, b = 0.
        self.poly.t0_tdb_s = t_start;
        self.poly.dt_s = dt;
        self.poly.position_m.clone_from(&self.pos);
        self.poly.velocity_m_per_s.clone_from(&self.vel);
        self.poly.acceleration_m_per_s2.clone_from(&self.acc);
        // Kick (demi-pas), drift, recalcul des forces, kick (demi-pas).
        for i in 0..self.pos.len() {
            self.vel[i] += 0.5 * dt * self.acc[i];
            self.pos[i] += dt * self.vel[i];
        }
        self.accelerate();
        for i in 0..self.vel.len() {
            self.vel[i] += 0.5 * dt * self.acc[i];
        }
        self.t_s = if dt == remaining {
            t_tdb_s
        } else {
            t_start + dt
        };
        self.poly.t1_tdb_s = self.t_s;
        Ok(StepResult {
            t_start_tdb_s: t_start,
            t_end_tdb_s: self.t_s,
            dt_s: dt,
            iterations: 1,
            rejections: 0,
        })
    }

    fn time_tdb_s(&self) -> f64 {
        self.t_s
    }

    fn state(&self) -> State {
        State {
            t_tdb_s: self.t_s,
            bodies: (0..self.gm.len())
                .map(|i| BodyState {
                    position_m: [self.pos[3 * i], self.pos[3 * i + 1], self.pos[3 * i + 2]],
                    velocity_m_per_s: [self.vel[3 * i], self.vel[3 * i + 1], self.vel[3 * i + 2]],
                    gm_m3_per_s2: self.gm[i],
                    radius_m: self.radii_m[i],
                })
                .collect(),
        }
    }

    fn step_polynomial(&self) -> &StepPolynomial {
        &self.poly
    }

    fn snapshot(&self) -> LeapfrogSnapshot {
        LeapfrogSnapshot {
            t_s: self.t_s,
            pos: self.pos.clone(),
            vel: self.vel.clone(),
            acc: self.acc.clone(),
            poly: self.poly.clone(),
        }
    }

    fn restore(&mut self, s: &LeapfrogSnapshot) {
        self.t_s = s.t_s;
        self.pos.clone_from(&s.pos);
        self.vel.clone_from(&s.vel);
        self.acc.clone_from(&s.acc);
        self.poly.clone_from(&s.poly);
    }
}

const T0: f64 = 820_497_600.0;
const PROBE_GM_M3_PER_S2: f64 = 1.0;

/// Soleil au repos + sonde sur une orbite circulaire de 1 au (plan Rz(0,7) Rx(0,3) Rz(0,4)).
fn circular_orbit() -> (State, KeplerOrbit) {
    let o = KeplerOrbit {
        mu: GM_SUN_M3_PER_S2 + PROBE_GM_M3_PER_S2,
        a: AU_M,
        e: 0.0,
        mean_anomaly_at_epoch: 0.0,
        rotation: rotation(0.7, 0.3, 0.4),
    };
    let (p, v) = o.state(0.0);
    let body = |gm, position_m, velocity_m_per_s| BodyState {
        gm_m3_per_s2: gm,
        radius_m: 1.0,
        position_m,
        velocity_m_per_s,
    };
    let state = State {
        t_tdb_s: T0,
        bodies: vec![
            body(GM_SUN_M3_PER_S2, [0.0; 3], [0.0; 3]),
            body(PROBE_GM_M3_PER_S2, p, v),
        ],
    };
    (state, o)
}

/// Code générique sur l'interface : le même chemin pour tout intégrateur. Erreur de position relative à `a` après
/// `periods` périodes, comparée à la solution analytique.
fn orbit_error_after<I: Integrator>(it: &mut I, o: &KeplerOrbit, periods: f64) -> f64 {
    let (state, _) = circular_orbit();
    it.reset(&state, forces(false)).expect("reset");
    let target = T0 + periods * o.period_s();
    advance_past(it, target).expect("avance");
    let s = it.state();
    let reference = o.state(s.t_tdb_s - T0).0;
    let rel = [0, 1, 2].map(|c| s.bodies[1].position_m[c] - s.bodies[0].position_m[c]);
    dist(rel, reference) / o.a
}

#[test]
fn a_second_integrator_runs_through_the_generic_code_path_without_touching_src() {
    let (_, o) = circular_orbit();
    let mut leapfrog = Leapfrog::new(o.period_s() / 2000.0);
    let mut ias15 = Ias15::new(pandora_sim::Ias15Config::default()).expect("ias15");
    let err_leapfrog = orbit_error_after(&mut leapfrog, &o, 3.0);
    let err_ias15 = orbit_error_after(&mut ias15, &o, 3.0);
    println!(
        "CA-28 orbite circulaire 1 au, 3 périodes : Leapfrog (2000 pas/période) |dr|/a = {err_leapfrog:.3e}, IAS15 = {err_ias15:.3e}"
    );
    // Ordre 2 à 2000 pas/période : ~ (2 pi / 2000)^2 / 24 par période, accumulé en phase sur 3 périodes.
    assert!(
        err_leapfrog < 1e-4,
        "Leapfrog hors de sa précision d'ordre 2"
    );
    assert!(
        err_leapfrog > 1e-9,
        "test non discriminant : Leapfrog trop précis"
    );
    assert!(
        err_ias15 < err_leapfrog / 100.0,
        "IAS15 doit être bien meilleur"
    );
}

#[test]
fn the_second_integrator_never_passes_the_target_and_snapshots_resume_bit_identically() {
    let (state, o) = circular_orbit();
    let dt = o.period_s() / 500.0;
    let mut a = Leapfrog::new(dt);
    a.reset(&state, forces(false)).expect("reset");
    let target = T0 + 1.37 * dt;
    while a.time_tdb_s() < target {
        a.step_toward(target).expect("pas");
    }
    assert_eq!(a.time_tdb_s(), target, "EF-14 : jamais au-delà de la cible");
    let snapshot = a.snapshot();
    let mut b = Leapfrog::new(dt);
    b.reset(&state, forces(false)).expect("reset");
    b.restore(&snapshot);
    advance_past(&mut a, T0 + 5.0 * o.period_s()).expect("a");
    advance_past(&mut b, T0 + 5.0 * o.period_s()).expect("b");
    assert_eq!(hash_hex(&a.state()), hash_hex(&b.state()));
    assert!(a.step_toward(target - 1.0).is_err(), "cible passée refusée");
}

#[test]
fn the_second_integrator_plugs_into_the_runner_unchanged() {
    let (state, o) = circular_orbit();
    let dt = o.period_s() / 1000.0;
    let handle = runner::start(Leapfrog::new(dt), state.clone(), forces(false)).expect("démarrage");
    let horizon = T0 + 0.5 * o.period_s();
    handle.set_target_tdb_s(horizon).expect("cible");
    let started = Instant::now();
    while handle.stats().t_sim_tdb_s < horizon {
        assert!(started.elapsed() < Duration::from_secs(20), "délai dépassé");
        std::thread::sleep(Duration::from_millis(2));
    }
    // Échantillon dense en fin de pas : égal à la position de l'intégrateur libre au même instant (à l'arrondi de
    // l'évaluation du polynôme près), et sur l'orbite (le saute-mouton oscille en rayon de ~ (n dt)^2 / 4 ~ 1e-5).
    let mut free_at_t = Leapfrog::new(dt);
    free_at_t.reset(&state, forces(false)).expect("reset");
    for _ in 0..250 {
        free_at_t.step_toward(f64::INFINITY).expect("pas");
    }
    let t = free_at_t.time_tdb_s();
    let mut out = [[0.0; 3]; 2];
    let sample = handle.sample_into(t, &mut out).expect("échantillon");
    assert!(!sample.clamped);
    let expected = free_at_t.state();
    let gap = dist(out[1], expected.bodies[1].position_m);
    let rel = [0, 1, 2].map(|c| out[1][c] - out[0][c]);
    let radius = norm(rel);
    println!(
        "CA-28 runner + Leapfrog : rayon échantillonné {radius:.6e} m (a = {AU_M:.6e} m), écart à l'intégrateur libre {gap:.3e} m"
    );
    assert!(
        gap < 1e-3,
        "échantillon dense = état libre à l'arrondi près"
    );
    assert!((radius / AU_M - 1.0).abs() < 5e-5);
    let end = handle.stop().expect("arrêt");
    // Le fil rend exactement l'état d'un Leapfrog libre après le même nombre de pas.
    let mut free = Leapfrog::new(dt);
    free.reset(&state, forces(false)).expect("reset");
    for _ in 0..end.steps {
        free.step_toward(f64::INFINITY).expect("pas");
    }
    assert_eq!(hash_hex(&end.state), hash_hex(&free.state()));
}
