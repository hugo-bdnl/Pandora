//! Éléments képlériens et conversions état / éléments (lot P7, ADR-0013 : région analytique, ENF-22).
//!
//! Orbites **elliptiques** seulement (`0 <= e < 1`, `a > 0`) : le niveau « orbites analytiques » de E1.1 porte des
//! objets liés à un primaire. Un état non lié (hyperbolique, parabolique) ou rectiligne est refusé avec une erreur
//! explicite, jamais converti silencieusement. Transcendantes par `det_math` (D3), aucun FMA (D1) : résultats
//! reproductibles bit à bit d'une plate-forme à l'autre.
//!
//! Conventions : angles en radians, repère inertiel de l'état (ICRF dans `world`), `Ω` mesuré de l'axe x vers le
//! noeud ascendant, `ω` du noeud au périastre, `M` anomalie moyenne. Dégénérescences : plan équatorial (`i = 0` ou
//! `π`) -> `Ω = 0` ; orbite circulaire -> le « périastre » est la direction du noeud (`ω = 0`) ou, à `i = 0`, l'axe x.

use crate::det_math::{atan2, cos, sin};
use crate::state::SimError;

const TWO_PI: f64 = 2.0 * std::f64::consts::PI;
/// Itérations maximales de l'équation de Kepler : la bissection de secours borne le nombre d'itérations à ~60 ;
/// 200 laisse une marge. Dépassement : erreur explicite.
const KEPLER_MAX_ITERATIONS: u32 = 200;

/// Éléments d'une conique.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConicElements {
    pub a_m: f64,
    pub e: f64,
    pub i_rad: f64,
    pub raan_rad: f64,
    pub arg_periapsis_rad: f64,
    pub mean_anomaly_at_epoch_rad: f64,
    pub epoch_tdb_s: f64,
    pub mu_m3_per_s2: f64,
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn scale(a: [f64; 3], k: f64) -> [f64; 3] {
    [a[0] * k, a[1] * k, a[2] * k]
}

fn norm(a: [f64; 3]) -> f64 {
    dot(a, a).sqrt()
}

fn all_finite(v: [f64; 3]) -> bool {
    v.iter().all(|c| c.is_finite())
}

fn invalid(what: &str) -> SimError {
    SimError::Invalid(format!("kepler : {what}"))
}

/// Angle ramené dans `[0 ; 2π)`.
pub fn wrap_two_pi(angle: f64) -> f64 {
    let wrapped = angle - TWO_PI * (angle / TWO_PI).floor();
    if wrapped >= TWO_PI { 0.0 } else { wrapped }
}

/// Angle ramené dans `(-π ; π]`.
fn wrap_pi(angle: f64) -> f64 {
    angle - TWO_PI * (angle / TWO_PI).round()
}

