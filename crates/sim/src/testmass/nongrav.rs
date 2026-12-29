//! Force non gravitationnelle d'un visiteur interstellaire réel (lot A5a d'E2.2a ;
//! `docs/physics/evenements-astres.md` § 3.1, loi de Marsden et al. telle que le JPL la publie) :
//!
//! `a = g(r') [A1 r̂ + A2 t̂ + A3 n̂]`, `n̂ = (r×v)/|r×v|`, `t̂ = n̂×r̂`, `r` héliocentrique à l'instant ;
//! `g(x) = ALN (x/R0)^-NM (1 + (x/R0)^NN)^-NK` ; `r' = |r(t - DT)|` à deux corps depuis l'état courant.
//!
//! Les constantes gardent les unités du JPL (au, jour) ; la conversion est faite ici seulement.

use crate::constants::{AU_M, DAY_S};
use crate::det_math::pow;
use crate::hyperbola::universal_position;

/// Bornes d'une force relue d'un fichier : le JPL publie des retards de quelques dizaines de jours et trois visiteurs sont
/// connus. Au-delà, un fichier forgé rendrait le rejeu trop lent (EF-31b).
pub const MAX_ABS_DT_D: f64 = 1_000.0;
pub const MAX_NON_GRAVITY_FORCES: usize = 16;

/// Constantes publiées d'une solution d'orbite.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NonGravLaw {
    pub a1_au_per_d2: f64,
    pub a2_au_per_d2: f64,
    pub a3_au_per_d2: f64,
    /// Retard de la force, jours : positif, elle suit la distance qu'avait l'objet `DT` plus tôt.
    pub dt_d: f64,
    pub aln: f64,
    pub nm: f64,
    pub nn: f64,
    pub nk: f64,
    pub r0_au: f64,
}

/// La loi d'une particule et le facteur `L/L☉` du Soleil (convention du § 3.1 ; 0 : aucune force).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NonGravity {
    pub law: NonGravLaw,
    pub scale: f64,
}

fn norm(a: [f64; 3]) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

impl NonGravity {
    /// Valeurs finies, `R0 > 0`, facteur `>= 0`.
    pub fn is_valid(&self) -> bool {
        let l = &self.law;
        [
            l.a1_au_per_d2,
            l.a2_au_per_d2,
            l.a3_au_per_d2,
            l.dt_d,
            l.aln,
            l.nm,
            l.nn,
            l.nk,
            l.r0_au,
            self.scale,
        ]
        .iter()
        .all(|v| v.is_finite())
            && l.dt_d.abs() <= MAX_ABS_DT_D
            && l.r0_au > 0.0
            && self.scale >= 0.0
    }

    /// Accélération (m/s²) depuis l'état héliocentrique `(r, v)` ; `mu_sun` sert au seul retard `DT`.
    pub fn acceleration_m_per_s2(&self, r: [f64; 3], v: [f64; 3], mu_sun: f64) -> [f64; 3] {
        let l = &self.law;
        let distance = norm(r);
        if self.scale == 0.0 || distance.is_nan() || distance <= 0.0 {
            return [0.0; 3];
        }
        let seen = if l.dt_d == 0.0 || mu_sun.is_nan() || mu_sun <= 0.0 {
            distance
        } else {
            norm(universal_position(r, v, mu_sun, -l.dt_d * DAY_S))
        };
        let x = seen / (AU_M * l.r0_au);
        let mut g = l.aln * pow(x, -l.nm);
        if l.nk != 0.0 {
            g *= pow(1.0 + pow(x, l.nn), -l.nk);
        }
        let k = g * self.scale * (AU_M / (DAY_S * DAY_S));
        let radial = [r[0] / distance, r[1] / distance, r[2] / distance];
        let h = cross(r, v);
        let h_norm = norm(h);
        let normal = if h_norm > 0.0 {
            [h[0] / h_norm, h[1] / h_norm, h[2] / h_norm]
        } else {
            [0.0; 3]
        };
        let transverse = cross(normal, radial);
        std::array::from_fn(|c| {
            k * (l.a1_au_per_d2 * radial[c]
                + l.a2_au_per_d2 * transverse[c]
                + l.a3_au_per_d2 * normal[c])
        })
    }
}
