//! Règle de `dt_max` des masses-tests après un événement massif (evenements-corps-massifs.md § 6.3, décision D61).
//!
//! Fonction pure de l'état massif `S'` et de l'indice du primaire : déterministe, recalculée à chaque événement.
//!
//! Grandeurs osculatrices d'un couple `(i, k)` avec `mu = mu_i + mu_k` : lié si `eps = v^2/2 - mu/r < 0`,
//! `a = -mu/(2 eps)`, `e = sqrt(max(0, 1 + 2 eps h^2/mu^2))`, `P = 2 pi sqrt(a^3/mu)`. Facteur de péricentre
//! `F(e) = min(1, (max(0, 1 - e)/(1 - e_M))^1,5)`.
//!
//! - Terme du primaire, pour chaque corps `j` lié à lui avec `A_j = (mu_j/mu_p) a > 1 km` :
//!   `C_j = P/2,7 * min(1, (10 km/A_j)^(1/8,5)) * F(e)`.
//! - Terme des paires liées hors primaire (sans primaire : tous les couples), `i < k` :
//!   `xi = (mu_i mu_k/mu^2) a (a/1 au)^4`, `D = P/2,7 * F(e) * (xi_0/xi)^(1/8,5)`, sans plafond ni seuil.
//! - `dt_max = floor_{2^k j}(min(32 j, C_j, D_ik))`, plancher `2^-10 j`.
//!
//! `2,7` remplace `2,75` (31,98 j à Mercure nominal, donc 16 j par arrondi) ; l'exposant `1/8,5` est la loi d'erreur
//! mesurée `~dt^8,5` (§ 2.4) ; `10 km` est l'amplitude nominale de Mercure, où le facteur vaut 1 ; `e_M` normalise `F`
//! (1 à Mercure nominal) ; `xi_0` est calibré sur Terre-Lune (§ 6.3).

// `!(x > y)` : volontairement sensible au NaN.
#![allow(clippy::neg_cmp_op_on_partial_ord)]

use crate::constants::{AU_M, TEST_MASS_DT_MAX_S};
use crate::det_math;
use crate::state::BodyState;

/// Diviseur de la période (`P / 2,7`).
pub const DT_MAX_PERIOD_DIVISOR: f64 = 2.7;
/// Amplitude nominale de Mercure, m : le facteur d'amplitude y vaut 1.
pub const DT_MAX_REFERENCE_AMPLITUDE_M: f64 = 10_000.0;
/// Amplitude en dessous de laquelle un corps ne contraint pas `dt_max`, m.
pub const DT_MAX_NEGLIGIBLE_AMPLITUDE_M: f64 = 1_000.0;
/// Exposant de la loi d'erreur mesurée (`~dt^8,5`).
pub const DT_MAX_ERROR_EXPONENT: f64 = 8.5;
/// Excentricité de référence de Mercure (sans unité) : 0,20563593 à J2000, Standish et Williams (1992), table 1 de JPL
/// *Approximate Positions of the Planets*, arrondie (§ 6.3). Normalisation seule : `F = 1` à Mercure nominal.
pub const DT_MAX_REFERENCE_ECCENTRICITY: f64 = 0.2056;
/// Exposant de `F(e)` (sans unité) : durée du passage au péricentre, `sqrt(r_p^3/mu) = (P/2 pi)(1 - e)^1,5` (§ 6.3).
pub const DT_MAX_PERICENTRE_EXPONENT: f64 = 1.5;
/// Amplitude quadrupolaire de référence `xi_0` des paires liées hors primaire, m : calibrée le 2026-11-10 sur
/// Terre-Lune et Lune x 81 (fenêtre admissible 3,9 à 43 m, § 6.3).
pub const DT_MAX_PAIR_REFERENCE_XI_M: f64 = 10.0;
/// Plus petit `dt_max` rendu : `32 j / 2^15` = 2^-10 j (garde-fou contre une période dégénérée).
pub const DT_MAX_FLOOR_S: f64 = TEST_MASS_DT_MAX_S / 32_768.0;

/// Nombre de réductions de moitié que `floor_power_of_two_days` peut appliquer à 32 j (`DT_MAX_FLOOR_S` = 32 j / 2^15).
pub const DT_MAX_HALVINGS: u32 = 15;

