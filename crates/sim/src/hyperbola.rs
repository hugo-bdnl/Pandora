//! Trajectoires non liées (lot A5a d'E2.2a) : état d'un visiteur depuis sa vitesse d'arrivée, et sa relecture
//! (`docs/physics/evenements-astres.md` § 3.2), plus la propagation à deux corps par variables universelles du retard
//! `DT` de la force non gravitationnelle (§ 3.1). `kepler` reste réservé aux ellipses : ses formules et ses bits ne
//! changent pas. Transcendantes par `det_math`, angles en radians, axes ICRF.

use crate::det_math::{asinh, atan2, cbrt, cos, cosh, sin, sinh};
use crate::kepler::{ecliptic_to_icrf, icrf_to_ecliptic, wrap_two_pi};
use crate::state::SimError;

/// En dessous, la provenance est le pôle de l'écliptique : le repère `T, R` prend l'axe x (§ 3.2).
const POLAR_SOURCE_LIMIT: f64 = 1.0e-9;
const MAX_ITERATIONS: u32 = 200;

/// Ce qui définit un visiteur autour de son centre. `side_rad` : le côté par lequel il passe (`θ`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Arrival {
    pub v_inf_m_per_s: f64,
    /// Provenance, écliptique J2000.
    pub source_longitude_rad: f64,
    pub source_latitude_rad: f64,
    /// Distance minimale au centre, sans les planètes.
    pub periapsis_m: f64,
    /// `t - t_q`.
    pub since_periapsis_s: f64,
    pub side_rad: f64,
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

fn combine(a: f64, x: [f64; 3], b: f64, y: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|k| a * x[k] + b * y[k])
}

fn norm(a: [f64; 3]) -> f64 {
    dot(a, a).sqrt()
}

fn invalid(what: &str) -> SimError {
    SimError::Invalid(format!("trajectoire non liée : {what}"))
}

/// Direction `ŝ` de l'asymptote d'arrivée (ICRF), à l'opposé de la provenance écliptique.
fn arrival_direction(longitude_rad: f64, latitude_rad: f64) -> [f64; 3] {
    let (sb, cb) = (sin(latitude_rad), cos(latitude_rad));
    let (sl, cl) = (sin(longitude_rad), cos(longitude_rad));
    ecliptic_to_icrf([-cb * cl, -cb * sl, -sb])
}

/// Base `(T̂, R̂)` du plan perpendiculaire à l'asymptote d'arrivée `ŝ`.
fn side_basis(s: [f64; 3]) -> ([f64; 3], [f64; 3]) {
    let t = cross(s, ecliptic_to_icrf([0.0, 0.0, 1.0]));
    let n = norm(t);
    let t = if n <= POLAR_SOURCE_LIMIT {
        [1.0, 0.0, 0.0]
    } else {
        scale(t, 1.0 / n)
    };
    (t, cross(s, t))
}

/// `sinh H - H` sans perte près de zéro.
fn sinh_minus(h: f64) -> f64 {
    if h.abs() >= 0.1 {
        return sinh(h) - h;
    }
    let h2 = h * h;
    h * h2 / 6.0 * (1.0 + h2 / 20.0 * (1.0 + h2 / 42.0 * (1.0 + h2 / 72.0)))
}

/// Résout `em1 sinh H + (sinh H - H) = |M|` : la fonction est convexe et le départ est au-delà de la racine, la suite de
/// Newton descend sans la dépasser ; elle s'arrête au premier pas qui ne descend plus.
fn solve_hyperbolic(m_abs: f64, em1: f64) -> Result<f64, SimError> {
    if m_abs == 0.0 {
        return Ok(0.0);
    }
    let mut h = asinh(m_abs / em1).min(cbrt(6.0 * m_abs));
    for _ in 0..MAX_ITERATIONS {
        let f = em1 * sinh(h) + sinh_minus(h) - m_abs;
        let half = sinh(0.5 * h);
        let slope = em1 * cosh(h) + 2.0 * half * half;
        let next = h - f / slope;
        if !(next < h && next > 0.0) {
            return Ok(h);
        }
        h = next;
    }
    Err(SimError::Integration(format!(
        "équation de Kepler hyperbolique sans convergence (|M| = {m_abs}, e - 1 = {em1})"
    )))
}

