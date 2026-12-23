//! Placement d'un corps par ses éléments (CRA § 4, ADR-0032 point 3) : plans de référence, centre (corps ou paire),
//! état posé `centre + Δ`, et relecture. L'aperçu et `create-body` appellent ces fonctions (G-6).

use pandora_events::EventError;
use pandora_model::StateVector;
use pandora_sim::constants::ECLIPTIC_J2000_OBLIQUITY_ARCSEC;
use pandora_sim::det_math::{cos, sin};
use pandora_sim::{ConicElements, SimError, elements_from_state, state_from_elements};
use serde::{Deserialize, Serialize};

use crate::bounds;

/// Plan de référence des éléments saisis, écrit dans la charge utile (G-5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReferencePlane {
    /// ICRF tourné autour de x de 84 381,448″ ; origine des longitudes : axe x ICRF.
    #[serde(rename = "ecliptic_j2000")]
    EclipticJ2000,
    /// Plan perpendiculaire au pôle du centre à `t_e` ; origine : nœud `(−sin α0, cos α0, 0)`.
    #[serde(rename = "center_equator")]
    CenterEquator,
    /// Plan équatorial ICRF ; origine : axe x. Choix manuel seulement.
    #[serde(rename = "icrf")]
    Icrf,
}

/// Base orthonormée d'un plan de référence, en ICRF : `x` origine des longitudes, `z` normale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlaneBasis {
    pub x: [f64; 3],
    pub y: [f64; 3],
    pub z: [f64; 3],
}

impl PlaneBasis {
    /// Composantes dans la base vers l'ICRF.
    pub fn to_icrf(&self, v: [f64; 3]) -> [f64; 3] {
        std::array::from_fn(|c| v[0] * self.x[c] + v[1] * self.y[c] + v[2] * self.z[c])
    }

    /// ICRF vers les composantes dans la base.
    pub fn to_plane(&self, v: [f64; 3]) -> [f64; 3] {
        let dot = |a: [f64; 3]| a[0] * v[0] + a[1] * v[1] + a[2] * v[2];
        [dot(self.x), dot(self.y), dot(self.z)]
    }
}

/// Base du plan `plane`. `pole_radec_rad` : `(α0, δ0)` du centre à `t_e`, s'il en a un (δ0 non borné, comme `IauPole`).
/// Rend aussi le plan effectivement employé, à écrire et afficher : `center_equator` sans pôle devient `ecliptic_j2000`.
pub fn reference_basis(
    plane: ReferencePlane,
    pole_radec_rad: Option<(f64, f64)>,
) -> (ReferencePlane, PlaneBasis) {
    match (plane, pole_radec_rad) {
        (ReferencePlane::Icrf, _) => (
            plane,
            PlaneBasis {
                x: [1.0, 0.0, 0.0],
                y: [0.0, 1.0, 0.0],
                z: [0.0, 0.0, 1.0],
            },
        ),
        (ReferencePlane::CenterEquator, Some((alpha, delta))) => {
            let (sa, ca) = (sin(alpha), cos(alpha));
            let (sd, cd) = (sin(delta), cos(delta));
            (
                plane,
                PlaneBasis {
                    x: [-sa, ca, 0.0],
                    y: [-sd * ca, -sd * sa, cd],
                    z: [cd * ca, cd * sa, sd],
                },
            )
        }
        (ReferencePlane::EclipticJ2000, _) | (ReferencePlane::CenterEquator, None) => {
            let eps = ECLIPTIC_J2000_OBLIQUITY_ARCSEC / 3600.0 * std::f64::consts::PI / 180.0;
            let (s, c) = (sin(eps), cos(eps));
            (
                ReferencePlane::EclipticJ2000,
                PlaneBasis {
                    x: [1.0, 0.0, 0.0],
                    y: [0.0, c, s],
                    z: [0.0, -s, c],
                },
            )
        }
    }
}

/// Nature du centre d'une orbite, pour le choix du plan par défaut.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CentreKind {
    Star,
    Pair,
    /// Planète ou autre corps.
    Body,
}

/// Plan par défaut (CRA § 4, G-5). Système isolé et saisie par position et vitesse : `ecliptic_j2000`.
pub fn default_plane(centre: CentreKind, has_pole: bool) -> ReferencePlane {
    match centre {
        CentreKind::Body if has_pole => ReferencePlane::CenterEquator,
        _ => ReferencePlane::EclipticJ2000,
    }
}

/// Centre d'une orbite à `t_e` : un corps, ou le barycentre d'une paire.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Centre {
    pub position_m: [f64; 3],
    pub velocity_m_per_s: [f64; 3],
    /// `μ_centre`. Planète qui porte des lunes repliées : le GM intégré `μ_P'`.
    pub gm_m3_per_s2: f64,
}

impl Centre {
    /// Barycentre de deux corps : `r_c = (μ1 r1 + μ2 r2)/(μ1 + μ2)`, de même pour `v_c`.
    pub fn pair(a: &Centre, b: &Centre) -> Centre {
        let gm = a.gm_m3_per_s2 + b.gm_m3_per_s2;
        let mean = |x: [f64; 3], y: [f64; 3]| {
            std::array::from_fn(|c| (a.gm_m3_per_s2 * x[c] + b.gm_m3_per_s2 * y[c]) / gm)
        };
        Centre {
            position_m: mean(a.position_m, b.position_m),
            velocity_m_per_s: mean(a.velocity_m_per_s, b.velocity_m_per_s),
            gm_m3_per_s2: gm,
        }
    }
}

