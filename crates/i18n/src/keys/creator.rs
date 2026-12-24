//! Clés du créateur d'astres (E2.1, lot 3) : textes `TX-nn` de la spec 005 § 6, formulaire, panneau. Textes :
//! `locales/{en,fr}/creator.ftl`.

// Textes du § 6 de la spec 005
/// TX-01.
pub const TX01_OFF_MODEL: &str = "ui-creator-tx01";
/// TX-02.
pub const TX02_EXTRAPOLATED: &str = "ui-creator-tx02";
/// TX-03. Argument : `value`.
pub const TX03_FROM_OFF_MODEL: &str = "ui-creator-tx03";
/// TX-04 (lot 4, non branché). Arguments : `seed`, `version`.
pub const TX04_GENERATED: &str = "ui-creator-tx04";
/// TX-05.
pub const TX05_CONVENTION: &str = "ui-creator-tx05";
/// TX-06.
pub const TX06_PREVIEW: &str = "ui-creator-tx06";
/// TX-07. Arguments : `bodies`, `criterion`.
pub const TX07_UNSTABLE: &str = "ui-creator-tx07";
/// TX-08.
pub const TX08_NOT_EVALUATED: &str = "ui-creator-tx08";
/// TX-09. Argument : `rate`.
pub const TX09_SLOWDOWN: &str = "ui-creator-tx09";
/// TX-10. Argument : `planet`.
pub const TX10_DISSOLUTION: &str = "ui-creator-tx10";
/// TX-11.
pub const TX11_SECOND_STAR: &str = "ui-creator-tx11";
/// TX-12.
pub const TX12_ISOLATED: &str = "ui-creator-tx12";
/// TX-13.
pub const TX13_TOO_MASSIVE: &str = "ui-creator-tx13";
/// TX-14.
pub const TX14_BRIGHTNESS: &str = "ui-creator-tx14";
/// TX-15. Argument : `temperature` (« — » sans étoile).
pub const TX15_EQUILIBRIUM: &str = "ui-creator-tx15";
/// TX-16.
pub const TX16_LIMITS: &str = "ui-creator-tx16";
/// TX-16 dans un système isolé (G-9).
pub const TX16_LIMITS_ISOLATED: &str = "ui-creator-tx16-isolated";
/// TX-17.
pub const TX17_OBLIQUITY: &str = "ui-creator-tx17";
/// TX-18.
pub const TX18_COHESION: &str = "ui-creator-tx18";
/// TX-19. Arguments : `field`, `value`, `rule`.
pub const TX19_REFUSED: &str = "ui-creator-tx19";
/// TX-20.
pub const TX20_USER_SET: &str = "ui-creator-tx20";
/// TX-21. Argument : `rate`.
pub const TX21_ACTUAL_SPEED: &str = "ui-creator-tx21";

// Badges propres aux valeurs liées
pub const BADGE_OFF_MODEL: &str = "ui-badge-off-model";
pub const BADGE_EXTRAPOLATED: &str = "ui-badge-extrapolated";

// Modèles nommés dans le panneau (`ui-model-<id>`)
pub const MODEL_PLANET_RADIUS: &str = "ui-model-planet-radius-f07-lf14";
pub const MODEL_USER_VALUE: &str = "ui-model-creator-user-value";
pub const MODEL_CONVENTION: &str = "ui-model-creator-convention";
pub const MODEL_LUMINOSITY: &str = "ui-model-stefan-boltzmann-luminosity";
pub const MODEL_ORIENTATION: &str = "ui-model-creator-orientation";
pub const MODEL_EQUILIBRIUM: &str = "ui-model-creator-equilibrium-temperature";
pub const INPUTS_EQUILIBRIUM: &str = "ui-creator-equilibrium-inputs";

