//! Orientation d'un astre créé (CRA § 5) : inclinaison vers pôle et `W0`, changements de période et d'inclinaison, limite
//! de cohésion. Radians ; `α0` et `W0` dans [0 ; 2π[ (contrat du magasin, `keys::POLE_RIGHT_ASCENSION`,
//! `keys::PRIME_MERIDIAN_J2000`). Les évaluations dans le temps passent par `IauPole` (degrés et jours).

use pandora_model::StateVector;
use pandora_sim::det_math::{atan2, cos, sin};
use pandora_sim::kepler::wrap_two_pi;
use pandora_sim::{IauPole, SimError};

use super::placement::{Centre, PlaneBasis, orbit_from_state};

/// Sous cette valeur de `√(k_x² + k_y²)`, le pôle est à la verticale : `α0 = 0` (CRA § 5 étape 3).
const POLE_VERTICAL_LIMIT: f64 = 1.0e-12;
/// Sous cette valeur de `sin i`, le nœud d'une orbite OSCULATRICE n'est que de l'arrondi : l'origine du plan est reprise.
/// Convention du code (CRA § 5 ne le dit pas) ; ne concerne pas la saisie, où `Ω` est pris tel quel.
const FLAT_ORBIT_SIN_LIMIT: f64 = 1.0e-12;

/// Repère de l'orbite saisie, en ICRF : normale `h` et direction `n` du nœud ascendant.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OrbitBasis {
    pub normal: [f64; 3],
    pub node: [f64; 3],
}

/// `ĥ` et `n̂` d'une orbite d'inclinaison et de nœud donnés dans `plane`. Sans orbite : `(0, 0)`, soit la normale du plan
/// et son origine des longitudes.
pub fn orbit_basis(plane: &PlaneBasis, inclination_rad: f64, node_rad: f64) -> OrbitBasis {
    let (si, ci) = (sin(inclination_rad), cos(inclination_rad));
    let (so, co) = (sin(node_rad), cos(node_rad));
    OrbitBasis {
        normal: plane.to_icrf([si * so, -si * co, ci]),
        node: plane.to_icrf([co, so, 0.0]),
    }
}

/// Pôle de rotation en ICRF.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PoleRadec {
    /// Ascension droite, dans [0 ; 2π[.
    pub alpha0_rad: f64,
    pub delta0_rad: f64,
}

/// Pôle `k = cos ε ĥ + sin ε (ĥ × n̂)` (CRA § 5 étapes 2 et 3 ; la direction de l'inclinaison est une convention).
pub fn pole_from_obliquity(basis: &OrbitBasis, obliquity_rad: f64) -> PoleRadec {
    let (h, n) = (basis.normal, basis.node);
    let across = [
        h[1] * n[2] - h[2] * n[1],
        h[2] * n[0] - h[0] * n[2],
        h[0] * n[1] - h[1] * n[0],
    ];
    let (s, c) = (sin(obliquity_rad), cos(obliquity_rad));
    let k: [f64; 3] = std::array::from_fn(|i| c * h[i] + s * across[i]);
    let horizontal = (k[0] * k[0] + k[1] * k[1]).sqrt();
    PoleRadec {
        alpha0_rad: if horizontal < POLE_VERTICAL_LIMIT {
            0.0
        } else {
            wrap_two_pi(atan2(k[1], k[0]))
        },
        delta0_rad: atan2(k[2], horizontal),
    }
}

/// `W0` en radians pour un `W` donné en degrés à l'instant `t` : `W0 = W − Ẇ d(t)`, modulo un tour.
fn meridian_at_j2000(w_deg: f64, period_s: f64, t_tdb_s: f64) -> f64 {
    let rate_deg_per_day = 360.0 * 86_400.0 / period_s;
    let w0_deg = (w_deg - rate_deg_per_day * (t_tdb_s / 86_400.0)).rem_euclid(360.0);
    wrap_two_pi(w0_deg * std::f64::consts::PI / 180.0)
}

/// `W0` à la création : méridien origine au nœud à `t_e` (CRA § 5 étape 4). `period_s` > 0.
pub fn prime_meridian_at_creation(period_s: f64, t_e_tdb_s: f64) -> f64 {
    meridian_at_j2000(0.0, period_s, t_e_tdb_s)
}

/// `W0'` après un changement de période à `t_m`, sans saut d'image (CRA § 5 étape 5).
///
/// # Errors
/// Celles d'`IauPole::uniform_rotation` (période non strictement positive, `W0` non fini).
pub fn prime_meridian_after_period_change(
    w0_rad: f64,
    old_period_s: f64,
    new_period_s: f64,
    t_m_tdb_s: f64,
) -> Result<f64, SimError> {
    let old = IauPole::uniform_rotation(0.0, 0.0, w0_rad, old_period_s)?;
    let w_deg = old
        .prime_meridian_deg(t_m_tdb_s)
        .ok_or_else(|| SimError::Invalid("orientation : méridien absent".into()))?;
    if !(new_period_s.is_finite() && new_period_s > 0.0) {
        return Err(SimError::Invalid(
            "orientation : période de rotation non strictement positive".into(),
        ));
    }
    Ok(meridian_at_j2000(w_deg, new_period_s, t_m_tdb_s))
}

/// Pôle après un changement d'inclinaison (CRA § 5 étape 5) : orbite osculatrice autour du même centre, ou plan de
/// référence si le centre a disparu (`None`) ou si l'orbite n'est plus liée. `W0` ne change pas.
pub fn pole_after_obliquity_change(
    plane: &PlaneBasis,
    centre: Option<&Centre>,
    gm_body_m3_per_s2: f64,
    state: &StateVector,
    obliquity_rad: f64,
) -> PoleRadec {
    let osculating = centre.and_then(|c| {
        // L'instant n'entre pas dans i ni Ω.
        orbit_from_state(c, gm_body_m3_per_s2, plane, state, 0.0).ok()
    });
    let basis = match osculating {
        Some(el) if sin(el.inclination_rad).abs() >= FLAT_ORBIT_SIN_LIMIT => {
            orbit_basis(plane, el.inclination_rad, el.ascending_node_rad)
        }
        // Orbite dans le plan : même normale (ou son opposée, rétrograde), origine du plan.
        Some(el) => orbit_basis(plane, el.inclination_rad, 0.0),
        None => orbit_basis(plane, 0.0, 0.0),
    };
    pole_from_obliquity(&basis, obliquity_rad)
}

/// Période de rotation sous laquelle l'équateur dépasse la vitesse orbitale : `2π √(R³/GM)`, s.
pub fn breakup_period_s(radius_m: f64, gm_m3_per_s2: f64) -> f64 {
    2.0 * std::f64::consts::PI * (radius_m * radius_m * radius_m / gm_m3_per_s2).sqrt()
}

/// TX-18 : « rotation plus rapide que la limite de cohésion » (non bloquant ; aplatissement ignoré).
pub fn exceeds_cohesion_limit(period_s: f64, radius_m: f64, gm_m3_per_s2: f64) -> bool {
    period_s < breakup_period_s(radius_m, gm_m3_per_s2)
}
