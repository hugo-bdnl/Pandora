//! Aide partagée de `p5b_physics.rs` et `p5b_physics_t16.rs`.

#![allow(dead_code, unused_imports)]

use super::p5a_common;
use super::support;

pub use p5a_common::{Fixture, region_build, t0};
pub use pandora_model::{DynamicsRole, ObjectId, StateVector};
pub use pandora_sim::constants::{AU_M, DAY_S, GM_SUN_M3_PER_S2, JULIAN_YEAR_S};
pub use pandora_sim::det_math::{cos, sin};
pub use pandora_sim::{
    BodyState, ForceKernel, ForceModel, Ias15, Ias15Config, Integrator, State, elements_from_state,
    state_from_elements, test_mass_dt_max_s,
};
pub use pandora_world::region::nbody::{NBodyRegion, default_step_params};
pub use pandora_world::region::{MassiveEdit, Occurrence, RegionPropagator};
pub use pandora_world::world::{RegionBody, RegionBuild};

pub const T_E_DAYS: f64 = 137.3;

pub fn t_e() -> f64 {
    t0() + T_E_DAYS * DAY_S
}

pub fn region_with(build: &RegionBuild, solar_1pn: bool) -> NBodyRegion<Ias15> {
    NBodyRegion::new(
        build,
        Ias15::new(Ias15Config::default()).unwrap(),
        ForceModel {
            kernel: ForceKernel::Pairwise,
            solar_1pn,
        },
        default_step_params(build.grid_epoch_tdb_s, pandora_sim::constants::DEFAULT_EPS),
        1,
    )
    .expect("région")
}

pub fn massive_only(build: &RegionBuild) -> RegionBuild {
    RegionBuild {
        non_gravity: Vec::new(),
        flat_planets: Default::default(),
        zonal: None,
        systems: None,
        bodies: build
            .bodies
            .iter()
            .filter(|b| b.role == DynamicsRole::Massive)
            .cloned()
            .collect(),
        ..build.clone()
    }
}

// -------------------------------------------------------------------------- population synthétique de masses-tests

/// Orbite képlérienne héliocentrique (position, vitesse) : éléments classiques, anomalie moyenne `m`.
pub fn orbit(mu: f64, a: f64, e: f64, inc: f64, om: f64, w: f64, m: f64) -> (V, V) {
    let mut ea = m;
    for _ in 0..50 {
        ea -= (ea - e * sin(ea) - m) / (1.0 - e * cos(ea));
    }
    let (c, s) = (cos(ea), sin(ea));
    let (x, y) = (a * (c - e), a * (1.0 - e * e).sqrt() * s);
    let n = (mu / (a * a * a)).sqrt();
    let d = 1.0 - e * c;
    let (vx, vy) = (-a * n * s / d, a * n * (1.0 - e * e).sqrt() * c / d);
    let (cw, sw, co, so, ci, si) = (cos(w), sin(w), cos(om), sin(om), cos(inc), sin(inc));
    let rot = |x: f64, y: f64| -> V {
        let (x1, y1) = (cw * x - sw * y, sw * x + cw * y);
        let y2 = ci * y1;
        [co * x1 - so * y2, so * x1 + co * y2, si * y1]
    };
    (rot(x, y), rot(vx, vy))
}

pub struct Lcg(u64);

impl Lcg {
    pub fn next_f64(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 11) as f64 / (1_u64 << 53) as f64
    }
}

/// Les 40 masses-tests de la mesure du § 6.3 : 20 de la ceinture, 8 de Kuiper, 12 croiseuses de Mars (générateur
/// congruentiel de Knuth, graine 12345), autour du Soleil `sun`. Elles n'ont pas de rencontre proche : c'est le domaine de
/// `TOL-50` et `TOL-53`. (L'échantillon réel de 18 objets contient un géocroiseur dont les rencontres amplifient toute
/// perturbation de l'ordre de l'ulp : 1,1e2 m à + 10 ans pour une coupe neutre, hors de ce domaine.)
// 6,28 (et non 2 pi) : même population que la mesure du § 6.3.
#[allow(clippy::approx_constant)]
pub fn synthetic_test_masses(sun: &RegionBody) -> Vec<StateVector> {
    let mu = sun.gm_m3_per_s2;
    let mut r = Lcg(12345);
    (0..40)
        .map(|k| {
            let (a, e, inc) = if k < 20 {
                (
                    2.2 + 1.1 * r.next_f64(),
                    0.25 * r.next_f64(),
                    0.3 * r.next_f64(),
                )
            } else if k < 28 {
                (
                    39.0 + 6.0 * r.next_f64(),
                    0.2 * r.next_f64(),
                    0.3 * r.next_f64(),
                )
            } else {
                let a = 1.8 + 0.8 * r.next_f64();
                let q = 1.3 + 0.3 * r.next_f64();
                (a, 1.0 - q / a, 0.3 * r.next_f64())
            };
            let (om, w, m) = (
                6.28 * r.next_f64(),
                6.28 * r.next_f64(),
                6.28 * r.next_f64(),
            );
            let (x, v) = orbit(mu, a * AU_M, e, inc, om, w, m);
            StateVector {
                position_m: std::array::from_fn(|c| x[c] + sun.state.position_m[c]),
                velocity_m_per_s: std::array::from_fn(|c| v[c] + sun.state.velocity_m_per_s[c]),
            }
        })
        .collect()
}

