//! Limiteur de rencontre généralisé des sous-pas de masses-tests (lot P3 ; masses-tests-pas-decouples.md § 2.5).
//!
//! Obligatoire : avec des sous-pas de 32 j, une rencontre plus courte que l'écart entre deux nœuds échappe aux 8
//! évaluations de force (repliement) et donc au critère PRS23. Règle, évaluée au début de chaque sous-pas, pour
//! chaque corps massif `j` autre que le primaire :
//! 1. `j` est candidat si les coquilles héliocentriques se recouvrent : `[q_p - m_j, Q_p + m_j]` rencontre
//!    `[q_j, Q_j]`, `q` et `Q` étant le périhélie et l'aphélie osculateurs (masse-test : `mu` = GM du primaire ;
//!    corps `j` : `mu` = GM primaire + GM `j`), `m_j = 3 R_H,j + 0,01 au`, `R_H,j = a_j (mu_j / 3 mu_p)^(1/3)`
//!    (formule classique, source primaire **NON VÉRIFIÉE**) ;
//! 2. pour un candidat, `dt <= eta (|d_j| - R_j) / |v_rel,j|`, `eta` = 0,5.
//!
//! Fonctions pures sur des nombres et des tableaux.
// `!(x > y)` : volontairement sensible au NaN ; indices = arithmétique de composantes entrelacées.
#![allow(clippy::needless_range_loop, clippy::neg_cmp_op_on_partial_ord)]

use crate::constants::{ENCOUNTER_HILL_MULTIPLE, ENCOUNTER_MARGIN_M};
use crate::det_math;
use crate::step_polynomial::StepPolynomial;

/// Périhélie `q` et aphélie `Q` (m) de la conique osculatrice de l'état relatif `(r, v)` autour d'un corps de
/// paramètre gravitationnel `mu_m3_per_s2` ; `Q` = infini si l'orbite n'est pas liée. `q = h^2 / (mu (1 + e))`,
/// `Q = h^2 / (mu (1 - e))`, l'excentricité venant de l'énergie, valable pour toute conique. Pour une orbite presque
/// circulaire, `e = sqrt(1 + 2 E h^2 / mu^2)` amplifie l'arrondi (~1e-16) en ~1e-8 : sans effet sur des marges de
/// l'ordre de l'au.
pub fn osculating_shell(mu_m3_per_s2: f64, r: [f64; 3], v: [f64; 3]) -> (f64, f64) {
    let rn = (r[0] * r[0] + r[1] * r[1] + r[2] * r[2]).sqrt();
    let hx = r[1] * v[2] - r[2] * v[1];
    let hy = r[2] * v[0] - r[0] * v[2];
    let hz = r[0] * v[1] - r[1] * v[0];
    let h2 = hx * hx + hy * hy + hz * hz;
    let energy = 0.5 * (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]) - mu_m3_per_s2 / rn;
    let e = (1.0 + (2.0 * energy * h2) / (mu_m3_per_s2 * mu_m3_per_s2))
        .max(0.0)
        .sqrt();
    let q = h2 / (mu_m3_per_s2 * (1.0 + e));
    let big_q = if e < 1.0 && energy < 0.0 {
        h2 / (mu_m3_per_s2 * (1.0 - e))
    } else {
        f64::INFINITY
    };
    (q, big_q)
}

/// Vrai si `[q_p - margin, Q_p + margin]` et `[q_j, Q_j]` ont un point commun.
pub fn shells_overlap(q_p: f64, big_q_p: f64, q_j: f64, big_q_j: f64, margin_m: f64) -> bool {
    q_p - margin_m <= big_q_j && big_q_p + margin_m >= q_j
}

/// Limite de pas `eta (d - R) / v`, s : 0 à la surface ou en dessous, infinie pour une vitesse relative nulle.
pub fn step_limit_s(distance_m: f64, radius_m: f64, relative_speed_m_per_s: f64, eta: f64) -> f64 {
    let gap = distance_m - radius_m;
    if !(gap > 0.0) {
        return 0.0;
    }
    if !(relative_speed_m_per_s > 0.0) {
        return f64::INFINITY;
    }
    (eta * gap) / relative_speed_m_per_s
}

