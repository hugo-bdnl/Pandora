//! Créateur d'étoiles et de planètes (E2.1). Lot 1b-1, fonctions pures : lois et valeurs par défaut, conversion éléments ↔
//! état, orientation, température d'équilibre, stabilité, débit estimé. Lot 1b-2 : la saisie ([`NewBody`]), les valeurs
//! liées (`values`), la pose ([`pose_new_body`]) et l'évaluation d'avant validation ([`evaluate_new_body`]).
//!
//! Autorité : `docs/physics/creation-astres.md` (CRA). L'événement `create-body`, `modify-body` et l'aperçu appellent CES
//! fonctions (G-6) : aucune loi ne s'écrit une seconde fois. Aucune ne modifie le monde ni ne garde d'état ; la pose
//! et l'évaluation le lisent par `EventContext`. Unités SI et radians ; transcendantes par `pandora_sim::det_math` (ENF-08).

mod dissolution;
mod evaluate;
mod input;
pub(crate) mod isolated;
mod orientation;
mod placement;
mod planet;
mod pose;
pub(crate) mod scene;
mod stability;
mod star;
pub(crate) mod surface;
mod system;
mod temperature;
mod throughput;
pub(crate) mod values;
mod visitor;

pub use evaluate::{
    Evaluation, PHOTOMETRY_TABLE_MAX_K, PHOTOMETRY_TABLE_MIN_K, VisitorEvaluation,
    equilibrium_temperature_of, evaluate_modification, evaluate_new_body, evaluate_visitor,
    pose_modification,
};
pub use input::{BodyKind, CentreRef, NewBody, OrbitInput, Placement, TiltFrame};
pub use isolated::{
    ISOLATED_MAX_DISTANCE_M, ISOLATED_MIN_DISTANCE_M, ISOLATED_REFERENCE_SOLAR_MASSES,
    MAX_CREATED_REGIONS, NEGLECTED_ATTRACTION_WARNING, isolated_minimum_distance_m,
    isolated_required_distance_m,
};
pub use orientation::{
    OrbitBasis, PoleRadec, breakup_period_s, exceeds_cohesion_limit, orbit_basis,
    pole_after_obliquity_change, pole_from_obliquity, prime_meridian_after_period_change,
    prime_meridian_at_creation,
};
pub use placement::{
    Centre, CentreKind, OrbitElements, PlaneBasis, ReferencePlane, check_elements, default_plane,
    orbit_from_state, reference_basis, state_from_orbit,
};
pub use planet::{
    PLANET_RADIUS_MODEL_ID, PlanetDefaults, planet_defaults, planet_radius_earths,
    planet_radius_in_domain,
};
pub use pose::{PosedBody, check_new_body, pose_new_body};
pub use scene::default_reference_plane;
pub use stability::{
    Criterion, Stability, StabilityWarning, assess_stability, q21_low_fraction, s3_apsides,
    s3_hill_pair, s4_prograde_fraction, s5_retrograde_fraction, s6_limit_m, s6_retrograde_limit_m,
    s7_inclined_limits_m, s7_limit_m,
};
pub use star::{STAR_ROTATION_PERIOD_S, StarDefaults, star_defaults};
pub use surface::{SURFACE_GENERATOR_ID, SURFACE_VERSION, default_surface_seed};
pub use system::{Host, SystemBody, centre_of, hosts, is_moon};
pub use temperature::equilibrium_temperature_k;
pub use throughput::{ThroughputInput, estimate_years_per_s, warns_slowdown};
pub use values::{
    CONVENTION_MODEL_ID, LUMINOSITY_MODEL_ID, OFF_MODEL_REASON_KEY, ORIENTATION_MODEL_ID,
    PLANET_EXTRAPOLATED_REASON_KEY, PLANET_LINKED_KEYS, STAR_LINKED_KEYS, USER_VALUE_MODEL_ID,
    is_creator_body, is_user_set,
};
pub use visitor::{
    VISITOR_MIN_V_INF_M_PER_S, VisitorPath, VisitorPose, check_visitor, pose_visitor,
    visitor_mass_kg,
};

/// Ce qu'est une valeur par défaut, pour ce que l'appelant affiche et la provenance qu'il écrit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueMark {
    /// Donnée par une loi publiée, dans son domaine.
    Law,
    /// Donnée par la loi hors de son domaine : « extrapolé » (TX-02, D27), jamais bloquant.
    Extrapolated,
    /// Choix de Pandora, aucune loi ne la prédit (G-3, TX-05).
    Convention,
}

/// Valeur par défaut et sa marque.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DefaultValue {
    pub value: f64,
    pub mark: ValueMark,
}