/// Position et vitesse RELATIVES au centre (GM `mu` = centre + objet), axes ICRF (§ 3.2).
///
/// # Errors
/// Entrée non finie, `mu`, `v_inf` ou `q` non strictement positifs.
pub fn arrival_state(mu: f64, a: &Arrival) -> Result<([f64; 3], [f64; 3]), SimError> {
    let finite = [
        mu,
        a.v_inf_m_per_s,
        a.source_longitude_rad,
        a.source_latitude_rad,
        a.periapsis_m,
        a.since_periapsis_s,
        a.side_rad,
    ]
    .iter()
    .all(|v| v.is_finite());
    if !(finite && mu > 0.0 && a.v_inf_m_per_s > 0.0 && a.periapsis_m > 0.0) {
        return Err(invalid("entrées finies, GM, v_inf et q > 0 exigés"));
    }
    let s = arrival_direction(a.source_longitude_rad, a.source_latitude_rad);
    let (t, r_hat) = side_basis(s);
    let b = combine(cos(a.side_rad), t, sin(a.side_rad), r_hat);
    let v2 = a.v_inf_m_per_s * a.v_inf_m_per_s;
    let em1 = a.periapsis_m * v2 / mu;
    let e = 1.0 + em1;
    let root = (em1 * (e + 1.0)).sqrt();
    let sine = root / e;
    let p = combine(1.0 / e, s, sine, b);
    let q = combine(sine, s, -1.0 / e, b);
    let semi = mu / v2;
    let m = a.v_inf_m_per_s * v2 * a.since_periapsis_s / mu;
    let h = solve_hyperbolic(m.abs(), em1)?.copysign(m);
    let half = sinh(0.5 * h);
    let radius = semi * (em1 + 2.0 * e * half * half);
    let x = semi * (em1 - 2.0 * half * half);
    let y = semi * root * sinh(h);
    let speed = (mu * semi).sqrt() / radius;
    Ok((
        combine(x, p, y, q),
        combine(-speed * sinh(h), p, speed * root * cosh(h), q),
    ))
}

/// Relecture d'un état relatif non lié : les entrées de [`arrival_state`] et l'excentricité.
///
/// # Errors
/// Orbite liée, rectiligne, ou entrée non finie.
pub fn read_arrival(mu: f64, r: [f64; 3], v: [f64; 3]) -> Result<(Arrival, f64), SimError> {
    if !(mu.is_finite() && mu > 0.0 && r.iter().chain(&v).all(|c| c.is_finite())) {
        return Err(invalid("état non fini ou GM non strictement positif"));
    }
    let d = norm(r);
    let h = cross(r, v);
    let h2 = dot(h, h);
    let v_inf2 = dot(v, v) - 2.0 * mu / d;
    if !(d > 0.0 && h2 > 0.0 && v_inf2 > 0.0) {
        return Err(invalid("orbite liée ou rectiligne"));
    }
    let v_inf = v_inf2.sqrt();
    let semi = mu / v_inf2;
    // e² - 1 = h² / (a mu) : calculé tel quel, sans soustraire 1 à e.
    let e2m1 = h2 / (semi * mu);
    let e = (1.0 + e2m1).sqrt();
    let periapsis = h2 / (mu * (1.0 + e));
    let vxh = cross(v, h);
    let ecc = std::array::from_fn::<f64, 3, _>(|k| vxh[k] / mu - r[k] / d);
    let p = scale(ecc, 1.0 / norm(ecc));
    let normal = scale(h, 1.0 / h2.sqrt());
    let s = combine(1.0 / e, p, e2m1.sqrt() / e, cross(normal, p));
    let b = combine(1.0, p, -dot(p, s), s);
    let source = icrf_to_ecliptic(scale(s, -1.0));
    let longitude = wrap_two_pi(atan2(source[1], source[0]));
    let latitude = atan2(
        source[2],
        (source[0] * source[0] + source[1] * source[1]).sqrt(),
    );
    // La base du côté est celle que `arrival_state` reconstruira : près du pôle, un bit de `ŝ` la fait tourner.
    let (t, r_hat) = side_basis(arrival_direction(longitude, latitude));
    let sh = dot(r, v) / ((mu * semi).sqrt() * e);
    let anomaly = asinh(sh);
    // `e - 1` sans soustraction : près de la parabole il ne resterait que du bruit.
    let m = e2m1 / (e + 1.0) * sh + sinh_minus(anomaly);
    Ok((
        Arrival {
            v_inf_m_per_s: v_inf,
            source_longitude_rad: longitude,
            source_latitude_rad: latitude,
            periapsis_m: periapsis,
            since_periapsis_s: m * semi / v_inf,
            side_rad: wrap_two_pi(atan2(dot(b, r_hat), dot(b, t))),
        },
        e,
    ))
}