/// `x_s` est une valeur que [`test_mass_dt_max_s`] peut rendre : `32 j / 2^k`, `0 <= k <= 15`, au bit près (les
/// multiples de `2^k j` restent exacts en f64). Contrôle d'un `dt_max` lu dans un fichier : toute autre valeur (non
/// finie, nulle, négative, hors de 84 s à 32 j, pas une puissance de deux de jours) n'a jamais été écrite par le produit.
pub fn is_test_mass_dt_max_s(x_s: f64) -> bool {
    let mut d = TEST_MASS_DT_MAX_S;
    for _ in 0..=DT_MAX_HALVINGS {
        if x_s.to_bits() == d.to_bits() {
            return true;
        }
        d *= 0.5;
    }
    false
}

/// Grandeurs osculatrices d'un couple lié.
struct Osculating {
    a_m: f64,
    e: f64,
    period_s: f64,
    mu_m3_per_s2: f64,
}

/// Plus grande puissance de deux de jours `<= x_s`, plafonnée à 32 j et plancher [`DT_MAX_FLOOR_S`]. Les multiples
/// de `2^k j` restent exacts en f64.
pub(super) fn floor_power_of_two_days(x_s: f64) -> f64 {
    let mut d = TEST_MASS_DT_MAX_S;
    if !(x_s > 0.0) {
        return DT_MAX_FLOOR_S;
    }
    while d > x_s && d > DT_MAX_FLOOR_S {
        d *= 0.5;
    }
    d
}

/// Éléments osculateurs du couple `(i, k)` (`mu = mu_i + mu_k`), ou `None` s'il n'est pas lié (`eps` NaN compris).
fn osc(bodies: &[BodyState], i: usize, k: usize) -> Option<Osculating> {
    let (bi, bk) = (&bodies[i], &bodies[k]);
    let r: [f64; 3] = std::array::from_fn(|c| bk.position_m[c] - bi.position_m[c]);
    let v: [f64; 3] = std::array::from_fn(|c| bk.velocity_m_per_s[c] - bi.velocity_m_per_s[c]);
    let mu = bi.gm_m3_per_s2 + bk.gm_m3_per_s2;
    let d = (r[0] * r[0] + r[1] * r[1] + r[2] * r[2]).sqrt();
    let energy = 0.5 * (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]) - mu / d;
    if !(energy < 0.0) {
        return None;
    }
    let h = [
        r[1] * v[2] - r[2] * v[1],
        r[2] * v[0] - r[0] * v[2],
        r[0] * v[1] - r[1] * v[0],
    ];
    let h2 = h[0] * h[0] + h[1] * h[1] + h[2] * h[2];
    let a = -mu / (2.0 * energy);
    Some(Osculating {
        a_m: a,
        e: (1.0 + 2.0 * energy * h2 / (mu * mu)).max(0.0).sqrt(),
        period_s: std::f64::consts::TAU * (a * a * a / mu).sqrt(),
        mu_m3_per_s2: mu,
    })
}

/// Facteur de péricentre `F(e) = min(1, (max(0, 1 - e)/(1 - e_M))^1,5)`.
pub(super) fn pericentre_factor(e: f64) -> f64 {
    let ratio = (1.0 - e).max(0.0) / (1.0 - DT_MAX_REFERENCE_ECCENTRICITY);
    det_math::pow(ratio, DT_MAX_PERICENTRE_EXPONENT).min(1.0)
}

/// Terme `C_j` du couple `(p, j)` ; `None` si non lié ou d'amplitude négligeable.
fn primary_term_s(bodies: &[BodyState], p: usize, j: usize) -> Option<f64> {
    let o = osc(bodies, p, j)?;
    let amplitude = (bodies[j].gm_m3_per_s2 / bodies[p].gm_m3_per_s2) * o.a_m;
    if !(amplitude > DT_MAX_NEGLIGIBLE_AMPLITUDE_M) {
        return None;
    }
    let factor = det_math::pow(
        DT_MAX_REFERENCE_AMPLITUDE_M / amplitude,
        1.0 / DT_MAX_ERROR_EXPONENT,
    )
    .min(1.0);
    Some(o.period_s / DT_MAX_PERIOD_DIVISOR * factor * pericentre_factor(o.e))
}

/// Terme `D_ik` d'une paire liée hors primaire ; `None` si non liée.
fn pair_term_s(bodies: &[BodyState], i: usize, k: usize) -> Option<f64> {
    let o = osc(bodies, i, k)?;
    let (mu_i, mu_k) = (bodies[i].gm_m3_per_s2, bodies[k].gm_m3_per_s2);
    let x = o.a_m / AU_M;
    let x2 = x * x;
    let xi = (mu_i * mu_k / (o.mu_m3_per_s2 * o.mu_m3_per_s2)) * o.a_m * (x2 * x2);
    let amplitude_factor =
        det_math::pow(DT_MAX_PAIR_REFERENCE_XI_M / xi, 1.0 / DT_MAX_ERROR_EXPONENT);
    Some(o.period_s / DT_MAX_PERIOD_DIVISOR * pericentre_factor(o.e) * amplitude_factor)
}

