//! Plafond local des paires (evenements-corps-massifs.md § 6.4, D165) : avec une étoile compagne, chaque sous-pas de
//! masse-test respecte en plus le terme D61 évalué à la séparation COURANTE de chaque couple massif.
//!
//! - Au polynôme massif ajouté à l'anneau : [`polynomial_pair_cap_s`], sur les positions à son DÉBUT (infini sans
//!   compagne : rien ne change, au bit près).
//! - Au début d'une propagation `[lo, hi]` : [`PairCaps`], table des plafonds des polynômes du tronçon, partagée en
//!   lecture par toutes les masses-tests. Les polynômes finis avant `lo` ou commencés à `hi` ou après sont ignorés : le
//!   résultat ne dépend pas de ce que l'anneau contient de plus.
//! - Au sous-pas : [`PairCaps::level`], fonction de `(t, niveau)` seuls.

// `!(x > y)` : volontairement sensible au NaN.
#![allow(clippy::neg_cmp_op_on_partial_ord)]

use crate::constants::AU_M;
use crate::det_math;
use crate::step_polynomial::StepPolynomial;

use super::blocks::{Direction, level_step_s, step_end_rel_s};
use super::dt_max::{
    DT_MAX_ERROR_EXPONENT, DT_MAX_NEGLIGIBLE_AMPLITUDE_M, DT_MAX_PAIR_REFERENCE_XI_M,
    DT_MAX_PERICENTRE_EXPONENT, DT_MAX_PERIOD_DIVISOR, DT_MAX_REFERENCE_AMPLITUDE_M,
    DT_MAX_REFERENCE_ECCENTRICITY, is_companion,
};
use super::ring::PolynomialRing;

/// Niveau le plus profond que le plafond local impose : pas minimal `dt_max / 2^14` (§ 6.4). PRS23 et le limiteur de
/// rencontre peuvent descendre plus bas.
pub const PAIR_CAP_LEVEL_MAX: u32 = 14;

/// Tolérance sur les bornes d'un tronçon, s : un polynôme qui finit sur son début (ou commence sur sa fin) à un arrondi
/// près est hors du tronçon.
const SEGMENT_TOLERANCE_S: f64 = 1.0e-3;

/// Terme d'un couple `(i, k)` à la séparation `rho`, s ; infini si négligeable.
fn pair_cap_s(gm: &[f64], primary: Option<usize>, i: usize, k: usize, rho2: f64, norm: f64) -> f64 {
    let rho = rho2.sqrt();
    let mu = gm[i] + gm[k];
    let period_term_s = std::f64::consts::TAU * (rho2 * rho / mu).sqrt() / DT_MAX_PERIOD_DIVISOR;
    let exponent = 1.0 / DT_MAX_ERROR_EXPONENT;
    match primary {
        Some(p) if p == i || p == k => {
            let j = if p == i { k } else { i };
            let amplitude_m = gm[j] / gm[p] * rho;
            if !(amplitude_m > DT_MAX_NEGLIGIBLE_AMPLITUDE_M) {
                return f64::INFINITY;
            }
            let factor = det_math::pow(DT_MAX_REFERENCE_AMPLITUDE_M / amplitude_m, exponent);
            period_term_s * factor.min(1.0) / norm
        }
        _ => {
            let x = rho / AU_M;
            let x2 = x * x;
            let xi_m = (gm[i] * gm[k] / (mu * mu)) * rho * (x2 * x2);
            period_term_s * det_math::pow(DT_MAX_PAIR_REFERENCE_XI_M / xi_m, exponent)
        }
    }
}

