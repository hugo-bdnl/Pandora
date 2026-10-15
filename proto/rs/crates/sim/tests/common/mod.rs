//! Aides communes aux tests de `sim` : chemins des données partagées, invariants, solution de Kepler.
//!
//! Les références (Horizons, TS) viennent de `proto/shared/` (lecture seule) ; rien n'est produit par le simulateur
//! (skill physics-validation : « jamais de donnée de référence régénérée depuis le simulateur »).
#![allow(dead_code)]

use std::path::PathBuf;

use pandora_sim::constants::JULIAN_YEAR_S;
use pandora_sim::det_math::{cos, sin};
use pandora_sim::{Ias15, Ias15Config, Scene, State, load_scene};
use serde_json::Value;

/// Chemin d'un fichier de `proto/shared/`.
pub fn shared(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../shared")
        .join(rel)
}

pub fn r1_scene() -> Scene {
    load_scene(&shared("data/scenes/r1-massive.json")).expect("r1-massive.json")
}

pub fn json(rel: &str) -> Value {
    let text = std::fs::read_to_string(shared(rel)).expect("fichier partagé");
    serde_json::from_str(&text).expect("JSON valide")
}

pub fn integrator(pn: bool) -> Ias15 {
    Ias15::new(Ias15Config {
        pn,
        ..Ias15Config::default()
    })
    .expect("configuration valide")
}

pub fn started(state: &State, pn: bool) -> Ias15 {
    let mut it = integrator(pn);
    it.reset(state).expect("état initial valide");
    it
}

/// Instant T0 + k années juliennes (convention de la référence TS : `epoch + k * JULIAN_YEAR_S`).
pub fn year(scene: &Scene, k: f64) -> f64 {
    scene.epoch_tdb_s + k * JULIAN_YEAR_S
}

/// Position et vitesse par sortie dense du pas naturel qui contient `t` (la suite de pas n'est jamais coupée).
pub fn dense_at(it: &mut Ias15, t: f64, n: usize) -> (Vec<[f64; 3]>, Vec<[f64; 3]>) {
    it.advance_past(t).expect("avance");
    let (mut p, mut v) = (vec![[0.0; 3]; n], vec![[0.0; 3]; n]);
    it.dense_output_into(t, &mut p, &mut v)
        .expect("sortie dense");
    (p, v)
}

pub fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    let (dx, dy, dz) = (a[0] - b[0], a[1] - b[1], a[2] - b[2]);
    (dx * dx + dy * dy + dz * dz).sqrt()
}

/// Somme de Neumaier (comme `CompensatedSum` des tests TS) : l'arrondi côté test reste très en dessous des seuils.
#[derive(Default)]
pub struct NeumaierSum {
    sum: f64,
    c: f64,
}

impl NeumaierSum {
    pub fn add(&mut self, x: f64) {
        let t = self.sum + x;
        self.c += if self.sum.abs() >= x.abs() {
            self.sum - t + x
        } else {
            x - t + self.sum
        };
        self.sum = t;
    }
    pub fn value(&self) -> f64 {
        self.sum + self.c
    }
}

pub struct Invariants {
    pub energy: f64,
    pub angular_momentum: [f64; 3],
    pub momentum: [f64; 3],
    pub momentum_scale: f64,
    pub total_mu: f64,
    pub barycentre_m: [f64; 3],
}

/// Invariants de l'état, pondérés par GM : E/G = sum 1/2 mu v^2 - sum_{i<j} mu_i mu_j / r_ij (G se simplifie).
pub fn invariants(state: &State) -> Invariants {
    let b = &state.bodies;
    let mut kinetic = NeumaierSum::default();
    let mut potential = NeumaierSum::default();
    let mut l: [NeumaierSum; 3] = Default::default();
    let mut p: [NeumaierSum; 3] = Default::default();
    let mut r: [NeumaierSum; 3] = Default::default();
    let mut scale = NeumaierSum::default();
    let mut total = NeumaierSum::default();
    for (i, bi) in b.iter().enumerate() {
        let (mu, x, v) = (bi.gm_m3_per_s2, bi.position_m, bi.velocity_m_per_s);
        kinetic.add(0.5 * mu * (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]));
        l[0].add(mu * (x[1] * v[2] - x[2] * v[1]));
        l[1].add(mu * (x[2] * v[0] - x[0] * v[2]));
        l[2].add(mu * (x[0] * v[1] - x[1] * v[0]));
        for c in 0..3 {
            p[c].add(mu * v[c]);
            r[c].add(mu * x[c]);
        }
        scale.add(mu * (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt());
        total.add(mu);
        for bj in &b[i + 1..] {
            let d = dist(x, bj.position_m);
            potential.add(-mu * bj.gm_m3_per_s2 / d);
        }
    }
    let total_mu = total.value();
    Invariants {
        energy: kinetic.value() + potential.value(),
        angular_momentum: [l[0].value(), l[1].value(), l[2].value()],
        momentum: [p[0].value(), p[1].value(), p[2].value()],
        momentum_scale: scale.value(),
        total_mu,
        barycentre_m: [
            r[0].value() / total_mu,
            r[1].value() / total_mu,
            r[2].value() / total_mu,
        ],
    }
}