/// `dt_max` des masses-tests pour le massif `bodies` (primaire d'indice `primary`), s.
pub fn test_mass_dt_max_s(bodies: &[BodyState], primary: Option<usize>) -> f64 {
    let primary = primary.filter(|&p| bodies.get(p).is_some_and(|b| b.gm_m3_per_s2 > 0.0));
    let mut best = TEST_MASS_DT_MAX_S;
    if let Some(p) = primary {
        for j in 0..bodies.len() {
            if j == p || !(bodies[j].gm_m3_per_s2 > 0.0) {
                continue;
            }
            if let Some(c) = primary_term_s(bodies, p, j) {
                best = best.min(c); // `min` ignore un NaN, comme `<`
            }
        }
    }
    for i in 0..bodies.len() {
        for k in (i + 1)..bodies.len() {
            let massive = bodies[i].gm_m3_per_s2 > 0.0 && bodies[k].gm_m3_per_s2 > 0.0;
            if Some(i) == primary || Some(k) == primary || !massive {
                continue;
            }
            if let Some(d) = pair_term_s(bodies, i, k) {
                best = best.min(d); // `min` ignore un NaN, comme `<`
            }
        }
    }
    floor_power_of_two_days(best)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::{AU_M, DAY_S, GM_SUN_M3_PER_S2};

    fn circular(gm_sun: f64, gm: f64, a_m: f64) -> Vec<BodyState> {
        let v = ((gm_sun + gm) / a_m).sqrt();
        vec![
            BodyState {
                position_m: [0.0; 3],
                velocity_m_per_s: [0.0; 3],
                gm_m3_per_s2: gm_sun,
                radius_m: 7.0e8,
            },
            BodyState {
                position_m: [a_m, 0.0, 0.0],
                velocity_m_per_s: [0.0, v, 0.0],
                gm_m3_per_s2: gm,
                radius_m: 2.4e6,
            },
        ]
    }

    const GM_MERCURY: f64 = 2.2031868551400003e13;
    /// Valeur de test, pas une constante physique (evenements-corps-massifs.md § 10.1).
    const MU_T: f64 = 4.0e14;
    const A_M: f64 = 0.387_098 * AU_M;

    fn sun() -> BodyState {
        BodyState {
            position_m: [0.0; 3],
            velocity_m_per_s: [0.0; 3],
            gm_m3_per_s2: GM_SUN_M3_PER_S2,
            radius_m: 7.0e8,
        }
    }

    fn body(position_m: [f64; 3], velocity_m_per_s: [f64; 3], gm: f64) -> BodyState {
        BodyState {
            position_m,
            velocity_m_per_s,
            gm_m3_per_s2: gm,
            radius_m: 1.0e6,
        }
    }

    /// `peri(mu, a, e)` du § 10.1 : péricentre de l'orbite autour du Soleil au repos.
    fn peri(mu: f64, a_m: f64, e: f64) -> Vec<BodyState> {
        let q = a_m * (1.0 - e);
        let v = ((GM_SUN_M3_PER_S2 + mu) * (1.0 + e) / q).sqrt();
        vec![sun(), body([q, 0.0, 0.0], [0.0, v, 0.0], mu)]
    }

    /// `pair(mu1, mu2, s, e)` du § 10.1, avec le Soleil en tête (indices 1 et 2 pour la paire).
    fn pair(mu1: f64, mu2: f64, s_m: f64, e: f64, rel_speed_factor: f64) -> Vec<BodyState> {
        let mu = mu1 + mu2;
        let vb = ((GM_SUN_M3_PER_S2 + mu) / AU_M).sqrt();
        let w = (mu * (1.0 + e) / s_m).sqrt() * rel_speed_factor;
        vec![
            sun(),
            body(
                [AU_M - s_m * mu2 / mu, 0.0, 0.0],
                [0.0, vb - w * mu2 / mu, 0.0],
                mu1,
            ),
            body(
                [AU_M + s_m * mu1 / mu, 0.0, 0.0],
                [0.0, vb + w * mu1 / mu, 0.0],
                mu2,
            ),
        ]
    }

    const MOON_SEPARATION_M: f64 = 3.844e8;

    fn days(bodies: &[BodyState], primary: Option<usize>) -> f64 {
        test_mass_dt_max_s(bodies, primary) / DAY_S
    }

    #[test]
    fn t16_a_the_unit_table_u1_to_u14_is_exact() {
        let m = GM_MERCURY;
        assert_eq!(
            days(&circular(GM_SUN_M3_PER_S2, m, A_M), Some(0)),
            32.0,
            "U1"
        );
        assert_eq!(
            days(&circular(GM_SUN_M3_PER_S2, 100.0 * m, A_M), Some(0)),
            16.0,
            "U2"
        );
        assert_eq!(
            days(&circular(GM_SUN_M3_PER_S2, 1000.0 * m, A_M), Some(0)),
            8.0,
            "U3"
        );
        assert_eq!(days(&peri(m, A_M, 0.2056), Some(0)), 32.0, "U4");
        assert_eq!(days(&peri(m, A_M, 0.6), Some(0)), 8.0, "U5");
        assert_eq!(days(&peri(100.0 * m, A_M, 0.6), Some(0)), 4.0, "U6");
        assert_eq!(
            days(&peri(1.0e18, A_M, 0.999_999), Some(0)),
            1.0 / 1024.0,
            "U7"
        );
        let s = MOON_SEPARATION_M;
        assert_eq!(
            days(&pair(MU_T, MU_T / 81.0, s, 0.0, 1.0), Some(0)),
            32.0,
            "U8"
        );
        assert_eq!(
            days(&pair(MU_T, MU_T / 2.7, s, 0.0, 1.0), Some(0)),
            16.0,
            "U9"
        );
        let u10 = pair(MU_T, MU_T, s, 0.0, 1.0);
        assert_eq!(days(&u10, Some(0)), 16.0, "U10");
        assert_eq!(
            days(&pair(MU_T, MU_T, 0.5 * s, 0.5, 1.0), Some(0)),
            8.0,
            "U11"
        );
        assert_eq!(days(&u10[1..], None), 16.0, "U12");
        let u8 = pair(MU_T, MU_T / 81.0, s, 0.0, 1.0);
        assert_eq!(days(&u8[1..], None), 32.0, "U13");
        assert_eq!(days(&pair(MU_T, MU_T, s, 0.0, 3.0), Some(0)), 32.0, "U14");
    }

    #[test]
    fn nominal_mercury_gives_32_days() {
        let s = circular(GM_SUN_M3_PER_S2, GM_MERCURY, 0.387_098 * AU_M);
        assert_eq!(test_mass_dt_max_s(&s, Some(0)), 32.0 * DAY_S);
    }

    #[test]
    fn heavier_mercury_shortens_the_step_by_powers_of_two() {
        let a = 0.387_098 * AU_M;
        let x100 = test_mass_dt_max_s(&circular(GM_SUN_M3_PER_S2, 100.0 * GM_MERCURY, a), Some(0));
        let x1000 =
            test_mass_dt_max_s(&circular(GM_SUN_M3_PER_S2, 1000.0 * GM_MERCURY, a), Some(0));
        assert_eq!(x100, 16.0 * DAY_S);
        assert_eq!(x1000, 8.0 * DAY_S);
    }

    #[test]
    fn no_primary_or_unbound_or_negligible_bodies_give_the_cap() {
        let s = circular(GM_SUN_M3_PER_S2, GM_MERCURY, 0.387_098 * AU_M);
        // Sans primaire, corps seul : aucun couple (avec deux corps, le couple compte, § 6.3).
        assert_eq!(test_mass_dt_max_s(&s[1..], None), 32.0 * DAY_S);
        // Amplitude de 0,5 km : ne contraint rien, même sur une orbite de 3 jours.
        let tiny = circular(GM_SUN_M3_PER_S2, 1.0e6, 0.02 * AU_M);
        assert_eq!(test_mass_dt_max_s(&tiny, Some(0)), 32.0 * DAY_S);
        // Non lié : ignoré.
        let mut fast = circular(GM_SUN_M3_PER_S2, 1.0e18, AU_M);
        fast[1].velocity_m_per_s[1] *= 3.0;
        assert_eq!(test_mass_dt_max_s(&fast, Some(0)), 32.0 * DAY_S);
    }

    #[test]
    fn the_result_is_a_power_of_two_of_days_and_never_above_the_cap() {
        for gm in [1.0e15, 1.0e17, 1.0e19, 1.0e21] {
            let dt = test_mass_dt_max_s(&circular(GM_SUN_M3_PER_S2, gm, 0.4 * AU_M), Some(0));
            let days = dt / DAY_S;
            let mut d = 32.0;
            while d > days {
                d /= 2.0;
            }
            assert!(days <= 32.0 && d == days, "{gm}: {days}");
        }
    }
}