/// Les 14 corps massifs de la scène et les 40 masses-tests synthétiques.
pub fn synthetic_build(build: &RegionBuild) -> RegionBuild {
    let mut out = massive_only(build);
    let tms = synthetic_test_masses(&out.bodies[0]);
    for (j, state) in tms.into_iter().enumerate() {
        out.bodies.push(RegionBody {
            id: ObjectId(1000 + j as u64),
            role: DynamicsRole::TestMass,
            state,
            gm_m3_per_s2: 0.0,
            radius_m: 0.0,
        });
    }
    out
}

// ------------------------------------------------------------------------------------------ invariants (poids GM)

pub type V = [f64; 3];

pub fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
pub fn norm(a: V) -> f64 {
    dot(a, a).sqrt()
}

/// `E = ½ Σ μ v² − Σ_{i<j} μ_i μ_j / r_ij`, `L = Σ μ r × v`, `P = Σ μ v`, `M = Σ μ`, `R = Σ μ r / M`, `Σ|μ v|`.
pub struct Invariants {
    pub e: f64,
    pub l: V,
    pub p: V,
    pub mass: f64,
    pub r_bary: V,
    pub abs_p: f64,
}

pub fn invariants(b: &[BodyState]) -> Invariants {
    let (mut e, mut l, mut p, mut m, mut r, mut abs_p) =
        (0.0, [0.0; 3], [0.0; 3], 0.0, [0.0; 3], 0.0);
    for i in 0..b.len() {
        let mu = b[i].gm_m3_per_s2;
        e += 0.5 * mu * dot(b[i].velocity_m_per_s, b[i].velocity_m_per_s);
        let c = cross(b[i].position_m, b[i].velocity_m_per_s);
        for k in 0..3 {
            l[k] += mu * c[k];
            p[k] += mu * b[i].velocity_m_per_s[k];
            r[k] += mu * b[i].position_m[k];
        }
        m += mu;
        abs_p += mu * norm(b[i].velocity_m_per_s);
        for j in i + 1..b.len() {
            e -= mu * b[j].gm_m3_per_s2 / norm(sub(b[i].position_m, b[j].position_m));
        }
    }
    Invariants {
        e,
        l,
        p,
        mass: m,
        r_bary: [r[0] / m, r[1] / m, r[2] / m],
        abs_p,
    }
}

/// Saut attendu par la spec § 4.1 : retrait du corps `k` (`delta_mu = None`) ou GM changé de `delta_mu`.
pub fn expected_jump(b: &[BodyState], k: usize, delta_mu: Option<f64>) -> (f64, V, V) {
    let mu = b[k].gm_m3_per_s2;
    let (x, v) = (b[k].position_m, b[k].velocity_m_per_s);
    let u: f64 = (0..b.len())
        .filter(|j| *j != k)
        .map(|j| b[j].gm_m3_per_s2 / norm(sub(x, b[j].position_m)))
        .sum();
    let c = cross(x, v);
    match delta_mu {
        None => (
            -0.5 * mu * dot(v, v) + mu * u,
            c.map(|c| -mu * c),
            v.map(|v| -mu * v),
        ),
        Some(d) => (
            0.5 * d * dot(v, v) - d * u,
            c.map(|c| d * c),
            v.map(|v| d * v),
        ),
    }
}

#[derive(Clone, Copy)]
pub enum Event {
    Remove(usize),
    Gm(usize, f64),
}

/// Les 7 événements du tableau du § 4.2.
pub fn seven() -> [(&'static str, Event); 7] {
    [
        ("retrait de Jupiter", Event::Remove(6)),
        ("retrait de la Terre", Event::Remove(3)),
        ("retrait de la Lune", Event::Remove(4)),
        ("retrait du Soleil", Event::Remove(0)),
        ("Jupiter x 2", Event::Gm(6, 2.0)),
        ("Soleil x 0,75", Event::Gm(0, 0.75)),
        ("Soleil x 1,5", Event::Gm(0, 1.5)),
    ]
}

pub fn edit_of(ev: Event, build: &RegionBuild) -> MassiveEdit {
    match ev {
        Event::Remove(local) => MassiveEdit::Remove { local },
        Event::Gm(local, f) => MassiveEdit::SetGm {
            local,
            gm_m3_per_s2: f * build.bodies[local].gm_m3_per_s2,
        },
    }
}

/// État coupé à `t_e` (sans événement), exact.
pub fn cut_massive(build: &RegionBuild) -> State {
    let mut r = region_with(build, true);
    r.advance_to(t_e()).unwrap();
    r.hard_sync(t_e(), false).unwrap();
    r.massive().state()
}