/// Éléments depuis un état relatif au primaire à l'instant `t_tdb_s`.
///
/// Erreur si une entrée n'est pas finie, si `mu <= 0`, si la position est nulle, si le moment cinétique est nul
/// (mouvement rectiligne) ou si l'orbite n'est pas liée (`e >= 1`).
pub fn elements_from_state(
    r_m: [f64; 3],
    v_m_per_s: [f64; 3],
    mu_m3_per_s2: f64,
    t_tdb_s: f64,
) -> Result<ConicElements, SimError> {
    if !(all_finite(r_m) && all_finite(v_m_per_s) && t_tdb_s.is_finite()) {
        return Err(invalid("état ou instant non fini"));
    }
    if !(mu_m3_per_s2.is_finite() && mu_m3_per_s2 > 0.0) {
        return Err(invalid("GM du primaire non strictement positif"));
    }
    let r = norm(r_m);
    if r == 0.0 {
        return Err(invalid("position nulle (sur le primaire)"));
    }
    let h = cross(r_m, v_m_per_s);
    let h_norm = norm(h);
    if h_norm == 0.0 {
        return Err(invalid("moment cinétique nul (mouvement rectiligne)"));
    }
    let specific_energy = 0.5 * dot(v_m_per_s, v_m_per_s) - mu_m3_per_s2 / r;
    if specific_energy >= 0.0 {
        return Err(invalid("orbite non liée (énergie >= 0)"));
    }
    let a_m = -mu_m3_per_s2 / (2.0 * specific_energy);
    // Vecteur excentricité (Laplace-Runge-Lenz réduit).
    let ecc_vec = {
        let vxh = cross(v_m_per_s, h);
        let k = 1.0 / mu_m3_per_s2;
        [
            vxh[0] * k - r_m[0] / r,
            vxh[1] * k - r_m[1] / r,
            vxh[2] * k - r_m[2] / r,
        ]
    };
    let e = norm(ecc_vec);
    if e >= 1.0 {
        return Err(invalid("orbite non liée (e >= 1)"));
    }

    let h_hat = scale(h, 1.0 / h_norm);
    let h_xy = (h[0] * h[0] + h[1] * h[1]).sqrt();
    let i_rad = atan2(h_xy, h[2]);
    let raan_rad = if h_xy == 0.0 {
        0.0
    } else {
        wrap_two_pi(atan2(h[0], -h[1]))
    };
    let node = [cos(raan_rad), sin(raan_rad), 0.0];
    // Direction du périastre dans le plan orbital (celle du noeud si l'orbite est circulaire).
    let in_plane = {
        let out_of_plane = dot(ecc_vec, h_hat);
        [
            ecc_vec[0] - out_of_plane * h_hat[0],
            ecc_vec[1] - out_of_plane * h_hat[1],
            ecc_vec[2] - out_of_plane * h_hat[2],
        ]
    };
    let in_plane_norm = norm(in_plane);
    let p_hat = if in_plane_norm > 0.0 {
        scale(in_plane, 1.0 / in_plane_norm)
    } else {
        node
    };
    let arg_periapsis_rad = wrap_two_pi(atan2(dot(cross(node, p_hat), h_hat), dot(node, p_hat)));
    let q_hat = cross(h_hat, p_hat);
    let x = dot(r_m, p_hat);
    let y = dot(r_m, q_hat);
    let cos_e = x / a_m + e;
    let sin_e = y / (a_m * ((1.0 - e) * (1.0 + e)).sqrt());
    let eccentric_anomaly = atan2(sin_e, cos_e);
    let mean_anomaly = wrap_two_pi(eccentric_anomaly - e * sin(eccentric_anomaly));
    Ok(ConicElements {
        a_m,
        e,
        i_rad,
        raan_rad,
        arg_periapsis_rad,
        mean_anomaly_at_epoch_rad: mean_anomaly,
        epoch_tdb_s: t_tdb_s,
        mu_m3_per_s2,
    })
}

/// Résout `E - e sin E = M` pour `M` dans `(-π ; π]` : Newton (départ de Danby) **encadré** par une bissection.
///
/// `f(E) = E - e sin E - M` est strictement croissante (`f' = 1 - e cos E > 0`) et change de signe sur `[-π ; π]` :
/// l'intervalle `[lo ; hi]` est tenu à jour, et tout pas de Newton qui en sort est remplacé par le milieu. Près du
/// périastre à `e` proche de 1 (pente minuscule, pas de Newton bruité par l'arrondi) la bissection prend le relais et
/// l'intervalle se réduit à quelques ulp en au plus ~60 itérations. Arrêt : pas inférieur à 4 ε, intervalle réduit à
/// 4 ε, ou résidu nul. Rend le `E` de plus petit résidu `|f|` rencontré. Déterministe (`det_math`, pas de FMA).
fn solve_kepler(mean_anomaly: f64, e: f64) -> Result<f64, SimError> {
    let pi = std::f64::consts::PI;
    let (mut lo, mut hi) = (-pi, pi);
    let sign = if mean_anomaly >= 0.0 { 1.0 } else { -1.0 };
    let mut big_e = (mean_anomaly + 0.85 * e * sign).clamp(lo, hi);
    let (mut best_e, mut best_residual) = (big_e, f64::INFINITY);
    for _ in 0..KEPLER_MAX_ITERATIONS {
        let f = big_e - e * sin(big_e) - mean_anomaly;
        if f.abs() < best_residual {
            (best_e, best_residual) = (big_e, f.abs());
        }
        if f == 0.0 {
            return Ok(big_e);
        }
        if f > 0.0 {
            hi = big_e;
        } else {
            lo = big_e;
        }
        let tolerance = 4.0 * f64::EPSILON * big_e.abs().max(1.0);
        if hi - lo <= tolerance {
            return Ok(best_e);
        }
        let newton = big_e - f / (1.0 - e * cos(big_e));
        let next = if newton > lo && newton < hi {
            newton
        } else {
            0.5 * (lo + hi)
        };
        if (next - big_e).abs() <= tolerance {
            let f_next = next - e * sin(next) - mean_anomaly;
            return Ok(if f_next.abs() < best_residual {
                next
            } else {
                best_e
            });
        }
        big_e = next;
    }
    Err(SimError::Integration(format!(
        "kepler : l'équation de Kepler n'a pas convergé (e = {e}, M = {mean_anomaly})"
    )))
}

