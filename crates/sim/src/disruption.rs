//! Rupture par marée : part liée, part échappée et états des amas (`docs/physics/evenements-astres.md` § 2.2 et § 2.3,
//! « EVA »). Seule source des formules : l'événement et sa prévision les appellent. Fonctions pures, en GM.
//!
//! `[MP20]` fige l'énergie de chaque élément à l'instant de rupture ; la construction des deux amas est celle de
//! Pandora (EVA § 2.3, non publiée).

use crate::det_math;

/// Deux amas si `FRACTION_MIN <= f <= FRACTION_MAX` (EVA § 2.2, convention).
pub const TWO_CLUSTERS_FRACTION_MIN: f64 = 0.01;
pub const TWO_CLUSTERS_FRACTION_MAX: f64 = 0.99;
/// Et `d / R_S >= 10` (EVA § 2.2, convention).
pub const TWO_CLUSTERS_MIN_DISTANCE_RADII: f64 = 10.0;
/// Rayon à partir duquel une planète naine est rompue comme une planète (EVA § 2.1 : convention ; Pluton, pas Cérès), m.
pub const DWARF_PLANET_MIN_RADIUS_M: f64 = 500.0e3;
/// Écart des deux amas : `κ = min(6 ; 0,35 d/R_S)` rayons (EVA § 2.3).
const SPACING_MAX_RADII: f64 = 6.0;
const SPACING_PER_DISTANCE: f64 = 0.35;
/// Itérations de Newton sur `w` (EVA § 2.3).
const VELOCITY_ITERATIONS: usize = 5;

/// Un amas, rapporté à l'astre rompu : positions et vitesses s'AJOUTENT à son état.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cluster {
    pub gm_m3_per_s2: f64,
    /// `R_S (m / M_S)^(1/3)` : densité constante (EVA § 2.4).
    pub radius_m: f64,
    pub offset_m: [f64; 3],
    pub velocity_change_m_per_s: [f64; 3],
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TwoClusters {
    pub bound: Cluster,
    pub escaped: Cluster,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Breakup {
    pub distance_m: f64,
    /// `s = (2μ/v² − d) / R_S` ; infini si `v = 0`.
    pub s: f64,
    /// Part échappée `f`.
    pub escaped_fraction: f64,
    /// Centre de masse de la part échappée, m, compté vers l'extérieur ; 0 hors de `-1 < s < 1`.
    pub z_u_m: f64,
    /// `None` : un seul amas, de même masse, même position, même vitesse.
    pub clusters: Option<TwoClusters>,
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// `(f, z_u / R_S)` de `s`.
fn escaped(s: f64) -> (f64, f64) {
    if s >= 1.0 {
        (0.0, 0.0)
    } else if s <= -1.0 {
        (1.0, 0.0)
    } else {
        let f = (1.0 - s) * (1.0 - s) * (2.0 + s) / 4.0;
        (f, 3.0 * (1.0 + s) * (1.0 + s) / (4.0 * (2.0 + s)))
    }
}

/// Rupture de `S` (GM `mu_s`, rayon `r_s_m`) dont l'état relatif à `P` (GM `mu_p`) est `(r, v)`.
pub fn tidal_breakup(
    mu_p: f64,
    mu_s: f64,
    r_s_m: f64,
    r_rel_m: [f64; 3],
    v_rel_m_per_s: [f64; 3],
) -> Breakup {
    let mu = mu_p + mu_s;
    let d = dot(r_rel_m, r_rel_m).sqrt();
    let speed = dot(v_rel_m_per_s, v_rel_m_per_s).sqrt();
    let s = (2.0 * mu / (speed * speed) - d) / r_s_m;
    let (f, z_u_radii) = escaped(s);
    let z_u_m = z_u_radii * r_s_m;
    let two = (TWO_CLUSTERS_FRACTION_MIN..=TWO_CLUSTERS_FRACTION_MAX).contains(&f)
        && d / r_s_m >= TWO_CLUSTERS_MIN_DISTANCE_RADII;
    let clusters = two
        .then(|| {
            two_clusters(&Split {
                mu,
                mu_s,
                r_s_m,
                d,
                speed,
                f,
                z_u_m,
                u: r_rel_m.map(|x| x / d),
                w_hat: v_rel_m_per_s.map(|x| x / speed),
            })
        })
        .flatten();
    Breakup {
        distance_m: d,
        s,
        escaped_fraction: f,
        z_u_m,
        clusters,
    }
}

struct Split {
    mu: f64,
    mu_s: f64,
    r_s_m: f64,
    d: f64,
    speed: f64,
    f: f64,
    z_u_m: f64,
    u: [f64; 3],
    w_hat: [f64; 3],
}

fn two_clusters(p: &Split) -> Option<TwoClusters> {
    let f = p.f;
    let kappa = SPACING_MAX_RADII.min(SPACING_PER_DISTANCE * p.d / p.r_s_m);
    let (z_u, z_b) = (p.z_u_m, -f * p.z_u_m / (1.0 - f));
    let (big_u, big_b) = ((1.0 - f) * kappa * p.r_s_m, -f * kappa * p.r_s_m);
    let potential = |z: f64| p.mu / (p.d + z);
    // Écart d'énergie à reproduire, corrigé des positions de naissance.
    let gap = potential(z_b) - potential(z_u) + potential(big_u) - potential(big_b);
    let v = p.speed;
    let mut w = gap / v;
    for _ in 0..VELOCITY_ITERATIONS {
        let (fast, slow) = (v + (1.0 - f) * w, v - f * w);
        w -= ((fast * fast - slow * slow) / 2.0 - gap) / v;
    }
    if !w.is_finite() {
        return None;
    }
    let gm_escaped = f * p.mu_s;
    let cluster = |gm: f64, share: f64, z: f64, dv: f64| Cluster {
        gm_m3_per_s2: gm,
        radius_m: p.r_s_m * det_math::cbrt(share),
        offset_m: p.u.map(|x| z * x),
        velocity_change_m_per_s: p.w_hat.map(|x| dv * x),
    };
    Some(TwoClusters {
        bound: cluster(p.mu_s - gm_escaped, 1.0 - f, big_b, -f * w),
        escaped: cluster(gm_escaped, f, big_u, (1.0 - f) * w),
    })
}