/// Coquilles des corps massifs depuis l'état au début du polynôme `poly` : `[q, Q, m]` par corps. Le primaire et
/// les corps sans masse reçoivent `[+inf, -inf, 0]` : jamais candidats. Le corps `j` orbite le primaire avec
/// `mu = mu_p + mu_j` (§ 2.5). Sans primaire (`None`), tout est non candidat.
pub fn body_shells(
    poly: &StepPolynomial,
    gm_m3_per_s2: &[f64],
    primary: Option<usize>,
) -> Vec<[f64; 3]> {
    let n = gm_m3_per_s2.len();
    let none = [f64::INFINITY, f64::NEG_INFINITY, 0.0];
    let mut out = vec![none; n];
    let Some(p) = primary else {
        return out;
    };
    let rel = |arr: &[f64], j: usize| {
        [
            arr[3 * j] - arr[3 * p],
            arr[3 * j + 1] - arr[3 * p + 1],
            arr[3 * j + 2] - arr[3 * p + 2],
        ]
    };
    for (j, shell) in out.iter_mut().enumerate() {
        if j == p || !(gm_m3_per_s2[j] > 0.0) {
            continue;
        }
        let mu = gm_m3_per_s2[p] + gm_m3_per_s2[j];
        let (q, big_q) =
            osculating_shell(mu, rel(&poly.position_m, j), rel(&poly.velocity_m_per_s, j));
        let a = if big_q.is_finite() {
            0.5 * (q + big_q)
        } else {
            q
        };
        let hill = a * det_math::cbrt(gm_m3_per_s2[j] / (3.0 * gm_m3_per_s2[p]));
        *shell = [
            q,
            big_q,
            ENCOUNTER_HILL_MULTIPLE * hill + ENCOUNTER_MARGIN_M,
        ];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::{AU_M, GM_SUN_M3_PER_S2};

    #[test]
    fn circular_orbit_has_equal_perihelion_and_aphelion() {
        let mu = GM_SUN_M3_PER_S2;
        let v = (mu / AU_M).sqrt();
        let (q, big_q) = osculating_shell(mu, [AU_M, 0.0, 0.0], [0.0, v, 0.0]);
        assert!((q / AU_M - 1.0).abs() < 1e-12 && (big_q / AU_M - 1.0).abs() < 1e-12);
    }

    #[test]
    fn eccentric_orbit_from_perihelion_gives_the_textbook_shell() {
        let mu = GM_SUN_M3_PER_S2;
        let e = 0.3_f64;
        let a = 2.0 * AU_M;
        let rp = a * (1.0 - e);
        let vp = (mu * (1.0 + e) / rp).sqrt();
        let (q, big_q) = osculating_shell(mu, [0.0, rp, 0.0], [vp, 0.0, 0.0]);
        assert!((q / rp - 1.0).abs() < 1e-12);
        assert!((big_q / (a * (1.0 + e)) - 1.0).abs() < 1e-12);
    }

    #[test]
    fn unbound_orbit_has_an_infinite_aphelion() {
        let mu = GM_SUN_M3_PER_S2;
        let v = 2.0 * (mu / AU_M).sqrt();
        let (q, big_q) = osculating_shell(mu, [AU_M, 0.0, 0.0], [0.0, v, 0.0]);
        assert!(q.is_finite() && big_q.is_infinite());
    }

    #[test]
    fn shells_overlap_follows_the_margin_rule() {
        assert!(shells_overlap(2.0, 3.0, 2.5, 4.0, 0.0));
        assert!(!shells_overlap(2.0, 3.0, 3.5, 4.0, 0.0));
        assert!(shells_overlap(2.0, 3.0, 3.5, 4.0, 0.6));
        assert!(!shells_overlap(5.0, 6.0, 2.0, 4.0, 0.5));
        // Orbite non liée : Q = inf recouvre tout ce qui est au-delà du périhélie.
        assert!(shells_overlap(1.0, f64::INFINITY, 7.0, 8.0, 0.0));
    }

    #[test]
    fn step_limit_is_eta_times_gap_over_speed() {
        assert_eq!(step_limit_s(1000.0, 200.0, 10.0, 0.5), 40.0);
        assert_eq!(step_limit_s(200.0, 200.0, 10.0, 0.5), 0.0);
        assert_eq!(step_limit_s(100.0, 200.0, 10.0, 0.5), 0.0);
        assert_eq!(step_limit_s(1000.0, 200.0, 0.0, 0.5), f64::INFINITY);
    }

    #[test]
    fn body_shells_mark_the_primary_and_massless_bodies_as_never_candidates() {
        let mu = GM_SUN_M3_PER_S2;
        let (gm_j, a_j) = (1.26687e17, 5.2 * AU_M);
        let mut p = StepPolynomial::zeroed(9);
        p.position_m[3] = a_j;
        p.velocity_m_per_s[4] = ((mu + gm_j) / a_j).sqrt();
        p.position_m[6] = 3.0 * AU_M; // masse nulle
        let shells = body_shells(&p, &[mu, gm_j, 0.0], Some(0));
        assert_eq!(shells[0], [f64::INFINITY, f64::NEG_INFINITY, 0.0]);
        assert_eq!(shells[2], [f64::INFINITY, f64::NEG_INFINITY, 0.0]);
        let [q, big_q, m] = shells[1];
        // e = sqrt(1 + 2 E h^2 / mu^2) amplifie l'arrondi (~1e-16) en ~1e-8 pour une orbite circulaire : sans effet
        // sur une marge de l'ordre de l'au.
        assert!((q / a_j - 1.0).abs() < 1e-6 && (big_q / a_j - 1.0).abs() < 1e-6);
        // Rayon de Hill de Jupiter ~ 0,355 au : marge = 3 R_H + 0,01 au.
        let hill = a_j * det_math::cbrt(gm_j / (3.0 * mu));
        assert!((m - (3.0 * hill + 0.01 * AU_M)).abs() < 1e-6 * m);
        assert!(m > 0.9 * AU_M && m < 1.2 * AU_M, "{}", m / AU_M);
        assert!(
            body_shells(&p, &[mu, gm_j, 0.0], None)
                .iter()
                .all(|s| s[2] == 0.0 && s[0].is_infinite())
        );
    }
}
