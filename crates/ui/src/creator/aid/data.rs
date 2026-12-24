//! Valeurs des préréglages (§ 1), repères familiers (§ 2) et bornes des curseurs (§ 4) de
//! `docs/physics/exemples-astres.md`, seule source. Un test compare ces tables au document.

use pandora_i18n::keys::aid as tx;

/// Formulaire qui porte l'aide.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AidKind {
    Star,
    Planet,
    Asteroid,
    Meteor,
}

/// Valeurs qu'un préréglage écrit, dans l'unité du champ.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PresetValues {
    /// M☉.
    Star { mass_solar: f64 },
    /// M⊕, puis % en masse.
    Planet {
        mass_earths: f64,
        ice: f64,
        gas: f64,
    },
    /// kg ; rayon en km (astéroïde) ou en m (météore).
    Small { mass_kg: f64, radius: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Preset {
    pub name_key: &'static str,
    pub values: PresetValues,
}

const fn star(name_key: &'static str, mass_solar: f64) -> Preset {
    Preset {
        name_key,
        values: PresetValues::Star { mass_solar },
    }
}

const fn planet(name_key: &'static str, mass_earths: f64, ice: f64, gas: f64) -> Preset {
    Preset {
        name_key,
        values: PresetValues::Planet {
            mass_earths,
            ice,
            gas,
        },
    }
}

const fn small(name_key: &'static str, mass_kg: f64, radius: f64) -> Preset {
    Preset {
        name_key,
        values: PresetValues::Small { mass_kg, radius },
    }
}

const STARS: [Preset; 6] = [
    star(tx::PRESET_LALANDE, 0.39),
    star(tx::PRESET_EPSILON_ERIDANI, 0.82),
    star(tx::PRESET_SUN, 1.0),
    star(tx::PRESET_SIRIUS, 2.063),
    star(tx::PRESET_ALGOL, 3.39),
    star(tx::PRESET_LACERTAE, 21.6),
];

const PLANETS: [Preset; 6] = [
    planet(tx::PRESET_MARS, 0.10745, 0.0, 0.0),
    planet(tx::PRESET_EARTH, 1.0, 0.0, 0.0),
    planet(tx::PRESET_KEPLER, 3.33, 0.0, 0.0),
    planet(tx::PRESET_NEPTUNE, 17.15, 65.0, 10.0),
    planet(tx::PRESET_SATURN, 95.16, 13.0, 73.7),
    planet(tx::PRESET_JUPITER, 317.8, 4.0, 92.0),
];

const ASTEROIDS: [Preset; 5] = [
    small(tx::PRESET_BENNU, 7.327e10, 0.24222),
    small(tx::PRESET_EROS, 6.687e15, 8.42),
    small(tx::PRESET_CHICXULUB, 6.766e15, 8.5),
    small(tx::PRESET_VESTA, 2.5903e20, 261.385),
    small(tx::PRESET_CERES, 9.3836e20, 469.7),
];

const METEORS: [Preset; 4] = [
    small(tx::PRESET_TC3, 83_000.0, 2.05),
    small(tx::PRESET_CHELYABINSK, 1.2e7, 9.5),
    small(tx::PRESET_TUNGUSKA, 4.8e8, 32.5),
    small(tx::PRESET_CANYON_DIABLO, 5.14e8, 25.0),
];

impl AidKind {
    pub fn presets(self) -> &'static [Preset] {
        match self {
            Self::Star => &STARS,
            Self::Planet => &PLANETS,
            Self::Asteroid => &ASTEROIDS,
            Self::Meteor => &METEORS,
        }
    }
}

/// Silhouette dessinée d'un repère. La grandeur citée est la largeur d'un autobus et d'un terrain, la hauteur d'une
/// tour, d'une montagne et d'une île, le diamètre d'un disque.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Disc,
    Bus,
    Pitch,
    Tower,
    Mountain,
    Island,
}