/// Éléments saisis, dans le plan de référence, à `t_e`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrbitElements {
    pub semi_major_axis_m: f64,
    pub eccentricity: f64,
    pub inclination_rad: f64,
    pub ascending_node_rad: f64,
    pub arg_periapsis_rad: f64,
    pub mean_anomaly_rad: f64,
}

fn out_of_bounds(quantity: &str, value: f64) -> EventError {
    EventError::OutOfBounds {
        quantity: quantity.to_owned(),
        value,
    }
}

fn norm(v: [f64; 3]) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

/// Bornes des éléments saisis, sans le centre : `a > 0`, `0 ≤ e < 1`, `i` dans [0 ; π], angles finis, apoastre seul au
/// plus à [`bounds::POSITION_MAX_M`].
///
/// # Errors
/// `OutOfBounds`, nommé par l'élément.
pub fn check_elements(elements: &OrbitElements) -> Result<(), EventError> {
    let a = elements.semi_major_axis_m;
    let e = elements.eccentricity;
    let i = elements.inclination_rad;
    if !(a.is_finite() && a > 0.0) {
        return Err(out_of_bounds("semi_major_axis", a));
    }
    if !(0.0..1.0).contains(&e) {
        return Err(out_of_bounds("eccentricity", e));
    }
    if !(0.0..=std::f64::consts::PI).contains(&i) {
        return Err(out_of_bounds("inclination", i));
    }
    for (name, value) in [
        ("ascending_node", elements.ascending_node_rad),
        ("arg_periapsis", elements.arg_periapsis_rad),
        ("mean_anomaly", elements.mean_anomaly_rad),
    ] {
        if !value.is_finite() {
            return Err(out_of_bounds(name, value));
        }
    }
    let apoapsis = a * (1.0 + e);
    if apoapsis > bounds::POSITION_MAX_M {
        return Err(out_of_bounds("position", apoapsis));
    }
    Ok(())
}

/// État posé `r = r_c + Δr`, `v = v_c + Δv` à `t_e`, avec `μ = μ_centre + μ_créé`.
///
/// # Errors
/// `OutOfBounds` : élément non fini, `a <= 0`, `e` hors de [0 ; 1[, inclinaison hors de [0 ; π], `|r_c| + a(1 + e)` au-delà
/// de [`bounds::POSITION_MAX_M`] (EF-48 (2)), ou état hors bornes (`bounds::check_state`). `InvalidPayload` : GM ou instant
/// inutilisable.
pub fn state_from_orbit(
    centre: &Centre,
    gm_new_m3_per_s2: f64,
    plane: &PlaneBasis,
    elements: &OrbitElements,
    t_e_tdb_s: f64,
) -> Result<StateVector, EventError> {
    check_elements(elements)?;
    let a = elements.semi_major_axis_m;
    let e = elements.eccentricity;
    let i = elements.inclination_rad;
    let reach = norm(centre.position_m) + a * (1.0 + e);
    if reach.is_nan() || reach > bounds::POSITION_MAX_M {
        return Err(out_of_bounds("position", reach));
    }
    let conic = ConicElements {
        a_m: a,
        e,
        i_rad: i,
        raan_rad: elements.ascending_node_rad,
        arg_periapsis_rad: elements.arg_periapsis_rad,
        mean_anomaly_at_epoch_rad: elements.mean_anomaly_rad,
        epoch_tdb_s: t_e_tdb_s,
        mu_m3_per_s2: centre.gm_m3_per_s2 + gm_new_m3_per_s2,
    };
    let (dr, dv) = state_from_elements(&conic, t_e_tdb_s)
        .map_err(|e| EventError::InvalidPayload(e.to_string()))?;
    let (dr, dv) = (plane.to_icrf(dr), plane.to_icrf(dv));
    let state = StateVector {
        position_m: std::array::from_fn(|c| centre.position_m[c] + dr[c]),
        velocity_m_per_s: std::array::from_fn(|c| centre.velocity_m_per_s[c] + dv[c]),
    };
    bounds::check_state(&state)?;
    Ok(state)
}

/// Éléments d'un état par rapport à `centre`, dans le plan `plane`. `ω` n'a pas de sens si `e = 0`, ni `Ω` si `i = 0` ou π.
///
/// # Errors
/// Celles de `sim::kepler::elements_from_state` (orbite non liée, rectiligne, état non fini).
pub fn orbit_from_state(
    centre: &Centre,
    gm_new_m3_per_s2: f64,
    plane: &PlaneBasis,
    state: &StateVector,
    t_tdb_s: f64,
) -> Result<OrbitElements, SimError> {
    let dr = std::array::from_fn(|c| state.position_m[c] - centre.position_m[c]);
    let dv = std::array::from_fn(|c| state.velocity_m_per_s[c] - centre.velocity_m_per_s[c]);
    let el = elements_from_state(
        plane.to_plane(dr),
        plane.to_plane(dv),
        centre.gm_m3_per_s2 + gm_new_m3_per_s2,
        t_tdb_s,
    )?;
    Ok(OrbitElements {
        semi_major_axis_m: el.a_m,
        eccentricity: el.e,
        inclination_rad: el.i_rad,
        ascending_node_rad: el.raan_rad,
        arg_periapsis_rad: el.arg_periapsis_rad,
        mean_anomaly_rad: el.mean_anomaly_at_epoch_rad,
    })
}
