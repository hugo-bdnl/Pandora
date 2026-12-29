//! Textes de la supernova et de ses restes (EF-56, EF-59, lot A4a d'E2.2a) : TX-44 à TX-54, valeurs du rapport,
//! catégories et modèles. Le pied du rapport (TX-40) est `ui-system-footer`.

pub const REPORT: &str = "event-report-supernova";
pub const ADVANCED: &str = "event-warning-supernova-advanced";
pub const OFF_MODEL: &str = "event-warning-supernova-off-model";
pub const BELOW_THRESHOLD: &str = "event-warning-supernova-below-threshold";
pub const DIRECT_COLLAPSE: &str = "event-warning-supernova-direct-collapse";
pub const FORCED_WIND: &str = "event-warning-supernova-forced-wind";
pub const ESTIMATES: &str = "event-warning-supernova-estimates";
pub const KICK_CHOSEN: &str = "event-warning-supernova-kick-chosen";
pub const EXTRAPOLATED: &str = "event-warning-supernova-extrapolated";
pub const BEYOND_MODEL: &str = "event-warning-supernova-beyond-model";
pub const BLACK_HOLE: &str = "event-warning-supernova-black-hole";
pub const STAR_MERGER: &str = "event-warning-star-merger";
/// Fusion avec un reste (TX-66).
pub const REMNANT_MERGER: &str = "event-warning-remnant-merger";
/// Arguments : ratio.
pub const ENERGY: &str = "event-supernova-energy";
pub const DESTRUCTION_POSSIBLE: &str = "event-supernova-destruction-possible";
pub const INSIDE_MAX_RADIUS: &str = "event-supernova-inside-max-radius";
pub const STAR_MASS: &str = "supernova-star-mass";
pub const EJECTED_MASS: &str = "supernova-ejected-mass";
pub const REMNANT_MASS: &str = "supernova-remnant-mass";
pub const NEUTRINO_MASS: &str = "supernova-neutrino-mass";
pub const KICK_SPEED: &str = "supernova-kick-speed";
pub const CATEGORY_NEUTRON_STAR: &str = "category-neutron-star";
pub const CATEGORY_BLACK_HOLE: &str = "category-black-hole";
pub const EVENT_KIND: &str = "ui-event-kind-supernova";
pub const MODEL_REMNANT: &str = "ui-model-supernova-remnant-f12";
pub const MODEL_NEUTRON_STAR: &str = "ui-model-neutron-star-h00";
pub const MODEL_BLACK_HOLE: &str = "ui-model-black-hole-schwarzschild";

pub const ALL: &[&str] = &[
    REPORT,
    ADVANCED,
    OFF_MODEL,
    BELOW_THRESHOLD,
    DIRECT_COLLAPSE,
    FORCED_WIND,
    ESTIMATES,
    KICK_CHOSEN,
    EXTRAPOLATED,
    BEYOND_MODEL,
    BLACK_HOLE,
    STAR_MERGER,
    REMNANT_MERGER,
    ENERGY,
    DESTRUCTION_POSSIBLE,
    INSIDE_MAX_RADIUS,
    STAR_MASS,
    EJECTED_MASS,
    REMNANT_MASS,
    NEUTRINO_MASS,
    KICK_SPEED,
    CATEGORY_NEUTRON_STAR,
    CATEGORY_BLACK_HOLE,
    EVENT_KIND,
    MODEL_REMNANT,
    MODEL_NEUTRON_STAR,
    MODEL_BLACK_HOLE,
];