impl Shape {
    /// Largeur et hauteur du dessin pour une grandeur citée de 1. Les proportions de la silhouette hors grandeur citée
    /// sont des conventions de dessin : aucune n'est une mesure.
    pub fn extent(self) -> (f64, f64) {
        match self {
            Self::Disc => (1.0, 1.0),
            Self::Bus => (1.0, 0.3),
            Self::Pitch => (1.0, 0.65),
            Self::Tower => (0.4, 1.0),
            Self::Mountain => (1.6, 1.0),
            Self::Island => (0.45, 1.0),
        }
    }
}

/// Objet familier auquel se compare le corps.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Landmark {
    pub name_key: &'static str,
    /// Phrase du rapport des tailles. Argument : `ratio`.
    pub ratio_key: &'static str,
    pub size_m: f64,
    pub shape: Shape,
}

const fn landmark(
    name_key: &'static str,
    ratio_key: &'static str,
    size_m: f64,
    shape: Shape,
) -> Landmark {
    Landmark {
        name_key,
        ratio_key,
        size_m,
        shape,
    }
}

/// Diamètre `2 R☉ᴺ`.
pub const SUN: Landmark = landmark(tx::REF_SUN, tx::RATIO_SUN, 1.391_4e9, Shape::Disc);
/// Diamètre `2 × 6 371 km`.
pub const EARTH: Landmark = landmark(tx::REF_EARTH, tx::RATIO_EARTH, 1.274_2e7, Shape::Disc);

/// Repères des petits corps, du plus petit au plus grand.
pub const SMALL_LANDMARKS: [Landmark; 6] = [
    landmark(tx::REF_BUS, tx::RATIO_BUS, 12.0, Shape::Bus),
    landmark(tx::REF_PITCH, tx::RATIO_PITCH, 105.0, Shape::Pitch),
    landmark(tx::REF_EIFFEL, tx::RATIO_EIFFEL, 330.0, Shape::Tower),
    landmark(tx::REF_EVEREST, tx::RATIO_EVEREST, 8_849.0, Shape::Mountain),
    landmark(tx::REF_CORSICA, tx::RATIO_CORSICA, 183_000.0, Shape::Island),
    landmark(tx::REF_MOON, tx::RATIO_MOON, 3_474_800.0, Shape::Disc),
];

/// Repère d'un petit corps de diamètre `diameter_m` : le plus proche en rapport (seuils : moyennes géométriques).
pub fn small_landmark(diameter_m: f64) -> Landmark {
    let mut chosen = SMALL_LANDMARKS[0];
    for next in &SMALL_LANDMARKS[1..] {
        if diameter_m >= (chosen.size_m * next.size_m).sqrt() {
            chosen = *next;
        }
    }
    chosen
}

/// Domaine de la loi des étoiles, M☉.
pub const STAR_SLIDER: (f64, f64) = (0.179, 31.0);
/// Diamètre d'un astéroïde, m (convention).
pub const ASTEROID_SLIDER: (f64, f64) = (100.0, 1.0e6);
/// Diamètre d'un météore, m (convention).
pub const METEOR_SLIDER: (f64, f64) = (1.0, 100.0);

/// Bornes de la masse d'une planète, M⊕, pour une fraction de gaz `gas` (de 0 à 1) : domaine de la loi de rayon.
pub fn planet_slider(gas: f64) -> (f64, f64) {
    const GAS_FREE: (f64, f64) = (0.01, 100.0);
    const GAS_MIN: f64 = 1.0e-4;
    const GAS_RICH: f64 = 0.2;
    const MASS_MAX: f64 = 3_594.0;
    const CORE_MAX: f64 = 100.0;
    if !(GAS_MIN..=1.0).contains(&gas) {
        return GAS_FREE;
    }
    let min = if gas <= GAS_RICH { 1.0 } else { 20.0 };
    (min, MASS_MAX.min(CORE_MAX / (1.0 - gas)))
}