/// Plafond local d'un polynôme massif, s : minimum sur tous les couples de GM > 0, aux positions de son début. Infini
/// sans étoile compagne.
pub(super) fn polynomial_pair_cap_s(
    poly: &StepPolynomial,
    gm_m3_per_s2: &[f64],
    primary: Option<usize>,
) -> f64 {
    let n = gm_m3_per_s2.len();
    let primary = primary.filter(|&p| gm_m3_per_s2.get(p).is_some_and(|g| *g > 0.0));
    let companion = (0..n).any(|j| is_companion(j, gm_m3_per_s2[j], primary));
    if !companion || poly.position_m.len() < 3 * n {
        return f64::INFINITY;
    }
    // Normalisation `(1 - e_M)^1,5` des couples du primaire : celle de `F`.
    let norm = det_math::pow(
        1.0 - DT_MAX_REFERENCE_ECCENTRICITY,
        DT_MAX_PERICENTRE_EXPONENT,
    );
    let x = &poly.position_m;
    let mut best = f64::INFINITY;
    for i in 0..n {
        for k in (i + 1)..n {
            if !(gm_m3_per_s2[i] > 0.0 && gm_m3_per_s2[k] > 0.0) {
                continue;
            }
            let d: [f64; 3] = std::array::from_fn(|c| x[3 * k + c] - x[3 * i + c]);
            let rho2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
            // `min` ignore un NaN.
            best = best.min(pair_cap_s(gm_m3_per_s2, primary, i, k, rho2, norm));
        }
    }
    best
}

/// Plafonds des polynômes d'un tronçon (temps relatifs à `t_g`), avec arbre des minima.
#[derive(Debug, Clone)]
pub struct PairCaps {
    start_rel_s: Vec<f64>,
    end_rel_s: Vec<f64>,
    /// Arbre des minima : feuilles à `n..2 n`.
    tree: Vec<f64>,
}

impl PairCaps {
    /// Table du tronçon entre `from_rel_s` et `to_rel_s` (dans un sens ou l'autre). `None` si aucun polynôme du tronçon
    /// n'a de plafond (scène sans compagne) : le choix du niveau est alors celui d'avant.
    pub(super) fn build(
        ring: &PolynomialRing,
        grid_origin_tdb_s: f64,
        from_rel_s: f64,
        to_rel_s: f64,
    ) -> Option<Self> {
        let (lo, hi) = (from_rel_s.min(to_rel_s), from_rel_s.max(to_rel_s));
        let (mut start_rel_s, mut end_rel_s, mut caps) = (Vec::new(), Vec::new(), Vec::new());
        let mut any = false;
        for entry in (0..ring.len()).filter_map(|k| ring.entry(k)) {
            let a = entry.poly.t0_tdb_s - grid_origin_tdb_s;
            let b = a + entry.poly.dt_s;
            if b <= lo + SEGMENT_TOLERANCE_S || a >= hi - SEGMENT_TOLERANCE_S {
                continue;
            }
            any |= entry.pair_cap_s < f64::INFINITY;
            start_rel_s.push(a);
            end_rel_s.push(b);
            caps.push(entry.pair_cap_s);
        }
        if !any {
            return None;
        }
        let n = caps.len();
        let mut tree = vec![f64::INFINITY; n];
        tree.extend(caps);
        for i in (1..n).rev() {
            tree[i] = tree[2 * i].min(tree[2 * i + 1]);
        }
        Some(Self {
            start_rel_s,
            end_rel_s,
            tree,
        })
    }

    /// Plus petit plafond des polynômes qui touchent l'intervalle ouvert `]from, to[`, s.
    fn min_over_s(&self, from_rel_s: f64, to_rel_s: f64) -> f64 {
        let n = self.start_rel_s.len();
        let mut first = self.end_rel_s.partition_point(|&b| b <= from_rel_s) + n;
        let mut last = self.start_rel_s.partition_point(|&a| a < to_rel_s) + n;
        let mut best = f64::INFINITY;
        while first < last {
            if first & 1 == 1 {
                best = best.min(self.tree[first]);
                first += 1;
            }
            if last & 1 == 1 {
                last -= 1;
                best = best.min(self.tree[last]);
            }
            first >>= 1;
            last >>= 1;
        }
        best
    }

