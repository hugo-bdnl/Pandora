//! Visiteur interstellaire inventé (lot A5a d'E2.2a, EF-39 ; `docs/physics/evenements-astres.md` § 3.2) : de la saisie à
//! l'état posé. `spawn-body` l'appelle à `apply`, l'interface pour son aperçu : mêmes bits.
//!
//! Pas de force non gravitationnelle. À partir de 10¹⁶ kg c'est un corps massif, au-dessous une masse-test
//! (`events::spawn::is_massive`). La distance et la date saisies valent sans les planètes (TX-58).

use pandora_events::{EventContext, EventError};
use pandora_model::Category;
use pandora_model::{ObjectId, RegionId, StateVector, keys};
use pandora_sim::constants::GRAVITATIONAL_CONSTANT_M3_PER_KG_S2;
use pandora_sim::hyperbola::{Arrival, arrival_state, half_deflection_rad};
use serde::{Deserialize, Serialize};

use super::input::CentreRef;
use super::scene::resolve_centre;
use crate::bounds;
use crate::categories::{Star, is_remnant};

/// Sous cette vitesse d'arrivée, l'objet resterait presque lié : refus (§ 3.2, TX-59).
pub const VISITOR_MIN_V_INF_M_PER_S: f64 = 1_000.0;

/// La saisie d'un visiteur : la trajectoire de la charge utile de `spawn-body` (`"frame": "visitor"`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VisitorPath {
    /// Le Soleil, une autre étoile, un reste ou une paire.
    pub center: CentreRef,
    pub v_inf_m_per_s: f64,
    /// Provenance, écliptique J2000.
    pub source_longitude_rad: f64,
    pub source_latitude_rad: f64,
    /// Distance minimale au centre.
    pub periapsis_m: f64,
    pub passage_tdb_s: f64,
    /// Côté du passage `θ`.
    #[serde(default)]
    pub side_rad: f64,
}

/// L'état posé et ce que le formulaire dit de la trajectoire.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VisitorPose {
    /// Repère local de la région, à `t_e`.
    pub state: StateVector,
    pub eccentricity: f64,
    /// Déviation totale de la direction, rad.
    pub deflection_rad: f64,
    /// Le centre, si la distance minimale passe sous son rayon (TX-61) ; `None` pour une paire.
    pub impact_expected: Option<ObjectId>,
}

/// Masse d'une sphère de `diameter_m` et de masse volumique `density_kg_per_m3`.
pub fn visitor_mass_kg(diameter_m: f64, density_kg_per_m3: f64) -> f64 {
    density_kg_per_m3 * std::f64::consts::PI / 6.0 * diameter_m * diameter_m * diameter_m
}

/// Bornes de la saisie, sans lire le monde.
///
/// # Errors
/// `VisitorTooSlow` sous 1 km/s ; `OutOfBounds` ou `InvalidPayload` sinon.
pub fn check_visitor(path: &VisitorPath) -> Result<(), EventError> {
    let finite = [
        path.v_inf_m_per_s,
        path.source_longitude_rad,
        path.source_latitude_rad,
        path.periapsis_m,
        path.passage_tdb_s,
        path.side_rad,
    ]
    .iter()
    .all(|v| v.is_finite());
    if !finite {
        return Err(EventError::InvalidPayload(
            "visiteur : valeurs finies exigées".to_owned(),
        ));
    }
    if path.v_inf_m_per_s < VISITOR_MIN_V_INF_M_PER_S {
        return Err(EventError::VisitorTooSlow {
            v_inf_m_per_s: path.v_inf_m_per_s,
        });
    }
    bounds::check_velocity(&[path.v_inf_m_per_s, 0.0, 0.0])?;
    if !(path.periapsis_m > 0.0 && path.periapsis_m <= bounds::POSITION_MAX_M) {
        return Err(EventError::OutOfBounds {
            quantity: "distance".to_owned(),
            value: path.periapsis_m,
        });
    }
    if path.source_latitude_rad.abs() > std::f64::consts::FRAC_PI_2 {
        return Err(EventError::OutOfBounds {
            quantity: "latitude".to_owned(),
            value: path.source_latitude_rad,
        });
    }
    Ok(())
}

/// Le centre est une étoile ou un reste, seul ou en paire (EF-39, § 3.2) : autour d'une planète, l'objet resterait lié au
/// Soleil.
fn check_centre_kind(centre: CentreRef, ctx: &EventContext<'_>) -> Result<(), EventError> {
    let ids = match centre {
        CentreRef::Body(a) => [a, a],
        CentreRef::Pair(a, b) => [a, b],
    };
    let star_or_remnant = |id: u64| {
        ctx.objects
            .get(ObjectId(id))
            .is_some_and(|o| o.category == Star.id() || is_remnant(&o.category))
    };
    if ids.into_iter().all(star_or_remnant) {
        Ok(())
    } else {
        Err(EventError::InvalidPayload(
            "visiteur : le centre est une étoile ou un reste, seul ou en paire".to_owned(),
        ))
    }
}

/// L'état d'un visiteur de masse `mass_kg` à `ctx.t_tdb_s` : état du centre plus les vecteurs du § 3.2, avec
/// `μ = μ_centre + μ_objet` (0 pour une masse-test).
///
/// # Errors
/// Celles de [`check_visitor`] ; centre inconnu, d'une autre région ou non massif ; position ou vitesse hors bornes.
pub fn pose_visitor(
    path: &VisitorPath,
    region: RegionId,
    body: ObjectId,
    mass_kg: f64,
    massive: bool,
    ctx: &EventContext<'_>,
) -> Result<VisitorPose, EventError> {
    check_visitor(path)?;
    let (centre, _) = resolve_centre(ctx, region, path.center, body)?;
    check_centre_kind(path.center, ctx)?;
    let own = if massive {
        GRAVITATIONAL_CONSTANT_M3_PER_KG_S2 * mass_kg
    } else {
        0.0
    };
    let arrival = Arrival {
        v_inf_m_per_s: path.v_inf_m_per_s,
        source_longitude_rad: path.source_longitude_rad,
        source_latitude_rad: path.source_latitude_rad,
        periapsis_m: path.periapsis_m,
        since_periapsis_s: ctx.t_tdb_s - path.passage_tdb_s,
        side_rad: path.side_rad,
    };
    let mu = centre.gm_m3_per_s2 + own;
    let (r, v) = arrival_state(mu, &arrival)
        .map_err(|e| EventError::InvalidPayload(format!("visiteur : {e}")))?;
    let state = StateVector {
        position_m: std::array::from_fn(|k| centre.position_m[k] + r[k]),
        velocity_m_per_s: std::array::from_fn(|k| centre.velocity_m_per_s[k] + v[k]),
    };
    bounds::check_state(&state)?;
    let eccentricity = 1.0 + path.periapsis_m * path.v_inf_m_per_s * path.v_inf_m_per_s / mu;
    let impact_expected = match path.center {
        CentreRef::Body(id) => ctx
            .objects
            .get(ObjectId(id))
            .filter(|o| {
                o.properties
                    .iter()
                    .any(|(k, q)| k.0 == keys::RADIUS && path.periapsis_m < q.value_si)
            })
            .map(|o| o.id),
        CentreRef::Pair(..) => None,
    };
    Ok(VisitorPose {
        state,
        eccentricity,
        deflection_rad: 2.0 * half_deflection_rad(eccentricity),
        impact_expected,
    })
}
