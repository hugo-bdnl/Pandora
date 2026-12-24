//! Phrase du § 3 de `exemples-astres.md`, choisie sur les valeurs en vigueur : première ligne vraie du haut vers le bas.
//! Bornes basses incluses, hautes exclues, sauf mention.

use pandora_i18n::keys::aid as tx;

/// Masse minimale de la fusion de l'hydrogène, M☉ [CH23].
const HYDROGEN_FUSION_MIN: f64 = 0.075;
/// Borne haute de la loi des étoiles, M☉.
const STAR_LAW_MAX: f64 = 31.0;
/// Seuils de température des classes, K [PM13] (milieux : convention).
const CLASS_LIMITS_K: [(f64, &str); 6] = [
    (3_890.0, tx::STAR_M),
    (5_325.0, tx::STAR_K),
    (5_960.0, tx::STAR_G),
    (7_310.0, tx::STAR_F),
    (10_050.0, tx::STAR_A),
    (31_650.0, tx::STAR_B),
];

/// 13 masses de Jupiter, M⊕ (valeur d'usage).
const BROWN_DWARF_EARTHS: f64 = 4_131.0;

/// Valeurs d'une étoile en vigueur.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StarValues {
    pub mass_solar: f64,
    pub temperature_k: f64,
    /// Rayon ou température fixés par l'utilisateur.
    pub unlocked: bool,
}

pub fn star(s: StarValues) -> &'static str {
    if s.unlocked {
        tx::STAR_USER
    } else if s.mass_solar < HYDROGEN_FUSION_MIN {
        tx::STAR_BROWN_DWARF
    } else if s.mass_solar > STAR_LAW_MAX {
        tx::STAR_TOO_MASSIVE
    } else {
        CLASS_LIMITS_K
            .iter()
            .find(|(limit, _)| s.temperature_k < *limit)
            .map_or(tx::STAR_O, |(_, key)| key)
    }
}

/// Valeurs d'une planète en vigueur ; fractions en masse de 0 à 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlanetValues {
    pub mass_earths: f64,
    pub ice: f64,
    pub gas: f64,
    pub radius_unlocked: bool,
    pub radius_extrapolated: bool,
}

pub fn planet(p: PlanetValues) -> &'static str {
    let m = p.mass_earths;
    if p.radius_unlocked {
        tx::PLANET_USER
    } else if m > BROWN_DWARF_EARTHS {
        tx::PLANET_BROWN_DWARF
    } else if p.radius_extrapolated {
        tx::PLANET_EXTRAPOLATED
    } else if p.gas >= 0.5 {
        tx::PLANET_GAS_GIANT
    } else if p.gas >= 0.01 {
        if m >= 10.0 && p.ice >= (1.0 - p.gas) / 2.0 {
            tx::PLANET_ICE_GIANT
        } else {
            tx::PLANET_ENVELOPE
        }
    } else if p.ice >= 0.5 {
        tx::PLANET_ICY
    } else if p.ice >= 0.05 {
        tx::PLANET_ROCK_ICE
    } else if m < 2.0 {
        tx::PLANET_TERRESTRIAL
    } else if m <= 10.0 {
        tx::PLANET_SUPER_EARTH
    } else {
        tx::PLANET_MASSIVE_ROCK
    }
}

/// Phrase d'un petit corps, et la mention « sans atmosphère » quand le § 3.3 la demande.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmallSentence {
    pub key: &'static str,
    pub atmosphere_note: bool,
}

pub fn small(diameter_m: f64, density_kg_m3: f64) -> SmallSentence {
    let (d, rho) = (diameter_m, density_kg_m3);
    let stony = (1_000.0..=4_000.0).contains(&rho);
    let metal = (7_000.0..=8_500.0).contains(&rho);
    let line = |key, atmosphere_note| SmallSentence {
        key,
        atmosphere_note,
    };
    if d > 1.0e6 || !(stony || metal) || (metal && d < 30.0) {
        line(tx::BODY_UNKNOWN, false)
    } else if metal && d < 140.0 {
        line(tx::BODY_METAL, true)
    } else if d < 1.0 {
        line(tx::BODY_METEOROID, true)
    } else if d < 10.0 {
        line(tx::BODY_DISINTEGRATES, true)
    } else if d < 25.0 {
        line(tx::BODY_AIRBURST, true)
    } else if d < 140.0 {
        line(tx::BODY_LOCAL, true)
    } else if d < 1_000.0 {
        line(tx::BODY_REGION, false)
    } else if d < 10_000.0 {
        line(tx::BODY_WORLDWIDE, false)
    } else {
        line(tx::BODY_EXTINCTION, false)
    }
}
