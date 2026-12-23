//! Noms des 14 corps de `data/bodies/bodies.json`, des 12 lunes de `subsystems.json` et des lunes repliées : `body-<nom anglais en minuscules>`. Textes : `locales/{en,fr}/bodies.ftl`.
//! Le nom affiché d'un objet est cette clé quand l'objet a un `horizons_id` et que la clé existe (plan U2 § 2.2).

pub const SUN: &str = "body-sun";
pub const MERCURY: &str = "body-mercury";
pub const VENUS: &str = "body-venus";
pub const EARTH: &str = "body-earth";
pub const MOON: &str = "body-moon";
pub const MARS: &str = "body-mars";
pub const JUPITER: &str = "body-jupiter";
pub const SATURN: &str = "body-saturn";
pub const URANUS: &str = "body-uranus";
pub const NEPTUNE: &str = "body-neptune";
pub const PLUTO: &str = "body-pluto";
pub const CERES: &str = "body-ceres";
pub const PALLAS: &str = "body-pallas";
pub const VESTA: &str = "body-vesta";

pub const IO: &str = "body-io";
pub const EUROPA: &str = "body-europa";
pub const GANYMEDE: &str = "body-ganymede";
pub const CALLISTO: &str = "body-callisto";
pub const TITAN: &str = "body-titan";
pub const MIRANDA: &str = "body-miranda";
pub const ARIEL: &str = "body-ariel";
pub const UMBRIEL: &str = "body-umbriel";
pub const TITANIA: &str = "body-titania";
pub const OBERON: &str = "body-oberon";
pub const TRITON: &str = "body-triton";
pub const CHARON: &str = "body-charon";
pub const FOLDED_401: &str = "body-folded-401";
pub const FOLDED_402: &str = "body-folded-402";
pub const FOLDED_505: &str = "body-folded-505";
pub const FOLDED_514: &str = "body-folded-514";
pub const FOLDED_515: &str = "body-folded-515";
pub const FOLDED_516: &str = "body-folded-516";
pub const FOLDED_601: &str = "body-folded-601";
pub const FOLDED_602: &str = "body-folded-602";
pub const FOLDED_603: &str = "body-folded-603";
pub const FOLDED_604: &str = "body-folded-604";
pub const FOLDED_605: &str = "body-folded-605";
pub const FOLDED_612: &str = "body-folded-612";
pub const FOLDED_715: &str = "body-folded-715";
pub const FOLDED_803: &str = "body-folded-803";
pub const FOLDED_804: &str = "body-folded-804";
pub const FOLDED_805: &str = "body-folded-805";
pub const FOLDED_806: &str = "body-folded-806";
pub const FOLDED_807: &str = "body-folded-807";
pub const FOLDED_808: &str = "body-folded-808";

/// Les 14 corps d'E1.1, puis les 12 lunes simulées d'E1.2, puis les lunes repliées dans la masse effective de leur planète.
pub const ALL: &[&str] = &[
    SUN, MERCURY, VENUS, EARTH, MOON, MARS, JUPITER, SATURN, URANUS, NEPTUNE, PLUTO, CERES, PALLAS,
    VESTA, IO, EUROPA, GANYMEDE, CALLISTO, TITAN, MIRANDA, ARIEL, UMBRIEL, TITANIA, OBERON, TRITON,
    CHARON, FOLDED_401, FOLDED_402, FOLDED_505, FOLDED_514, FOLDED_515, FOLDED_516, FOLDED_601,
    FOLDED_602, FOLDED_603, FOLDED_604, FOLDED_605, FOLDED_612, FOLDED_715, FOLDED_803, FOLDED_804,
    FOLDED_805, FOLDED_806, FOLDED_807, FOLDED_808,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_unique_and_prefixed() {
        assert!(ALL.iter().all(|k| k.starts_with("body-")));
        assert_eq!(ALL.len(), 14 + 12 + 19);
        let mut sorted = ALL.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), ALL.len());
    }
}