/// Nombre d'échecs de `solve_kepler` et pire résidu `|E - e sin E - M|` sur une liste de `M` (test de robustesse).
#[cfg(test)]
fn kepler_sweep(e: f64, anomalies: impl Iterator<Item = f64>) -> (usize, f64) {
    let (mut failures, mut worst) = (0, 0.0_f64);
    for m in anomalies {
        match solve_kepler(m, e) {
            Ok(big_e) => worst = worst.max((big_e - e * sin(big_e) - m).abs()),
            Err(_) => failures += 1,
        }
    }
    (failures, worst)
}

/// État (position, vitesse) à l'instant `t_tdb_s` depuis des éléments ; mêmes unités et repère que l'état d'origine.
///
/// Erreur si un élément ou l'instant n'est pas fini, si `a <= 0`, `mu <= 0` ou `e` hors de `[0 ; 1[`.
pub fn state_from_elements(
    el: &ConicElements,
    t_tdb_s: f64,
) -> Result<([f64; 3], [f64; 3]), SimError> {
    let finite = [
        el.a_m,
        el.e,
        el.i_rad,
        el.raan_rad,
        el.arg_periapsis_rad,
        el.mean_anomaly_at_epoch_rad,
        el.epoch_tdb_s,
        el.mu_m3_per_s2,
        t_tdb_s,
    ]
    .iter()
    .all(|c| c.is_finite());
    if !finite {
        return Err(invalid("élément ou instant non fini"));
    }
    if !(el.a_m > 0.0 && el.mu_m3_per_s2 > 0.0) {
        return Err(invalid("demi-grand axe ou GM non strictement positif"));
    }
    if !(0.0..1.0).contains(&el.e) {
        return Err(invalid("excentricité hors de [0 ; 1[ (orbite non liée)"));
    }
    let n = (el.mu_m3_per_s2 / (el.a_m * el.a_m * el.a_m)).sqrt();
    let period = TWO_PI / n;
    let dt = t_tdb_s - el.epoch_tdb_s;
    let dt_reduced = dt - period * (dt / period).round();
    let mean_anomaly = wrap_pi(el.mean_anomaly_at_epoch_rad + n * dt_reduced);
    let big_e = solve_kepler(mean_anomaly, el.e)?;
    let (sin_e, cos_e) = (sin(big_e), cos(big_e));
    let beta = ((1.0 - el.e) * (1.0 + el.e)).sqrt();
    let r = el.a_m * (1.0 - el.e * cos_e);
    // Plan orbital (périastre sur l'axe x).
    let (x, y) = (el.a_m * (cos_e - el.e), el.a_m * beta * sin_e);
    let speed_scale = (el.mu_m3_per_s2 * el.a_m).sqrt() / r;
    let (vx, vy) = (-speed_scale * sin_e, speed_scale * beta * cos_e);
    // Rotation R3(Ω) R1(i) R3(ω).
    let (so, co) = (sin(el.raan_rad), cos(el.raan_rad));
    let (si, ci) = (sin(el.i_rad), cos(el.i_rad));
    let (sw, cw) = (sin(el.arg_periapsis_rad), cos(el.arg_periapsis_rad));
    let p_hat = [co * cw - so * sw * ci, so * cw + co * sw * ci, sw * si];
    let q_hat = [-co * sw - so * cw * ci, -so * sw + co * cw * ci, cw * si];
    let rotate = |u: f64, w: f64| {
        [
            u * p_hat[0] + w * q_hat[0],
            u * p_hat[1] + w * q_hat[1],
            u * p_hat[2] + w * q_hat[2],
        ]
    };
    Ok((rotate(x, y), rotate(vx, vy)))
}