pub fn norm(v: [f64; 3]) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

pub fn diff_norm(a: [f64; 3], b: [f64; 3]) -> f64 {
    norm([a[0] - b[0], a[1] - b[1], a[2] - b[2]])
}

// ---------------------------------------------------------------------------------------------------------
// Kepler analytique (formules de manuel, indépendantes de l'intégrateur ; mu = GM en m^3/s^2)
// ---------------------------------------------------------------------------------------------------------

/// Résout E - e sin E = M par Newton, arrêt à |dE| < 1e-15 (validation.md).
pub fn solve_kepler(mean_anomaly: f64, e: f64) -> f64 {
    let two_pi = 2.0 * std::f64::consts::PI;
    let mut m = mean_anomaly % two_pi;
    if m < 0.0 {
        m += two_pi;
    }
    let mut ecc = if e < 0.8 { m } else { std::f64::consts::PI };
    for _ in 0..100 {
        let d = (ecc - e * sin(ecc) - m) / (1.0 - e * cos(ecc));
        ecc -= d;
        if d.abs() < 1e-15 {
            return ecc;
        }
    }
    panic!("l'équation de Kepler n'a pas convergé");
}

/// Rotation Rz(raan) Rx(inc) Rz(arg_peri), ligne par ligne.
pub fn rotation(raan: f64, inc: f64, arg_peri: f64) -> [f64; 9] {
    let (co, so) = (cos(raan), sin(raan));
    let (ci, si) = (cos(inc), sin(inc));
    let (cw, sw) = (cos(arg_peri), sin(arg_peri));
    [
        co * cw - so * sw * ci,
        -co * sw - so * cw * ci,
        so * si,
        so * cw + co * sw * ci,
        -so * sw + co * cw * ci,
        -co * si,
        sw * si,
        cw * si,
        ci,
    ]
}

fn rotate(m: &[f64; 9], v: [f64; 3]) -> [f64; 3] {
    [
        m[0] * v[0] + m[1] * v[1] + m[2] * v[2],
        m[3] * v[0] + m[4] * v[1] + m[5] * v[2],
        m[6] * v[0] + m[7] * v[1] + m[8] * v[2],
    ]
}

pub struct KeplerOrbit {
    pub mu: f64,
    pub a: f64,
    pub e: f64,
    pub mean_anomaly_at_epoch: f64,
    pub rotation: [f64; 9],
}

impl KeplerOrbit {
    pub fn period_s(&self) -> f64 {
        2.0 * std::f64::consts::PI * (self.a * self.a * self.a / self.mu).sqrt()
    }

    /// (position, vitesse) inertielles relatives au primaire à `t_s` après l'époque de l'orbite.
    pub fn state(&self, t_s: f64) -> ([f64; 3], [f64; 3]) {
        let (a, e) = (self.a, self.e);
        // Réduire la phase modulo une période avant de la convertir en angle (précision de phase ~1e-16).
        let cycles = t_s / self.period_s();
        let phase = cycles - cycles.floor();
        let m = self.mean_anomaly_at_epoch + 2.0 * std::f64::consts::PI * phase;
        let ecc = solve_kepler(m, e);
        let (ce, se) = (cos(ecc), sin(ecc));
        let b = a * (1.0 - e * e).sqrt();
        let n = (self.mu / (a * a * a)).sqrt();
        let edot = n / (1.0 - e * ce);
        (
            rotate(&self.rotation, [a * (ce - e), b * se, 0.0]),
            rotate(&self.rotation, [-a * se * edot, b * ce * edot, 0.0]),
        )
    }
}