    /// Plus petit niveau `>= level` dont le pas tient sous les plafonds de toute la cellule de grille de ce niveau qui
    /// contient `t_rel_s` (au plus [`PAIR_CAP_LEVEL_MAX`] et `level_max` ; un `level` plus profond est gardé).
    pub(super) fn level(
        &self,
        t_rel_s: f64,
        dt_max_s: f64,
        mut level: u32,
        level_max: u32,
        dir: Direction,
    ) -> u32 {
        while level < PAIR_CAP_LEVEL_MAX.min(level_max) {
            let dt = level_step_s(dt_max_s, level);
            let end = step_end_rel_s(t_rel_s, dt, dir);
            let (from, to) = match dir {
                Direction::Forward => (end - dt, end),
                Direction::Backward => (end, end + dt),
            };
            if !(dt > self.min_over_s(from, to)) {
                break;
            }
            level += 1;
        }
        level
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::DAY_S;

    const DT_MAX: f64 = 32.0 * DAY_S;

    /// Anneau d'un corps : polynômes contigus `(fin en jours, plafond en jours)` depuis -32 j.
    fn ring(spans: &[(f64, f64)]) -> PolynomialRing {
        let mut ring = PolynomialRing::new(1);
        let mut start = -32.0;
        for &(end, cap) in spans {
            let mut p = StepPolynomial::zeroed(3);
            p.t0_tdb_s = start * DAY_S;
            p.dt_s = (end - start) * DAY_S;
            p.t1_tdb_s = end * DAY_S;
            ring.push_capped(&p, vec![[0.0; 3]], cap * DAY_S)
                .expect("anneau");
            start = end;
        }
        ring
    }

    fn one_tight_polynomial() -> PolynomialRing {
        let inf = f64::INFINITY;
        ring(&[(20.0, inf), (20.1, 1.0), (64.0, inf)])
    }

    fn step_days(caps: &PairCaps, t_days: f64, dir: Direction) -> f64 {
        let level = caps.level(t_days * DAY_S, DT_MAX, 0, 31, dir);
        level_step_s(DT_MAX, level) / DAY_S
    }

    /// T19 (b).
    #[test]
    fn t19_b_the_level_never_steps_over_a_tight_polynomial() {
        let ring = one_tight_polynomial();
        let caps = PairCaps::build(&ring, 0.0, 0.0, 32.0 * DAY_S).expect("plafonds");
        for (t, expected) in [
            (0.0, 16.0),
            (16.0, 4.0),
            (20.0, 1.0),
            (21.0, 1.0),
            (22.0, 2.0),
        ] {
            assert_eq!(
                step_days(&caps, t, Direction::Forward),
                expected,
                "t = {t} j"
            );
        }
        // PRS23 plus profond que le plafond : conservé.
        assert_eq!(
            caps.level(20.0 * DAY_S, DT_MAX, 9, 31, Direction::Forward),
            9
        );
    }

    #[test]
    fn t19_b_backward_steps_use_the_cell_behind_them() {
        let ring = one_tight_polynomial();
        let caps = PairCaps::build(&ring, 0.0, 32.0 * DAY_S, 0.0).expect("plafonds");
        for (t, expected) in [
            (32.0, 8.0),
            (24.0, 2.0),
            (22.0, 1.0),
            (20.0, 4.0),
            (16.0, 16.0),
        ] {
            assert_eq!(
                step_days(&caps, t, Direction::Backward),
                expected,
                "t = {t} j"
            );
        }
    }

    #[test]
    fn t19_b_polynomials_outside_the_segment_are_ignored() {
        let ring = one_tight_polynomial();
        // Tronçon coupé à 19 j, ou commencé à 20,1 j : le polynôme serré n'en fait pas partie.
        assert!(PairCaps::build(&ring, 0.0, 0.0, 19.0 * DAY_S).is_none());
        assert!(PairCaps::build(&ring, 0.0, 0.0, 20.0 * DAY_S).is_none());
        assert!(PairCaps::build(&ring, 0.0, 20.1 * DAY_S, 32.0 * DAY_S).is_none());
    }

    #[test]
    fn t19_b_infinite_caps_leave_the_level_alone_and_the_deepest_cap_level_is_14() {
        let inf = f64::INFINITY;
        assert!(PairCaps::build(&ring(&[(64.0, inf)]), 0.0, 0.0, 32.0 * DAY_S).is_none());
        let caps =
            PairCaps::build(&ring(&[(64.0, 1.0e-9)]), 0.0, 0.0, 32.0 * DAY_S).expect("plafonds");
        assert_eq!(caps.level(0.0, DT_MAX, 0, 31, Direction::Forward), 14);
        assert_eq!(caps.level(0.0, DT_MAX, 0, 6, Direction::Forward), 6);
        assert_eq!(caps.level(0.0, DT_MAX, 20, 31, Direction::Forward), 20);
    }
}