// --------------------------------------------------------------- astéroïdes replacés après une avance longue

/// Moyen mouvement de Jupiter qui compte ses tours, rad/s : 3034,90371757° par siècle julien
/// (https://ssd.jpl.nasa.gov/planets/approx_pos.html, table 2a ; evenements-astres.md § 5.4).
pub const JUPITER_MEAN_MOTION_RAD_PER_S: f64 =
    3_034.903_717_57 / 180.0 * std::f64::consts::PI / (36_525.0 * 86_400.0);

/// Résonance avec Jupiter lue sur les éléments de départ (evenements-astres.md § 5.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JupiterResonance {
    Trojan,
    Hilda,
    None,
}

impl JupiterResonance {
    /// Troyens : 5,05 <= a <= 5,35 au, e <= 0,3 ; Hilda : 3,90 <= a <= 4,02 au, e <= 0,35.
    pub fn of(el: &ConicElements) -> Self {
        let a_au = el.a_m / crate::constants::AU_M;
        if (5.05..=5.35).contains(&a_au) && el.e <= 0.3 {
            Self::Trojan
        } else if (3.90..=4.02).contains(&a_au) && el.e <= 0.35 {
            Self::Hilda
        } else {
            Self::None
        }
    }
}

/// Longitude moyenne `Ω + ω + M` à l'époque des éléments, dans [0, 2π).
pub fn mean_longitude_rad(el: &ConicElements) -> f64 {
    wrap_two_pi(el.raan_rad + el.arg_periapsis_rad + el.mean_anomaly_at_epoch_rad)
}

/// `Δλ_J` sur `dt_s`, tours comptés avec [`JUPITER_MEAN_MOTION_RAD_PER_S`] : le mouvement osculateur se trompe de 1,5 tour
/// à 10 000 ans.
pub fn jupiter_longitude_advance_rad(departure_rad: f64, arrival_rad: f64, dt_s: f64) -> f64 {
    let diff = arrival_rad - departure_rad;
    let turns = ((JUPITER_MEAN_MOTION_RAD_PER_S * dt_s - diff) / TWO_PI).round();
    diff + TWO_PI * turns
}

/// Éléments à `t_tdb_s` d'un astéroïde dont les éléments de départ sont `el` : `a, e, i, Ω, ω` gardés. Un troyen avance son
/// anomalie de `Δλ_J`, un Hilda de `3/2 Δλ_J` ; tous les autres, et tous si `jupiter_advance_rad` est `None`, gardent leur
/// ellipse (l'anomalie suit `√(μ/a³) Δt` dans [`state_from_elements`]).
pub fn replaced_elements(
    el: &ConicElements,
    jupiter_advance_rad: Option<f64>,
    t_tdb_s: f64,
) -> ConicElements {
    let factor = match JupiterResonance::of(el) {
        JupiterResonance::Trojan => 1.0,
        JupiterResonance::Hilda => 1.5,
        JupiterResonance::None => return *el,
    };
    jupiter_advance_rad.map_or(*el, |advance| ConicElements {
        mean_anomaly_at_epoch_rad: wrap_two_pi(el.mean_anomaly_at_epoch_rad + factor * advance),
        epoch_tdb_s: t_tdb_s,
        ..*el
    })
}

/// Vecteur ICRF dans le repère de l'écliptique J2000 (les éléments du § 5.4 sont écliptiques).
pub fn icrf_to_ecliptic(v: [f64; 3]) -> [f64; 3] {
    let (s, c) = obliquity();
    [v[0], c * v[1] + s * v[2], c * v[2] - s * v[1]]
}

