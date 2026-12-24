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
//!
//! **Étoile compagne** (§ 6.4, D165) : un corps autre que le primaire de `mu >= 0,08 (GM)☉ᴺ`. Sans compagne, rien ne
//! change. Avec : `F(e) = 1` partout, et `dt_max <= 4 j` si le périhélie d'une compagne est à 5,5 au ou moins ; le
//! plafond local de chaque sous-pas est dans [`super::pair_cap`].

// `!(x > y)` : volontairement sensible au NaN.
#![allow(clippy::neg_cmp_op_on_partial_ord)]

use crate::constants::{AU_M, DAY_S, GM_SUN_NOMINAL_M3_PER_S2, TEST_MASS_DT_MAX_S};
use crate::det_math;
use crate::state::BodyState;

use super::encounter::osculating_shell;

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
/// GM à partir duquel un corps autre que le primaire est une étoile compagne : `0,08 (GM)☉ᴺ` (§ 6.4). Seuil de
/// sélection, ordre de la masse minimale de fusion de l'hydrogène (etoiles.md, **NON VÉRIFIÉ**), même valeur que TX-09.
pub const COMPANION_MIN_GM_M3_PER_S2: f64 = 0.08 * GM_SUN_NOMINAL_M3_PER_S2;
/// Périhélie d'une compagne jusqu'auquel `dt_max` est plafonné, m : bord externe des masses-tests denses (§ 6.4).
/// **Réglage de coût, pas de précision** (chaque impact rejoue un bloc de `dt_max`).
pub const COMPANION_COST_PERIHELION_M: f64 = 5.5 * AU_M;
/// Plafond de `dt_max` sous ce périhélie, s (§ 6.4, même réglage de coût).
pub const COMPANION_COST_DT_MAX_S: f64 = 4.0 * DAY_S;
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

/// Le corps `j`, de GM `gm_m3_per_s2`, est une étoile compagne du primaire `primary` (§ 6.4).
pub(super) fn is_companion(j: usize, gm_m3_per_s2: f64, primary: Option<usize>) -> bool {
    Some(j) != primary && gm_m3_per_s2 >= COMPANION_MIN_GM_M3_PER_S2
}

/// Facteur de péricentre d'un terme de `dt_max` : 1 avec une étoile compagne (§ 6.4), `F(e)` sinon.
fn term_pericentre_factor(e: f64, companion: bool) -> f64 {
    if companion { 1.0 } else { pericentre_factor(e) }
}

/// Terme `C_j` du couple `(p, j)` ; `None` si non lié ou d'amplitude négligeable.
fn primary_term_s(bodies: &[BodyState], p: usize, j: usize, companion: bool) -> Option<f64> {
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
    Some(o.period_s / DT_MAX_PERIOD_DIVISOR * factor * term_pericentre_factor(o.e, companion))
}

/// Terme `D_ik` d'une paire liée hors primaire ; `None` si non liée.
fn pair_term_s(bodies: &[BodyState], i: usize, k: usize, companion: bool) -> Option<f64> {
    let o = osc(bodies, i, k)?;
    let (mu_i, mu_k) = (bodies[i].gm_m3_per_s2, bodies[k].gm_m3_per_s2);
    let x = o.a_m / AU_M;
    let x2 = x * x;
    let xi = (mu_i * mu_k / (o.mu_m3_per_s2 * o.mu_m3_per_s2)) * o.a_m * (x2 * x2);
    let amplitude_factor =
        det_math::pow(DT_MAX_PAIR_REFERENCE_XI_M / xi, 1.0 / DT_MAX_ERROR_EXPONENT);
    let pericentre = term_pericentre_factor(o.e, companion);
    Some(o.period_s / DT_MAX_PERIOD_DIVISOR * pericentre * amplitude_factor)
}

