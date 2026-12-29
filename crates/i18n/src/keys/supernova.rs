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
// Formulaire, rapport et fiche des restes (lot A4b).
pub const BUTTON: &str = "ui-supernova-button";
pub const TITLE: &str = "ui-supernova-title";
pub const SUBMIT: &str = "ui-supernova-submit";
pub const PENDING: &str = "ui-supernova-pending";
pub const UNAVAILABLE: &str = "ui-supernova-unavailable";
pub const SPEED_OUT_OF_RANGE: &str = "ui-supernova-speed-out-of-range";
pub const ERROR_SPEED: &str = "ui-supernova-error-speed";
pub const ERROR_DIRECTION: &str = "ui-supernova-error-direction";
pub const REMNANT_HEADING: &str = "ui-supernova-remnant-heading";
pub const REMNANT_NONE: &str = "ui-supernova-remnant-none";
pub const REMNANT_NEUTRON_STAR: &str = "ui-supernova-remnant-neutron-star";
pub const REMNANT_BLACK_HOLE: &str = "ui-supernova-remnant-black-hole";
pub const EXPECTED_MASS: &str = "ui-supernova-expected-mass";
pub const EXPECTED_RADIUS: &str = "ui-supernova-expected-radius";
pub const KICK_HEADING: &str = "ui-supernova-kick-heading";
pub const KICK_HINT: &str = "ui-supernova-kick-hint";
pub const KICK_SPEED_FIELD: &str = "ui-supernova-kick-speed-field";
pub const KICK_DIRECTION_FIELD: &str = "ui-supernova-kick-direction-field";
pub const KICK_AXIS: &str = "ui-supernova-kick-axis";
pub const KICK_RESET: &str = "ui-supernova-kick-reset";
pub const KICK_REDRAW: &str = "ui-supernova-kick-redraw";
pub const SOLAR_MASSES: &str = "ui-supernova-solar-masses";
pub const TAB_EXPLOSION: &str = "ui-supernova-tab-explosion";
pub const TAB_ENERGY: &str = "ui-supernova-tab-energy";
pub const TAB_SYSTEM: &str = "ui-supernova-tab-system";
pub const ENERGY_CAPTION: &str = "ui-supernova-energy-caption";
pub const ENERGY_LIMITS: &str = "ui-supernova-energy-limits";
pub const ENERGY_NONE: &str = "ui-supernova-energy-none";
pub const COL_BODY: &str = "ui-supernova-col-body";
pub const COL_DISTANCE: &str = "ui-supernova-col-distance";
pub const COL_ENERGY: &str = "ui-supernova-col-energy";
pub const COL_NOTE: &str = "ui-supernova-col-note";
pub const TIMES: &str = "ui-supernova-times";
pub const DESTROY: &str = "ui-supernova-destroy";
pub const DESTROY_NAMED: &str = "ui-supernova-destroy-named";
pub const DESTROY_TITLE: &str = "ui-destroy-title";
pub const DESTROY_SUBMIT: &str = "ui-destroy-submit";
pub const DESTROY_UNDO: &str = "ui-destroy-undo";
pub const ADVANCED_SHORT: &str = "ui-journal-advanced-short";
pub const BEYOND_ZONE: &str = "ui-inspector-beyond-zone";
pub const NAME_NEUTRON_STAR: &str = "ui-name-neutron-star";
pub const NAME_BLACK_HOLE: &str = "ui-name-black-hole";
pub const TEMPERATURE_MILLIONS: &str = "ui-remnant-temperature-millions";
pub const TEMPERATURE_KELVIN: &str = "ui-remnant-temperature-kelvin";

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
    BUTTON,
    TITLE,
    SUBMIT,
    PENDING,
    UNAVAILABLE,
    SPEED_OUT_OF_RANGE,
    ERROR_SPEED,
    ERROR_DIRECTION,
    REMNANT_HEADING,
    REMNANT_NONE,
    REMNANT_NEUTRON_STAR,
    REMNANT_BLACK_HOLE,
    EXPECTED_MASS,
    EXPECTED_RADIUS,
    KICK_HEADING,
    KICK_HINT,
    KICK_SPEED_FIELD,
    KICK_DIRECTION_FIELD,
    KICK_AXIS,
    KICK_RESET,
    KICK_REDRAW,
    SOLAR_MASSES,
    TAB_EXPLOSION,
    TAB_ENERGY,
    TAB_SYSTEM,
    ENERGY_CAPTION,
    ENERGY_LIMITS,
    ENERGY_NONE,
    COL_BODY,
    COL_DISTANCE,
    COL_ENERGY,
    COL_NOTE,
    TIMES,
    DESTROY,
    DESTROY_NAMED,
    DESTROY_TITLE,
    DESTROY_SUBMIT,
    DESTROY_UNDO,
    ADVANCED_SHORT,
    BEYOND_ZONE,
    NAME_NEUTRON_STAR,
    NAME_BLACK_HOLE,
    TEMPERATURE_MILLIONS,
    TEMPERATURE_KELVIN,
];
