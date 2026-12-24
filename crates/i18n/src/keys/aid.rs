//! Clés de l'aide à la création (E2.1, lot 3b) : préréglages, repères, phrases et curseur, textes de
//! `docs/physics/exemples-astres.md`. Textes : `locales/{en,fr}/aid.ftl`.

pub const PRESETS: &str = "ui-aid-presets";
pub const PRESET_LALANDE: &str = "ui-aid-preset-lalande";
pub const PRESET_EPSILON_ERIDANI: &str = "ui-aid-preset-epsilon-eridani";
pub const PRESET_SUN: &str = "ui-aid-preset-sun";
pub const PRESET_SIRIUS: &str = "ui-aid-preset-sirius";
pub const PRESET_ALGOL: &str = "ui-aid-preset-algol";
pub const PRESET_LACERTAE: &str = "ui-aid-preset-lacertae";
pub const PRESET_MARS: &str = "ui-aid-preset-mars";
pub const PRESET_EARTH: &str = "ui-aid-preset-earth";
pub const PRESET_KEPLER: &str = "ui-aid-preset-kepler";
pub const PRESET_NEPTUNE: &str = "ui-aid-preset-neptune";
pub const PRESET_SATURN: &str = "ui-aid-preset-saturn";
pub const PRESET_JUPITER: &str = "ui-aid-preset-jupiter";
pub const PRESET_BENNU: &str = "ui-aid-preset-bennu";
pub const PRESET_EROS: &str = "ui-aid-preset-eros";
pub const PRESET_CHICXULUB: &str = "ui-aid-preset-chicxulub";
pub const PRESET_VESTA: &str = "ui-aid-preset-vesta";
pub const PRESET_CERES: &str = "ui-aid-preset-ceres";
pub const PRESET_TC3: &str = "ui-aid-preset-tc3";
pub const PRESET_CHELYABINSK: &str = "ui-aid-preset-chelyabinsk";
pub const PRESET_TUNGUSKA: &str = "ui-aid-preset-tunguska";
pub const PRESET_CANYON_DIABLO: &str = "ui-aid-preset-canyon-diablo";
pub const REF_SUN: &str = "ui-aid-ref-sun";
pub const REF_EARTH: &str = "ui-aid-ref-earth";
pub const REF_BUS: &str = "ui-aid-ref-bus";
pub const REF_PITCH: &str = "ui-aid-ref-pitch";
pub const REF_EIFFEL: &str = "ui-aid-ref-eiffel";
pub const REF_EVEREST: &str = "ui-aid-ref-everest";
pub const REF_CORSICA: &str = "ui-aid-ref-corsica";
pub const REF_MOON: &str = "ui-aid-ref-moon";
pub const RATIO_SUN: &str = "ui-aid-ratio-sun";
pub const RATIO_EARTH: &str = "ui-aid-ratio-earth";
pub const RATIO_BUS: &str = "ui-aid-ratio-bus";
pub const RATIO_PITCH: &str = "ui-aid-ratio-pitch";
pub const RATIO_EIFFEL: &str = "ui-aid-ratio-eiffel";
pub const RATIO_EVEREST: &str = "ui-aid-ratio-everest";
pub const RATIO_CORSICA: &str = "ui-aid-ratio-corsica";
pub const RATIO_MOON: &str = "ui-aid-ratio-moon";
pub const TOO_SMALL: &str = "ui-aid-too-small";
pub const STAR_USER: &str = "ui-aid-star-user";
pub const STAR_BROWN_DWARF: &str = "ui-aid-star-brown-dwarf";
pub const STAR_TOO_MASSIVE: &str = "ui-aid-star-too-massive";
pub const STAR_M: &str = "ui-aid-star-m";
pub const STAR_K: &str = "ui-aid-star-k";
pub const STAR_G: &str = "ui-aid-star-g";
pub const STAR_F: &str = "ui-aid-star-f";
pub const STAR_A: &str = "ui-aid-star-a";
pub const STAR_B: &str = "ui-aid-star-b";
pub const STAR_O: &str = "ui-aid-star-o";
pub const PLANET_USER: &str = "ui-aid-planet-user";
pub const PLANET_BROWN_DWARF: &str = "ui-aid-planet-brown-dwarf";
pub const PLANET_EXTRAPOLATED: &str = "ui-aid-planet-extrapolated";
pub const PLANET_GAS_GIANT: &str = "ui-aid-planet-gas-giant";
pub const PLANET_ICE_GIANT: &str = "ui-aid-planet-ice-giant";
pub const PLANET_ENVELOPE: &str = "ui-aid-planet-envelope";
pub const PLANET_ICY: &str = "ui-aid-planet-icy";
pub const PLANET_ROCK_ICE: &str = "ui-aid-planet-rock-ice";
pub const PLANET_TERRESTRIAL: &str = "ui-aid-planet-terrestrial";
pub const PLANET_SUPER_EARTH: &str = "ui-aid-planet-super-earth";
pub const PLANET_MASSIVE_ROCK: &str = "ui-aid-planet-massive-rock";
pub const BODY_UNKNOWN: &str = "ui-aid-body-unknown";
pub const BODY_METAL: &str = "ui-aid-body-metal";
pub const BODY_METEOROID: &str = "ui-aid-body-meteoroid";
pub const BODY_DISINTEGRATES: &str = "ui-aid-body-disintegrates";
pub const BODY_AIRBURST: &str = "ui-aid-body-airburst";
pub const BODY_LOCAL: &str = "ui-aid-body-local";
pub const BODY_REGION: &str = "ui-aid-body-region";
pub const BODY_WORLDWIDE: &str = "ui-aid-body-worldwide";
pub const BODY_EXTINCTION: &str = "ui-aid-body-extinction";
pub const NO_ATMOSPHERE: &str = "ui-aid-no-atmosphere";
pub const SLIDER_MASS: &str = "ui-aid-slider-mass";
pub const SLIDER_DIAMETER: &str = "ui-aid-slider-diameter";
pub const CAPTION_SOLAR: &str = "ui-aid-caption-solar";
pub const CAPTION_EARTH: &str = "ui-aid-caption-earth";
pub const CAPTION_DIAMETER: &str = "ui-aid-caption-diameter";
pub const AU_HINT: &str = "ui-aid-au-hint";