// Formulaire
pub const CREATE_STAR: &str = "ui-creator-create-star";
pub const CREATE_PLANET: &str = "ui-creator-create-planet";
pub const TITLE_STAR: &str = "ui-creator-title-star";
pub const TITLE_PLANET: &str = "ui-creator-title-planet";
/// Argument : `name`.
pub const TITLE_MODIFY: &str = "ui-creator-title-modify";
pub const COMPOSITION: &str = "ui-creator-composition";
pub const ICE: &str = "ui-creator-ice";
pub const GAS: &str = "ui-creator-gas";
/// Argument : `value`.
pub const ROCK: &str = "ui-creator-rock";
pub const MASS: &str = "ui-creator-mass";
pub const RADIUS: &str = "ui-creator-radius";
pub const UNIT_SOLAR_MASS: &str = "ui-creator-unit-solar-mass";
pub const UNIT_SOLAR_RADIUS: &str = "ui-creator-unit-solar-radius";
/// Argument : `value`.
pub const SOLAR_LUMINOSITIES: &str = "ui-creator-solar-luminosities";
pub const TEMPERATURE: &str = "ui-creator-temperature";
pub const ALBEDO: &str = "ui-creator-albedo";
pub const ROTATION: &str = "ui-creator-rotation";
pub const OBLIQUITY: &str = "ui-creator-obliquity";
pub const LUMINOSITY: &str = "ui-creator-luminosity";
/// Arguments : `rock`, `ice`, `gas`.
pub const COMPOSITION_ROW: &str = "ui-creator-composition-row";
pub const LOCKED: &str = "ui-creator-locked";
pub const UNLOCKED: &str = "ui-creator-unlocked";
/// Argument : `field`.
pub const UNLOCK_HINT: &str = "ui-creator-unlock-hint";
/// Argument : `field`.
pub const LOCK_HINT: &str = "ui-creator-lock-hint";
pub const PLACEMENT: &str = "ui-creator-placement";
pub const PLACEMENT_UNCHANGED: &str = "ui-creator-placement-unchanged";
pub const PLACEMENT_ORBIT: &str = "ui-creator-placement-orbit";
pub const PLACEMENT_STATE: &str = "ui-creator-placement-state";
pub const CENTRE: &str = "ui-creator-centre";
pub const CENTRE_PAIR: &str = "ui-creator-centre-pair";
pub const NONE: &str = "ui-creator-none";
pub const PLANE: &str = "ui-creator-plane";
/// Argument : `plane`.
pub const PLANE_DEFAULT: &str = "ui-creator-plane-default";
pub const PLANE_ECLIPTIC: &str = "ui-creator-plane-ecliptic";
pub const PLANE_EQUATOR: &str = "ui-creator-plane-equator";
pub const PLANE_ICRF: &str = "ui-creator-plane-icrf";
pub const SEMI_MAJOR: &str = "ui-creator-semi-major";
pub const ECCENTRICITY: &str = "ui-creator-eccentricity";
pub const INCLINATION: &str = "ui-creator-inclination";
pub const NODE: &str = "ui-creator-node";
pub const PERIAPSIS: &str = "ui-creator-periapsis";
pub const ANOMALY: &str = "ui-creator-anomaly";
pub const REFERENCE: &str = "ui-creator-reference";
pub const BARYCENTRE: &str = "ui-creator-barycentre";
pub const UNIT_DAYS: &str = "ui-creator-unit-days";
pub const COMPUTED: &str = "ui-creator-computed";
pub const PENDING: &str = "ui-creator-pending";
pub const INSTANT_NOTE: &str = "ui-creator-instant-note";

// Critères de stabilité nommés en clair (TX-07)
pub const CRITERION_1: &str = "ui-creator-criterion-1";
pub const CRITERION_2: &str = "ui-creator-criterion-2";
pub const CRITERION_3: &str = "ui-creator-criterion-3";
pub const CRITERION_4: &str = "ui-creator-criterion-4";
pub const CRITERION_5: &str = "ui-creator-criterion-5";
pub const CRITERION_6: &str = "ui-creator-criterion-6";
pub const CRITERION_7: &str = "ui-creator-criterion-7";