/// Demi-angle de déviation `asin(1/e)` d'une hyperbole.
pub fn half_deflection_rad(e: f64) -> f64 {
    atan2(1.0, ((e - 1.0) * (e + 1.0)).sqrt())
}

/// Fonctions de Stumpff `C2(z)`, `C3(z)`.
fn stumpff(z: f64) -> (f64, f64) {
    if z.abs() < 0.1 {
        let c2 = 0.5 - z / 24.0 * (1.0 - z / 30.0 * (1.0 - z / 56.0 * (1.0 - z / 90.0)));
        let c3 = 1.0 / 6.0 - z / 120.0 * (1.0 - z / 42.0 * (1.0 - z / 72.0 * (1.0 - z / 110.0)));
        (c2, c3)
    } else if z > 0.0 {
        let q = z.sqrt();
        ((1.0 - cos(q)) / z, (q - sin(q)) / (z * q))
    } else {
        let q = (-z).sqrt();
        ((cosh(q) - 1.0) / -z, (sinh(q) - q) / (-z * q))
    }
}

/// Position à deux corps `dt_s` après l'état `(r, v)` (variables universelles : ellipse comme hyperbole). Pensée pour des
/// durées courtes devant l'orbite (quelques dizaines de jours).
pub fn universal_position(r: [f64; 3], v: [f64; 3], mu: f64, dt_s: f64) -> [f64; 3] {
    let r0 = norm(r);
    let root = mu.sqrt();
    let alpha = 2.0 / r0 - dot(v, v) / mu;
    let sigma = dot(r, v) / root;
    let mut x = root * dt_s / r0;
    // Newton encadré : `f` croît avec `x` (sa pente est la distance), mais sur une orbite très hyperbolique le départ peut
    // déborder ou n'avancer qu'à petits pas ; on coupe alors l'intervalle.
    let (mut lo, mut hi) = if dt_s < 0.0 {
        (f64::NEG_INFINITY, 0.0)
    } else {
        (0.0, f64::INFINITY)
    };
    let mut last_step = f64::INFINITY;
    for _ in 0..200 {
        let z = alpha * x * x;
        let (c2, c3) = stumpff(z);
        let f = sigma * x * x * c2 + (1.0 - alpha * r0) * x * x * x * c3 + r0 * x - root * dt_s;
        let slope = sigma * x * (1.0 - z * c3) + (1.0 - alpha * r0) * x * x * c2 + r0;
        // Un débordement ne vient que de trop loin du départ.
        if f > 0.0 || (!f.is_finite() && x > 0.0) {
            hi = x;
        } else {
            lo = x;
        }
        let mut next = x - f / slope;
        let slow = lo.is_finite() && hi.is_finite() && (next - x).abs() > 0.5 * last_step;
        if !next.is_finite() || next < lo || next > hi || slow {
            next = if lo.is_finite() && hi.is_finite() {
                0.5 * (lo + hi)
            } else {
                2.0 * x
            };
        }
        last_step = (next - x).abs();
        x = next;
        if last_step <= 1.0e-14 * x.abs() {
            break;
        }
    }
    let (c2, c3) = stumpff(alpha * x * x);
    combine(1.0 - x * x / r0 * c2, r, dt_s - x * x * x / root * c3, v)
}