pub const ALL: &[&str] = &[
    PRESETS,
    PRESET_LALANDE,
    PRESET_EPSILON_ERIDANI,
    PRESET_SUN,
    PRESET_SIRIUS,
    PRESET_ALGOL,
    PRESET_LACERTAE,
    PRESET_MARS,
    PRESET_EARTH,
    PRESET_KEPLER,
    PRESET_NEPTUNE,
    PRESET_SATURN,
    PRESET_JUPITER,
    PRESET_BENNU,
    PRESET_EROS,
    PRESET_CHICXULUB,
    PRESET_VESTA,
    PRESET_CERES,
    PRESET_TC3,
    PRESET_CHELYABINSK,
    PRESET_TUNGUSKA,
    PRESET_CANYON_DIABLO,
    REF_SUN,
    REF_EARTH,
    REF_BUS,
    REF_PITCH,
    REF_EIFFEL,
    REF_EVEREST,
    REF_CORSICA,
    REF_MOON,
    RATIO_SUN,
    RATIO_EARTH,
    RATIO_BUS,
    RATIO_PITCH,
    RATIO_EIFFEL,
    RATIO_EVEREST,
    RATIO_CORSICA,
    RATIO_MOON,
    TOO_SMALL,
    STAR_USER,
    STAR_BROWN_DWARF,
    STAR_TOO_MASSIVE,
    STAR_M,
    STAR_K,
    STAR_G,
    STAR_F,
    STAR_A,
    STAR_B,
    STAR_O,
    PLANET_USER,
    PLANET_BROWN_DWARF,
    PLANET_EXTRAPOLATED,
    PLANET_GAS_GIANT,
    PLANET_ICE_GIANT,
    PLANET_ENVELOPE,
    PLANET_ICY,
    PLANET_ROCK_ICE,
    PLANET_TERRESTRIAL,
    PLANET_SUPER_EARTH,
    PLANET_MASSIVE_ROCK,
    BODY_UNKNOWN,
    BODY_METAL,
    BODY_METEOROID,
    BODY_DISINTEGRATES,
    BODY_AIRBURST,
    BODY_LOCAL,
    BODY_REGION,
    BODY_WORLDWIDE,
    BODY_EXTINCTION,
    NO_ATMOSPHERE,
    SLIDER_MASS,
    SLIDER_DIAMETER,
    CAPTION_SOLAR,
    CAPTION_EARTH,
    CAPTION_DIAMETER,
    AU_HINT,
];