// Règles attendues (TX-19), une par borne
pub const RULE_NUMBER: &str = "ui-creator-rule-number";
pub const RULE_MASS_POSITIVE: &str = "ui-creator-rule-mass-positive";
pub const RULE_MASS_MIN: &str = "ui-creator-rule-mass-min";
/// Argument : `max`.
pub const RULE_MASS_MAX: &str = "ui-creator-rule-mass-max";
pub const RULE_RADIUS_POSITIVE: &str = "ui-creator-rule-radius-positive";
/// Argument : `max`.
pub const RULE_RADIUS_MAX: &str = "ui-creator-rule-radius-max";
pub const RULE_TEMPERATURE: &str = "ui-creator-rule-temperature";
pub const RULE_ALBEDO: &str = "ui-creator-rule-albedo";
pub const RULE_FRACTION: &str = "ui-creator-rule-fraction";
pub const RULE_FRACTION_SUM: &str = "ui-creator-rule-fraction-sum";
pub const RULE_ECCENTRICITY: &str = "ui-creator-rule-eccentricity";
pub const RULE_ANGLE_HALF: &str = "ui-creator-rule-angle-half";
pub const RULE_ROTATION: &str = "ui-creator-rule-rotation";
pub const RULE_SEMI_MAJOR: &str = "ui-creator-rule-semi-major";
/// Argument : `max`.
pub const RULE_POSITION: &str = "ui-creator-rule-position";
pub const RULE_VELOCITY: &str = "ui-creator-rule-velocity";
/// Argument : `max`.
pub const RULE_NAME: &str = "ui-creator-rule-name";
pub const RULE_OTHER: &str = "ui-creator-rule-other";

/// Arguments : `field`, `name`.
pub const INPUT_OF: &str = "ui-creator-input-of";
pub const DEFAULT_VALUE: &str = "ui-creator-default";
pub const DEFAULT_HINT: &str = "ui-creator-default-hint";
pub const UNBOUND: &str = "ui-creator-unbound";
pub const NO_CENTRE: &str = "ui-creator-no-centre";
pub const NEW_WARNING: &str = "ui-creator-new-warning";
pub const EVALUATOR_LOST: &str = "ui-creator-evaluator-lost";

pub const UNIT_EARTH_MASS: &str = "ui-creator-unit-earth-mass";
pub const UNIT_EARTH_RADIUS: &str = "ui-creator-unit-earth-radius";

// Système isolé (lot 5). Arguments : `min`, `max`, `au`, `name`, `value`.
pub const PLACEMENT_ISOLATED: &str = "ui-creator-placement-isolated";
pub const DISTANCE_SUN: &str = "ui-creator-distance-sun";
pub const LONGITUDE: &str = "ui-creator-longitude";
pub const LATITUDE: &str = "ui-creator-latitude";
pub const DISTANCE_MINIMUM: &str = "ui-creator-distance-minimum";
pub const DISTANCE_FIXED: &str = "ui-creator-distance-fixed";
pub const LIGHT_YEAR: &str = "ui-creator-light-year";
pub const BARYCENTRE_OF: &str = "ui-creator-barycentre-of";
pub const RULE_DISTANCE: &str = "ui-creator-rule-distance";
pub const RULE_SYSTEM_DISTANCE: &str = "ui-creator-rule-system-distance";
pub const RULE_LATITUDE: &str = "ui-creator-rule-latitude";

pub const CENTRE_GONE: &str = "ui-creator-centre-gone";
/// Argument : `value`.
pub const LONGITUDE_RETAINED: &str = "ui-creator-longitude-retained";