/// Périhélie osculateur du corps `j` autour du primaire `p`, m (orbite liée ou non).
fn perihelion_m(bodies: &[BodyState], p: usize, j: usize) -> f64 {
    let (bp, bj) = (&bodies[p], &bodies[j]);
    osculating_shell(
        bp.gm_m3_per_s2 + bj.gm_m3_per_s2,
        std::array::from_fn(|c| bj.position_m[c] - bp.position_m[c]),
        std::array::from_fn(|c| bj.velocity_m_per_s[c] - bp.velocity_m_per_s[c]),
    )
    .0
}

/// Minimum des termes des couples, avant les plafonds (32 j, coût) et l'arrondi, s ; infini sans couple. `companion` : `F = 1`.
fn pair_terms_min_s(bodies: &[BodyState], primary: Option<usize>, companion: bool) -> f64 {
    let mut best = f64::INFINITY;
    if let Some(p) = primary {
        for j in 0..bodies.len() {
            if j == p || !(bodies[j].gm_m3_per_s2 > 0.0) {
                continue;
            }
            if let Some(c) = primary_term_s(bodies, p, j, companion) {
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
            if let Some(d) = pair_term_s(bodies, i, k, companion) {
                best = best.min(d); // `min` ignore un NaN, comme `<`
            }
        }
    }
    best
}

/// `dt_max` des masses-tests pour le massif `bodies` (primaire d'indice `primary`), s (§ 6.3, et § 6.4 avec une étoile
/// compagne).
pub fn test_mass_dt_max_s(bodies: &[BodyState], primary: Option<usize>) -> f64 {
    let primary = primary.filter(|&p| bodies.get(p).is_some_and(|b| b.gm_m3_per_s2 > 0.0));
    let companions =
        || (0..bodies.len()).filter(|&j| is_companion(j, bodies[j].gm_m3_per_s2, primary));
    let companion = companions().next().is_some();
    // Le plafond de 32 j est celui de `floor_power_of_two_days`.
    let mut best = pair_terms_min_s(bodies, primary, companion);
    if let Some(p) = primary
        && companions().any(|j| perihelion_m(bodies, p, j) <= COMPANION_COST_PERIHELION_M)
    {
        best = best.min(COMPANION_COST_DT_MAX_S);
    }
    floor_power_of_two_days(best)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::{AU_M, DAY_S, GM_SUN_M3_PER_S2};
    use crate::step_polynomial::StepPolynomial;
    use crate::testmass::pair_cap::polynomial_pair_cap_s;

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

    // ---- T19 (a) : étoile compagne (§ 10.2) ; mêmes définitions que tools/physics-lab/e21_dt_max_close_star.py.

    /// Corps de GM `gm` au péricentre de son orbite `(a, e)` autour de `c`, sur +x, vitesse sur +y.
    fn around(c: &BodyState, gm: f64, a_au: f64, e: f64) -> BodyState {
        let q = a_au * AU_M * (1.0 - e);
        let v = ((c.gm_m3_per_s2 + gm) * (1.0 + e) / q).sqrt();
        let (x, w) = (c.position_m, c.velocity_m_per_s);
        body([x[0] + q, x[1], 0.0], [w[0], w[1] + v, 0.0], gm)
    }

    /// Plafond local à l'état `bodies`, jours.
    fn local_days(bodies: &[BodyState], primary: Option<usize>) -> f64 {
        let n = bodies.len();
        let mut poly = StepPolynomial::zeroed(3 * n);
        for (i, b) in bodies.iter().enumerate() {
            poly.position_m[3 * i..3 * i + 3].copy_from_slice(&b.position_m);
        }
        let gm: Vec<f64> = bodies.iter().map(|b| b.gm_m3_per_s2).collect();
        polynomial_pair_cap_s(&poly, &gm, primary) / DAY_S
    }

    #[test]
    fn t19_a_the_companion_star_table_v1_to_v14_is_exact() {
        const MU_J: f64 = 1.267e17; // valeur de test, pas une constante physique
        let sm = GM_SUN_M3_PER_S2;
        let s = |d: f64, e: f64, m: f64| around(&sun(), m * sm, d, e);
        let j = |c: &BodyState| around(c, MU_J, 0.34, 0.99);
        let (s10, weak, far) = (s(10.0, 0.0, 1.0), s(10.0, 0.0, 0.079), s(1000.0, 0.0, 1.0));
        let eccentric_j = around(&sun(), MU_J, 5.2, 0.99);
        let with_j = |star: &BodyState| vec![sun(), star.clone(), j(star)];
        let heavy = s(10.0, 0.0, 20.0);
        let three = s(2.0, 0.0, 3.0);
        let with_t = |a: f64| vec![sun(), far.clone(), around(&far, MU_T, a, 0.0)];
        let inf = f64::INFINITY;
        // Valeur entière du script indépendant : la table du § 10.2 l’arrondit à 0,109314, trop court pour 10^-6 relatif.
        const V3_LOCAL_DAYS: f64 = 0.109_313_680_676;
        // (nom, corps, primaire, dt_max j, brut j, dt_max D61 j, plafond local j)
        #[rustfmt::skip]
        let cases = [
            ("V1", vec![sun(), s(2.0, 0.0, 1.0)], Some(0), 4.0, 35.71, 32.0, 50.429149),
            ("V2", vec![sun(), s10.clone()], Some(0), 32.0, 330.3, 32.0, 466.557184),
            ("V3", with_j(&s10), Some(0), 4.0, 7.281, 0.007_812_5, V3_LOCAL_DAYS),
            ("V4", with_j(&weak), Some(0), 0.015625, 0.0271, 0.015625, inf),
            ("V5", vec![sun(), s(5.0, 0.5, 1.0)], Some(0), 4.0, 126.7, 32.0, 68.650781),
            ("V6", vec![sun(), s(5.51, 0.0, 1.0)], Some(0), 32.0, 144.9, 32.0, 204.684536),
            ("V7", with_t(0.05), Some(0), 2.0, 2.497, 2.0, 2.497256),
            ("V8", with_t(0.4), Some(0), 16.0, 16.63, 16.0, 16.629093),
            ("V9", with_j(&s10)[1..].to_vec(), None, 4.0, 7.281, 0.007_812_5, V3_LOCAL_DAYS),
            ("V10", vec![sun(), far.clone(), eccentric_j.clone()], Some(0), 32.0, 428.5, 0.5, 1.040479),
            ("V11", vec![sun(), eccentric_j.clone()], Some(0), 0.5, 0.605, 0.5, inf),
            ("V12", vec![sun(), s(2.0, 0.0, 0.5)], Some(0), 4.0, 44.73, 32.0, 63.178062),
            ("V13", with_j(&heavy), Some(0), 2.0, 2.317, 0.001_953_125, 0.034_779_720),
            ("V14", vec![sun(), three.clone(), around(&three, MU_T, 0.1, 0.0)], Some(0), 2.0, 3.087, 2.0, 3.086761),
        ];
        for (name, b, p, dt_max, raw, d61, local) in cases {
            let companion = (0..b.len()).any(|k| is_companion(k, b[k].gm_m3_per_s2, p));
            assert_eq!(days(&b, p), dt_max, "{name} dt_max");
            let got_raw = pair_terms_min_s(&b, p, companion) / DAY_S;
            assert!(
                (got_raw / raw - 1.0).abs() < 2.0e-3,
                "{name} brut {got_raw}"
            );
            let got_d61 = floor_power_of_two_days(pair_terms_min_s(&b, p, false)) / DAY_S;
            assert_eq!(got_d61, d61, "{name} D61");
            let got = local_days(&b, p);
            if local.is_finite() {
                assert!((got / local - 1.0).abs() < 1.0e-6, "{name} local {got}");
            } else {
                assert!(got.is_infinite(), "{name} local {got}");
            }
        }
    }
}
