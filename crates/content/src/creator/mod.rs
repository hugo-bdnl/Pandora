//! Fonctions pures du créateur d'étoiles et de planètes (lot 1b-1 d'E2.1) : lois et valeurs par défaut, conversion
//! éléments ↔ état, orientation, température d'équilibre, stabilité, débit estimé.
//!
//! Autorité : `docs/physics/creation-astres.md` (CRA). L'événement `create-body`, `modify-body` et l'aperçu appellent CES
//! fonctions (G-6) : aucune loi ne s'écrit une seconde fois. Aucune ne lit le monde ni ne garde d'état. Unités SI et
//! radians ; transcendantes par `pandora_sim::det_math` (ENF-08).

mod orientation;
mod placement;
mod planet;
mod stability;
mod star;
mod system;
mod temperature;
mod throughput;

pub use orientation::{
    OrbitBasis, PoleRadec, breakup_period_s, exceeds_cohesion_limit, orbit_basis,
    pole_after_obliquity_change, pole_from_obliquity, prime_meridian_after_period_change,
    prime_meridian_at_creation,
};
pub use placement::{
    Centre, CentreKind, OrbitElements, PlaneBasis, ReferencePlane, default_plane, orbit_from_state,
    reference_basis, state_from_orbit,
};
pub use planet::{
    PLANET_RADIUS_MODEL_ID, PlanetDefaults, planet_defaults, planet_radius_earths,
    planet_radius_in_domain,
};
pub use stability::{
    Criterion, Stability, StabilityWarning, assess_stability, s3_apsides, s3_hill_pair,
    s4_prograde_fraction, s5_retrograde_fraction, s6_limit_m, s7_limit_m,
};
pub use star::{STAR_ROTATION_PERIOD_S, StarDefaults, star_defaults};
pub use system::{Host, SystemBody, centre_of, is_moon};
pub use temperature::equilibrium_temperature_k;
pub use throughput::{ThroughputInput, estimate_years_per_s, warns_slowdown};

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
