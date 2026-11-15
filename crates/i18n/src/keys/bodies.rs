//! Noms des 14 corps de `data/bodies/bodies.json` : `body-<nom anglais en minuscules>`. Textes : `locales/{en,fr}/bodies.ftl`.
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

pub const ALL: &[&str] = &[
    SUN, MERCURY, VENUS, EARTH, MOON, MARS, JUPITER, SATURN, URANUS, NEPTUNE, PLUTO, CERES, PALLAS,
    VESTA,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_unique_and_prefixed() {
        assert!(ALL.iter().all(|k| k.starts_with("body-")));
        assert_eq!(ALL.len(), 14);
        let mut sorted = ALL.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), ALL.len());
    }
}
