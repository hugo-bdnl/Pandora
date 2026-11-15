//! Aides communes des tests du lot P6b : corps immobiles (polynômes constants), propagateur, solution à deux corps.
#![allow(dead_code)]

use pandora_sim::constants::{DAY_S, DEFAULT_EPS, TEST_MASS_DT_MAX_S};
use pandora_sim::det_math::{atan2, exp, ln};
use pandora_sim::testmass::{TestMassContact, TestMassProps};
use pandora_sim::{StepPolynomial, TestMassConfig, TestMassPropagator, TestMassSet};

pub fn sinh(x: f64) -> f64 {
    0.5 * (exp(x) - exp(-x))
}

pub fn cosh(x: f64) -> f64 {
    0.5 * (exp(x) + exp(-x))
}

pub fn asinh(y: f64) -> f64 {
    ln(y + (y * y + 1.0).sqrt())
}

pub fn acosh(y: f64) -> f64 {
    ln(y + (y * y - 1.0).sqrt())
}

pub fn acos(x: f64) -> f64 {
    atan2((1.0 - x * x).sqrt(), x)
}

pub const MOON_GM: f64 = 4.902_800_118e12;
pub const MOON_RADIUS_M: f64 = 1.7374e6;
pub const SUN_RADIUS_M: f64 = 6.957e8;
pub const BLOCK_S: f64 = TEST_MASS_DT_MAX_S;
/// Durée des pas massifs synthétiques de l'anneau, s (20 j : ne coïncide pas avec les blocs de 32 j).
pub const RING_STEP_S: f64 = 20.0 * DAY_S;
pub const RING_STEPS: usize = 14;

#[derive(Clone, Copy)]
pub struct Body {
    pub gm: f64,
    pub radius_m: f64,
    pub position_m: [f64; 3],
}

#[derive(Clone, Copy)]
pub struct Particle {
    pub x: [f64; 3],
    pub v: [f64; 3],
    pub props: TestMassProps,
}

pub fn particle(x: [f64; 3], v: [f64; 3]) -> Particle {
    Particle {
        x,
        v,
        props: TestMassProps::default(),
    }
}

pub fn moon_at_origin() -> Body {
    Body {
        gm: MOON_GM,
        radius_m: MOON_RADIUS_M,
        position_m: [0.0; 3],
    }
}

pub fn ring_polynomial(bodies: &[Body], k: usize) -> StepPolynomial {
    let mut p = StepPolynomial::zeroed(3 * bodies.len());
    p.t0_tdb_s = k as f64 * RING_STEP_S;
    p.dt_s = RING_STEP_S;
    p.t1_tdb_s = (k + 1) as f64 * RING_STEP_S;
    for (i, b) in bodies.iter().enumerate() {
        p.position_m[3 * i..3 * i + 3].copy_from_slice(&b.position_m);
    }
    p
}

pub fn fill_ring(prop: &mut TestMassPropagator, bodies: &[Body]) {
    for k in 0..RING_STEPS {
        prop.push_polynomial(&ring_polynomial(bodies, k))
            .expect("anneau");
    }
}

pub fn propagator(
    bodies: &[Body],
    primary: Option<usize>,
    particles: &[Particle],
    shards: usize,
) -> TestMassPropagator {
    let xs: Vec<[f64; 3]> = particles.iter().map(|p| p.x).collect();
    let vs: Vec<[f64; 3]> = particles.iter().map(|p| p.v).collect();
    let props: Vec<TestMassProps> = particles.iter().map(|p| p.props).collect();
    let set = TestMassSet::from_states_with_props(&xs, &vs, &props).expect("jeu");
    let mut config = TestMassConfig::new(
        bodies.iter().map(|b| b.gm).collect(),
        bodies.iter().map(|b| b.radius_m).collect(),
        primary,
        false,
        crate::p3_harness::step_params(0.0, DEFAULT_EPS),
    );
    config.shards = shards;
    let mut prop = TestMassPropagator::new(set, config).expect("propagateur");
    fill_ring(&mut prop, bodies);
    prop
}

pub fn norm(a: [f64; 3]) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

pub fn bits3(a: [f64; 3]) -> [u64; 3] {
    a.map(f64::to_bits)
}

// ---------------------------------------------------------------------------------------------------------
// Solution à deux corps (référence, indépendante du propagateur)

/// Hyperbole : `(a, e, n)` de l'état relatif `(r0, v0)` autour de `mu`.
pub fn hyperbola(mu: f64, r0: [f64; 3], v0: [f64; 3]) -> (f64, f64, f64) {
    let (r, h) = (norm(r0), norm(cross(r0, v0)));
    let energy = 0.5 * norm(v0) * norm(v0) - mu / r;
    assert!(energy > 0.0, "orbite non liée exigée");
    let a = mu / (2.0 * energy);
    let e = (1.0 + 2.0 * energy * h * h / (mu * mu)).sqrt();
    (a, e, (mu / (a * a * a)).sqrt())
}

pub fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// Temps (s) depuis l'état initial (en approche) jusqu'au premier passage à `radius_m` ; `None` si le périastre est
/// au-dessus.
pub fn analytic_contact_time_s(mu: f64, r0: [f64; 3], v0: [f64; 3], radius_m: f64) -> Option<f64> {
    let (a, e, n) = hyperbola(mu, r0, v0);
    if a * (e - 1.0) >= radius_m {
        return None;
    }
    let since_periapsis = |r: f64| {
        let big_f = -acosh((1.0 + r / a) / e);
        (e * sinh(big_f) - big_f) / n
    };
    Some(since_periapsis(radius_m) - since_periapsis(norm(r0)))
}

/// Distance au centre à `t` s de l'état initial (hyperbole, anomalie hyperbolique par Newton).
pub fn analytic_radius_m(mu: f64, r0: [f64; 3], v0: [f64; 3], t_s: f64) -> f64 {
    let (a, e, n) = hyperbola(mu, r0, v0);
    let tau0 = {
        let big_f = -acosh((1.0 + norm(r0) / a) / e);
        (e * sinh(big_f) - big_f) / n
    };
    let m = n * (tau0 + t_s);
    let mut big_f = asinh(m / e);
    for _ in 0..200 {
        let g = e * sinh(big_f) - big_f - m;
        big_f -= g / (e * cosh(big_f) - 1.0);
    }
    a * (e * cosh(big_f) - 1.0)
}

/// Particule à 20 km/s vers un corps à l'origine : départ à `distance_m` sur -x, décalée de `offset_m` en y.
pub fn inbound(distance_m: f64, offset_m: f64, speed_m_per_s: f64) -> ([f64; 3], [f64; 3]) {
    ([-distance_m, offset_m, 0.0], [speed_m_per_s, 0.0, 0.0])
}

pub fn capture_radius_m(mu: f64, radius_m: f64, speed_m_per_s: f64) -> f64 {
    radius_m * (1.0 + 2.0 * mu / (radius_m * speed_m_per_s * speed_m_per_s)).sqrt()
}

pub type Outcome = (Vec<TestMassContact>, Vec<[u64; 6]>);

pub fn outcome(prop: &TestMassPropagator) -> Outcome {
    let states = (0..prop.len())
        .map(|i| {
            let (x, v) = prop.validated_state(i);
            let (a, b) = (bits3(x), bits3(v));
            [a[0], a[1], a[2], b[0], b[1], b[2]]
        })
        .collect();
    (prop.contacts(), states)
}