pub const ALL: &[&str] = &[
    CENTRE_GONE,
    LONGITUDE_RETAINED,
    PLACEMENT_ISOLATED,
    DISTANCE_SUN,
    LONGITUDE,
    LATITUDE,
    DISTANCE_MINIMUM,
    DISTANCE_FIXED,
    LIGHT_YEAR,
    BARYCENTRE_OF,
    RULE_DISTANCE,
    RULE_SYSTEM_DISTANCE,
    RULE_LATITUDE,
    UNIT_EARTH_MASS,
    UNIT_EARTH_RADIUS,
    INPUT_OF,
    DEFAULT_VALUE,
    DEFAULT_HINT,
    UNBOUND,
    NO_CENTRE,
    NEW_WARNING,
    EVALUATOR_LOST,
    TX01_OFF_MODEL,
    TX02_EXTRAPOLATED,
    TX03_FROM_OFF_MODEL,
    TX04_GENERATED,
    TX05_CONVENTION,
    TX06_PREVIEW,
    TX07_UNSTABLE,
    TX08_NOT_EVALUATED,
    TX09_SLOWDOWN,
    TX10_DISSOLUTION,
    TX11_SECOND_STAR,
    TX12_ISOLATED,
    TX13_TOO_MASSIVE,
    TX14_BRIGHTNESS,
    TX15_EQUILIBRIUM,
    TX16_LIMITS,
    TX16_LIMITS_ISOLATED,
    TX17_OBLIQUITY,
    TX18_COHESION,
    TX19_REFUSED,
    TX20_USER_SET,
    TX21_ACTUAL_SPEED,
    BADGE_OFF_MODEL,
    BADGE_EXTRAPOLATED,
    MODEL_PLANET_RADIUS,
    MODEL_USER_VALUE,
    MODEL_CONVENTION,
    MODEL_LUMINOSITY,
    MODEL_ORIENTATION,
    MODEL_EQUILIBRIUM,
    INPUTS_EQUILIBRIUM,
    CREATE_STAR,
    CREATE_PLANET,
    TITLE_STAR,
    TITLE_PLANET,
    TITLE_MODIFY,
    COMPOSITION,
    ICE,
    GAS,
    ROCK,
    MASS,
    RADIUS,
    UNIT_SOLAR_MASS,
    UNIT_SOLAR_RADIUS,
    SOLAR_LUMINOSITIES,
    TEMPERATURE,
    ALBEDO,
    ROTATION,
    OBLIQUITY,
    LUMINOSITY,
    COMPOSITION_ROW,
    LOCKED,
    UNLOCKED,
    UNLOCK_HINT,
    LOCK_HINT,
    PLACEMENT,
    PLACEMENT_UNCHANGED,
    PLACEMENT_ORBIT,
    PLACEMENT_STATE,
    CENTRE,
    CENTRE_PAIR,
    NONE,
    PLANE,
    PLANE_DEFAULT,
    PLANE_ECLIPTIC,
    PLANE_EQUATOR,
    PLANE_ICRF,
    SEMI_MAJOR,
    ECCENTRICITY,
    INCLINATION,
    NODE,
    PERIAPSIS,
    ANOMALY,
    REFERENCE,
    BARYCENTRE,
    UNIT_DAYS,
    COMPUTED,
    PENDING,
    INSTANT_NOTE,
    CRITERION_1,
    CRITERION_2,
    CRITERION_3,
    CRITERION_4,
    CRITERION_5,
    CRITERION_6,
    CRITERION_7,
    RULE_NUMBER,
    RULE_MASS_POSITIVE,
    RULE_MASS_MIN,
    RULE_MASS_MAX,
    RULE_RADIUS_POSITIVE,
    RULE_RADIUS_MAX,
    RULE_TEMPERATURE,
    RULE_ALBEDO,
    RULE_FRACTION,
    RULE_FRACTION_SUM,
    RULE_ECCENTRICITY,
    RULE_ANGLE_HALF,
    RULE_ROTATION,
    RULE_SEMI_MAJOR,
    RULE_POSITION,
    RULE_VELOCITY,
    RULE_NAME,
    RULE_OTHER,
];