/// Inverse de [`icrf_to_ecliptic`].
pub fn ecliptic_to_icrf(v: [f64; 3]) -> [f64; 3] {
    let (s, c) = obliquity();
    [v[0], c * v[1] - s * v[2], c * v[2] + s * v[1]]
}

fn obliquity() -> (f64, f64) {
    let eps =
        crate::constants::ECLIPTIC_J2000_OBLIQUITY_ARCSEC / 3_600.0 / 180.0 * std::f64::consts::PI;
    (sin(eps), cos(eps))
}

#[cfg(test)]
mod tests {
    //! Tolérances : TOL-16 (Kepler circulaire, |Δr|/a <= 1e-10) et TOL-17 (e = 0,9, |Δr|/a <= 1e-8),
    //! `docs/physics/tolerances.md` ; saut de position <= 1 m au passage de niveau (ENF-22, `exigences.md`).
    use super::*;
    use crate::constants::{AU_M, GM_SUN_M3_PER_S2};

    const TWO_PI: f64 = 2.0 * std::f64::consts::PI;
    const TOL_16: f64 = 1.0e-10;
    const TOL_17: f64 = 1.0e-8;
    const ENF_22_JUMP_M: f64 = 1.0;

    fn norm(v: [f64; 3]) -> f64 {
        (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
    }

    fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
        norm([a[0] - b[0], a[1] - b[1], a[2] - b[2]])
    }

    fn cube(x: f64) -> f64 {
        x * x * x
    }

    fn elements(a_m: f64, e: f64, i: f64, raan: f64, argp: f64, m0: f64) -> ConicElements {
        ConicElements {
            a_m,
            e,
            i_rad: i,
            raan_rad: raan,
            arg_periapsis_rad: argp,
            mean_anomaly_at_epoch_rad: m0,
            epoch_tdb_s: 0.0,
            mu_m3_per_s2: GM_SUN_M3_PER_S2,
        }
    }

    fn period_s(el: &ConicElements) -> f64 {
        TWO_PI * (cube(el.a_m) / el.mu_m3_per_s2).sqrt()
    }

    fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    }

    #[test]
    fn circular_orbit_quarter_period_matches_the_analytic_position() {
        let el = elements(AU_M, 0.0, 0.0, 0.0, 0.0, 0.0);
        let (r, v) = state_from_elements(&el, period_s(&el) / 4.0).unwrap();
        assert!(dist(r, [0.0, AU_M, 0.0]) / AU_M <= TOL_16, "r = {r:?}");
        let speed = (el.mu_m3_per_s2 / AU_M).sqrt();
        assert!(dist(v, [-speed, 0.0, 0.0]) / speed <= TOL_16, "v = {v:?}");
    }

    #[test]
    fn eccentric_orbit_conserves_energy_and_angular_momentum() {
        let el = elements(2.5 * AU_M, 0.9, 0.3, 1.0, 2.0, 0.7);
        let expected_energy = -el.mu_m3_per_s2 / (2.0 * el.a_m);
        let expected_h = (el.mu_m3_per_s2 * el.a_m * (1.0 - el.e * el.e)).sqrt();
        for k in 0..40 {
            let t = f64::from(k) * 0.37 * period_s(&el);
            let (r, v) = state_from_elements(&el, t).unwrap();
            let energy = 0.5 * norm(v) * norm(v) - el.mu_m3_per_s2 / norm(r);
            assert!(
                (energy - expected_energy).abs() / expected_energy.abs() <= TOL_17,
                "t = {t}"
            );
            let h = norm(cross(r, v));
            assert!((h - expected_h).abs() / expected_h <= TOL_17, "t = {t}");
        }
    }

    #[test]
    fn periastron_and_apoastron_distances() {
        let el = elements(AU_M, 0.9, 0.0, 0.0, 0.0, 0.0);
        let (r_peri, _) = state_from_elements(&el, 0.0).unwrap();
        assert!((norm(r_peri) - AU_M * 0.1).abs() / AU_M <= TOL_16);
        let (r_apo, _) = state_from_elements(&el, period_s(&el) / 2.0).unwrap();
        assert!((norm(r_apo) - AU_M * 1.9).abs() / AU_M <= TOL_17);
    }

    #[test]
    fn state_returns_after_whole_periods() {
        let el = elements(5.2 * AU_M, 0.048, 0.02, 1.7, 0.3, 4.0);
        let p = period_s(&el);
        let (r0, _) = state_from_elements(&el, 123_456.0).unwrap();
        for n in [1.0, 10.0, 1000.0] {
            let (r1, _) = state_from_elements(&el, 123_456.0 + n * p).unwrap();
            assert!(dist(r0, r1) / el.a_m <= TOL_16, "n = {n}");
        }
    }

    /// Grille d'orbites elliptiques, dont les cas dégénérés (circulaire, plan équatorial, rétrograde, polaire).
    fn grid() -> Vec<ConicElements> {
        let mut out = Vec::new();
        let half_pi = std::f64::consts::FRAC_PI_2;
        for &a in &[0.4 * AU_M, AU_M, 30.0 * AU_M, 1.0e3 * AU_M] {
            for &e in &[0.0, 1.0e-12, 0.0167, 0.5, 0.9, 0.99, 0.999, 0.9999] {
                for &i in &[0.0, 1.0e-14, 0.1, 1.2, half_pi, 2.5, std::f64::consts::PI] {
                    for &(raan, argp, m0) in &[
                        (0.0, 0.0, 0.0),
                        (1.0, 2.0, 3.0),
                        (5.9, 0.1, 6.2),
                        (3.0, 4.0, 0.5),
                    ] {
                        out.push(elements(a, e, i, raan, argp, m0));
                    }
                }
            }
        }
        out
    }

    #[test]
    fn round_trip_respects_tol_41_and_one_metre_for_planetary_orbits() {
        // TOL-41 (tolerances.md) : |dr| <= 20 eps a (1 + 0,05/(1 - e)) et |dv| <= 1e-9 |v| pour chaque orbite ;
        // saut <= 1 m (ENF-22) en plus pour a <= 30 au et e <= 0,99.
        let eps = f64::EPSILON;
        let (mut worst_ratio, mut worst_planetary_m) = (0.0_f64, 0.0_f64);
        for el in grid() {
            let bound_m = 20.0 * eps * el.a_m * (1.0 + 0.05 / (1.0 - el.e));
            for &t in &[0.0, 0.31 * period_s(&el), 7.77 * period_s(&el)] {
                let (r, v) = state_from_elements(&el, t).unwrap();
                let back = elements_from_state(r, v, el.mu_m3_per_s2, t).unwrap();
                let (r2, v2) = state_from_elements(&back, t).unwrap();
                let jump = dist(r, r2);
                worst_ratio = worst_ratio.max(jump / bound_m);
                assert!(
                    jump <= bound_m,
                    "TOL-41 : a = {}, e = {}, i = {} : {jump} m > {bound_m} m",
                    el.a_m,
                    el.e,
                    el.i_rad
                );
                assert!(
                    dist(v, v2) <= 1.0e-9 * norm(v),
                    "vitesse : a = {}, e = {}, i = {}",
                    el.a_m,
                    el.e,
                    el.i_rad
                );
                if el.a_m <= 30.0 * AU_M && el.e <= 0.99 {
                    worst_planetary_m = worst_planetary_m.max(jump);
                }
            }
        }
        println!(
            "kepler aller-retour : pire |dr| / borne TOL-41 = {worst_ratio:.3}, pire saut a <= 30 au et e <= 0,99 : {worst_planetary_m:e} m, {} orbites",
            grid().len()
        );
        assert!(
            worst_planetary_m <= ENF_22_JUMP_M,
            "saut {worst_planetary_m} m"
        );
    }

    #[test]
    fn elements_recovered_from_a_state_propagate_like_the_original() {
        let el = elements(2.5 * AU_M, 0.9, 2.5, 1.0, 2.0, 0.7);
        let (r, v) = state_from_elements(&el, 1.0e6).unwrap();
        let back = elements_from_state(r, v, el.mu_m3_per_s2, 1.0e6).unwrap();
        let t = 1.0e6 + 10.37 * period_s(&el);
        let (ra, _) = state_from_elements(&el, t).unwrap();
        let (rb, _) = state_from_elements(&back, t).unwrap();
        assert!(dist(ra, rb) / el.a_m <= TOL_17, "{}", dist(ra, rb) / el.a_m);
        assert!((back.a_m - el.a_m).abs() / el.a_m <= 1.0e-12);
        assert!((back.e - el.e).abs() <= 1.0e-12);
        assert!((back.i_rad - el.i_rad).abs() <= 1.0e-12);
    }

    #[test]
    fn kepler_equation_converges_for_every_anomaly_near_periastron() {
        // Balayage de 2e5 anomalies moyennes sur (-π, π] plus des M minuscules, e proche de 1 (revue indépendante :
        // Newton seul échouait 86 fois sur 2e5 à e = 0,99).
        let pi = std::f64::consts::PI;
        let n = 200_000_u32;
        for e in [0.99, 0.999, 0.999_999] {
            let sweep = (0..n).map(|k| -pi + 2.0 * pi * (f64::from(k) + 1.0) / f64::from(n));
            let tiny = [1e-12, 1e-9, 1e-6, 1e-3, 9.02e-3]
                .into_iter()
                .flat_map(|m: f64| [m, -m]);
            let (failures, worst) = kepler_sweep(e, sweep.chain(tiny));
            println!("kepler balayage e = {e} : {failures} échec(s), résidu max {worst:e}");
            assert_eq!(failures, 0, "e = {e}");
            assert!(worst <= 1.0e-14, "résidu {worst} à e = {e}");
        }
    }

    #[test]
    fn nearly_parabolic_orbit_converges() {
        let el = elements(10.0 * AU_M, 0.999_999, 0.4, 0.2, 0.3, 0.001);
        for k in 0..20 {
            let t = f64::from(k) * 0.05 * period_s(&el);
            assert!(state_from_elements(&el, t).is_ok());
        }
    }

    #[test]
    fn unbound_or_degenerate_inputs_are_refused() {
        let mu = GM_SUN_M3_PER_S2;
        let v_circ = (mu / AU_M).sqrt();
        // Hyperbolique (vitesse > vitesse de libération) et parabolique.
        assert!(elements_from_state([AU_M, 0.0, 0.0], [0.0, 2.0 * v_circ, 0.0], mu, 0.0).is_err());
        assert!(
            elements_from_state(
                [AU_M, 0.0, 0.0],
                [0.0, 2.0_f64.sqrt() * v_circ, 0.0],
                mu,
                0.0
            )
            .is_err()
        );
        // Mouvement rectiligne (moment cinétique nul), position nulle, mu non positif, entrée non finie.
        assert!(elements_from_state([AU_M, 0.0, 0.0], [v_circ, 0.0, 0.0], mu, 0.0).is_err());
        assert!(elements_from_state([0.0; 3], [0.0, v_circ, 0.0], mu, 0.0).is_err());
        assert!(elements_from_state([AU_M, 0.0, 0.0], [0.0, v_circ, 0.0], 0.0, 0.0).is_err());
        assert!(elements_from_state([f64::NAN, 0.0, 0.0], [0.0, v_circ, 0.0], mu, 0.0).is_err());
        let mut bad = elements(AU_M, 0.5, 0.0, 0.0, 0.0, 0.0);
        bad.e = 1.0;
        assert!(state_from_elements(&bad, 0.0).is_err());
        bad.e = 0.5;
        bad.a_m = -AU_M;
        assert!(state_from_elements(&bad, 0.0).is_err());
        let ok = elements(AU_M, 0.5, 0.0, 0.0, 0.0, 0.0);
        assert!(state_from_elements(&ok, f64::INFINITY).is_err());
    }

    #[test]
    fn results_are_bit_reproducible() {
        let el = elements(AU_M, 0.3, 0.5, 1.0, 2.0, 3.0);
        let a = state_from_elements(&el, 9.0e7).unwrap();
        let b = state_from_elements(&el, 9.0e7).unwrap();
        assert_eq!(a.0.map(f64::to_bits), b.0.map(f64::to_bits));
        assert_eq!(a.1.map(f64::to_bits), b.1.map(f64::to_bits));
    }
}
