//! Scène du banc d'entrée d'E2.1 (CA-169, spec 005 § 5), chargée par `--e21-scene reference|tight`.
//!
//! MODE DE MESURE, pas une fonction utilisateur : sans l'option rien n'est lu ni construit ici. Le monde est celui du PRODUIT
//! (26 corps, 12 lunes en sous-systèmes, 10^4 masses-tests, ombres), construit par le chemin ordinaire ; les astres de la scène
//! de référence y sont posés par des événements `spawn-body` (le créateur n'existe pas encore), appliqués avant le départ de
//! l'hôte. Un saut de date reconstruirait le monde SANS eux : la scène démarre au 1980-01-01 et se mesure sans saut.
//!
//! Orbites circulaires, coplanaires dans l'écliptique J2000 du placement (`ecliptic_j2000`, 84 381,448", creation-astres.md § 4),
//! anomalie moyenne 0° pour les étoiles puis pas de 45° de planète en planète (planète 1 à 0°). Chaque orbite est posée autour
//! du SEUL corps central (`mu` = GM du centre + GM créé, creation-astres.md § 4) : A autour du Soleil, B et les planètes autour
//! de A. La variante serrée ajoute 1 M⊕ de roche à 0,05 au de A, à 0° (la spec ne fixe pas sa phase).
//!
//! Masses et rayons : M⊕ = 5,9722e24 kg et R⊕ = 6,371e6 m (NSSDC, creation-astres.md « Constantes ») ; étoile saisie en M☉ :
//! GM = M x GM☉ nominal (IAU 2015 B3) ; rayon des étoiles par la loi brute (`content::stellar`, sans ancrage) ; rayon des
//! planètes par la loi de composition (creation-astres.md § 2.1, seules les deux branches utiles ici).
//!
//! Limite de la mesure : les étoiles créées n'éclairent pas (lot 2 d'E2.1).

use std::f64::consts::{FRAC_PI_4, PI};

use clap::ValueEnum;
use pandora_events::EventKind;
use pandora_model::{ObjectId, PropertyKey, StateVector, keys};
use pandora_sim::constants::{AU_M, GM_SUN_NOMINAL_M3_PER_S2, GRAVITATIONAL_CONSTANT_M3_PER_KG_S2};
use pandora_world::World;
use serde_json::json;

use crate::load_scene;

/// 1980-01-01 00:00 TDB, comme la scène de charge : à 1 an/s la mesure finit avant 2076 (D42) sans saut de date.
pub const T0_TDB_S: f64 = load_scene::T0_TDB_S;
/// Masse de la Terre, kg (NSSDC, creation-astres.md).
pub const EARTH_MASS_KG: f64 = 5.972_2e24;
/// Rayon de la Terre, m (NSSDC, creation-astres.md).
pub const EARTH_RADIUS_M: f64 = 6.371e6;
/// Corps massifs du monde du produit (14 corps et 12 lunes).
pub const PRODUCT_MASSIVE: usize = 26;
/// Obliquité du plan `ecliptic_j2000` du placement (creation-astres.md § 4, manuel Horizons).
pub const OBLIQUITY_RAD: f64 = 84_381.448 / 3600.0 * PI / 180.0;

/// Les deux scènes mesurées par CA-169.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum E21Variant {
    /// Scène de référence : 2 étoiles et 8 planètes de plus.
    Reference,
    /// Variante serrée : la même, plus 1 M⊕ à 0,05 au de A.
    Tight,
}

impl E21Variant {
    pub fn name(self) -> &'static str {
        match self {
            Self::Reference => "reference",
            Self::Tight => "tight",
        }
    }
}

/// Corps autour duquel l'orbite est posée.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Centre {
    Sun,
    StarA,
}

/// Ce que le corps est, avec ce qui fixe son rayon.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    /// Masse en M☉.
    Star { solar: f64 },
    /// Masse en M⊕, fractions en masse de glace et de gaz (le reste : roche).
    Planet { earths: f64, ice: f64, gas: f64 },
}

/// Un astre de la scène.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Astre {
    pub name: &'static str,
    pub kind: Kind,
    pub centre: Centre,
    pub a_au: f64,
    /// Anomalie moyenne à `t_e`, en huitièmes de tour.
    pub eighths: u8,
}

impl Astre {
    pub fn mass_kg(&self) -> f64 {
        match self.kind {
            Kind::Star { solar } => {
                solar * GM_SUN_NOMINAL_M3_PER_S2 / GRAVITATIONAL_CONSTANT_M3_PER_KG_S2
            }
            Kind::Planet { earths, .. } => earths * EARTH_MASS_KG,
        }
    }

    pub fn radius_m(&self) -> f64 {
        match self.kind {
            Kind::Star { solar } => {
                pandora_content::stellar::star_values(solar * GM_SUN_NOMINAL_M3_PER_S2, None)
                    .radius_m
            }
            Kind::Planet { earths, ice, gas } => {
                planet_radius_earths(earths, ice, gas) * EARTH_RADIUS_M
            }
        }
    }

    pub fn mean_anomaly_rad(&self) -> f64 {
        f64::from(self.eighths) * FRAC_PI_4
    }
}

/// Rayon en R⊕ (creation-astres.md § 2.1) : partie solide [F07], puis enveloppe de gaz de la branche N [LF14] (`m <= 17`).
/// La branche G (`m >= 20`) n'est pas codée : aucun astre de la scène ne l'emploie.
pub fn planet_radius_earths(m: f64, ice: f64, gas: f64) -> f64 {
    debug_assert!(m > 0.0 && m <= 17.0, "branche N seulement : {m} M⊕");
    let solid_mass = (1.0 - gas) * m;
    let x = ice / (1.0 - gas);
    let l = solid_mass.log10();
    let q8 = (0.0592 * (2.0 / 3.0) + 0.0975) * l * l
        + (0.2337 * (2.0 / 3.0) + 0.4938) * l
        + (0.3102 * (2.0 / 3.0) + 0.7932);
    let q7 =
        |x: f64| (0.0912 * x + 0.1603) * l * l + (0.3330 * x + 0.7387) * l + (0.4639 * x + 1.1193);
    let solid = q8 * q7(x) / q7(0.0);
    if gas > 0.0 {
        solid + 2.06 * m.powf(-0.21) * (gas / 0.05).powf(0.59)
    } else {
        solid
    }
}

const fn planet(
    name: &'static str,
    earths: f64,
    ice: f64,
    gas: f64,
    a_au: f64,
    eighths: u8,
) -> Astre {
    Astre {
        name,
        kind: Kind::Planet { earths, ice, gas },
        centre: Centre::StarA,
        a_au,
        eighths,
    }
}

/// Table du § 5 de la spec 005, dans l'ordre de création (A d'abord : les autres orbitent autour d'elle).
const REFERENCE: [Astre; 10] = [
    Astre {
        name: "E21 Star A",
        kind: Kind::Star { solar: 1.0 },
        centre: Centre::Sun,
        a_au: 1000.0,
        eighths: 0,
    },
    Astre {
        name: "E21 Star B",
        kind: Kind::Star { solar: 0.3 },
        centre: Centre::StarA,
        a_au: 40.0,
        eighths: 0,
    },
    planet("E21 Planet 1", 1.0, 0.0, 0.0, 0.4, 0),
    planet("E21 Planet 2", 1.0, 0.0, 0.0, 0.7, 1),
    planet("E21 Planet 3", 1.0, 0.0, 0.0, 1.0, 2),
    planet("E21 Planet 4", 1.0, 0.5, 0.0, 1.5, 3),
    planet("E21 Planet 5", 1.0, 0.5, 0.0, 2.2, 4),
    planet("E21 Planet 6", 17.0, 0.3, 0.1, 3.2, 5),
    planet("E21 Planet 7", 17.0, 0.3, 0.1, 4.1, 6),
    planet("E21 Planet 8", 17.0, 0.3, 0.1, 5.2, 7),
];
const TIGHT_EXTRA: Astre = planet("E21 Close planet", 1.0, 0.0, 0.0, 0.05, 0);

/// Les astres ajoutés par la variante.
pub fn astres(variant: E21Variant) -> Vec<Astre> {
    let extra = (variant == E21Variant::Tight).then_some(TIGHT_EXTRA);
    REFERENCE.into_iter().chain(extra).collect()
}

/// Corps massifs attendus dans le monde : 36 (référence), 37 (serrée).
pub fn expected_massive(variant: E21Variant) -> usize {
    PRODUCT_MASSIVE + astres(variant).len()
}

/// Identifiant du `index`-ième astre : les identifiants d'exécution d'un monde neuf sont attribués dans l'ordre des événements.
pub fn object_id(index: usize) -> ObjectId {
    ObjectId(pandora_data::FIRST_RUNTIME_OBJECT_ID + index as u64)
}

/// Rotation écliptique J2000 -> ICRF (autour de x, de l'obliquité).
pub fn ecliptic_to_icrf(v: [f64; 3]) -> [f64; 3] {
    let (s, c) = OBLIQUITY_RAD.sin_cos();
    [v[0], c * v[1] - s * v[2], s * v[1] + c * v[2]]
}

/// État relatif au centre d'une orbite circulaire dans le plan écliptique, en ICRF.
pub fn circular_state(a_m: f64, mean_anomaly_rad: f64, mu_m3_per_s2: f64) -> StateVector {
    let (s, c) = mean_anomaly_rad.sin_cos();
    let speed = (mu_m3_per_s2 / a_m).sqrt();
    StateVector {
        position_m: ecliptic_to_icrf([a_m * c, a_m * s, 0.0]),
        velocity_m_per_s: ecliptic_to_icrf([-speed * s, speed * c, 0.0]),
    }
}

fn gm_of(world: &World, id: ObjectId) -> Result<f64, String> {
    world
        .objects()
        .get(id)
        .and_then(|o| o.properties.get(&PropertyKey::new(keys::GM)))
        .map(|q| q.value_si)
        .ok_or_else(|| format!("scène E2.1 : GM de l'objet {} absent", id.0))
}

/// Pose les astres de la variante dans `world` à son instant courant et les applique. Rend le nombre d'astres créés.
///
/// # Errors
/// Monde qui a déjà des objets d'exécution (les identifiants ne seraient plus ceux attendus), événement refusé ou ignoré, ou
/// corps absent après application : jamais une scène partielle.
pub fn place(world: &mut World, variant: E21Variant) -> Result<usize, String> {
    if world.objects().get(object_id(0)).is_some()
        || world.next_runtime_object_id() > object_id(0).0
    {
        return Err("scène E2.1 : monde neuf exigé".to_owned());
    }
    let t_e = world.time_tdb_s();
    let list = astres(variant);
    let sun = ObjectId(0);
    let sun_gm = gm_of(world, sun)?;
    let star_a_gm = GRAVITATIONAL_CONSTANT_M3_PER_KG_S2 * list[0].mass_kg();
    for astre in &list {
        let (reference, centre_gm) = match astre.centre {
            Centre::Sun => (sun, sun_gm),
            Centre::StarA => (object_id(0), star_a_gm),
        };
        let mu = centre_gm + GRAVITATIONAL_CONSTANT_M3_PER_KG_S2 * astre.mass_kg();
        let state = circular_state(astre.a_au * AU_M, astre.mean_anomaly_rad(), mu);
        let kind = match astre.kind {
            Kind::Star { .. } => "star",
            Kind::Planet { .. } => "planet",
        };
        world
            .submit(
                EventKind("spawn-body".to_owned()),
                t_e,
                json!({
                    "object": 0, "kind": kind, "name": astre.name, "region": 0,
                    "mass_kg": astre.mass_kg(), "radius_m": astre.radius_m(),
                    "trajectory": { "frame": "relative", "reference": reference.0, "state": state },
                }),
            )
            .map_err(|e| format!("scène E2.1, {} : {e:?}", astre.name))?;
    }
    let report = world
        .advance_to(t_e)
        .map_err(|e| format!("scène E2.1 : {e:?}"))?;
    if !report.skipped.is_empty() || report.applied.len() != list.len() {
        return Err(format!(
            "scène E2.1 : {} événements appliqués sur {}, {} ignorés",
            report.applied.len(),
            list.len(),
            report.skipped.len()
        ));
    }
    for (index, astre) in list.iter().enumerate() {
        let found = world
            .objects()
            .get(object_id(index))
            .map(|o| o.name.as_str());
        if found != Some(astre.name) {
            return Err(format!("scène E2.1 : {} absent du monde", astre.name));
        }
    }
    Ok(list.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn planet_radii_match_the_control_values_of_the_physics_doc() {
        // creation-astres.md § 2.1, « Valeurs de contrôle » ; TOL-81 : 1e-6 relatif contre le tableau.
        for (m, ice, gas, expected) in [
            (1.0, 0.0, 0.0, 1.000_000),
            (1.0, 0.5, 0.0, 1.207_228),
            (1.0, 1.0, 0.0, 1.414_455),
            (5.0, 0.0, 0.05, 2.971_508),
            (10.0, 0.3, 0.1, 3.911_773),
        ] {
            let got = planet_radius_earths(m, ice, gas);
            assert!(
                (got / expected - 1.0).abs() <= 1e-6,
                "({m}, {ice}, {gas}) : {got} contre {expected}"
            );
        }
    }

    #[test]
    fn the_table_is_the_one_of_the_spec() {
        let reference = astres(E21Variant::Reference);
        let a_au: Vec<f64> = reference.iter().map(|b| b.a_au).collect();
        assert_eq!(a_au, [1000.0, 40.0, 0.4, 0.7, 1.0, 1.5, 2.2, 3.2, 4.1, 5.2]);
        let eighths: Vec<u8> = reference.iter().map(|b| b.eighths).collect();
        assert_eq!(eighths, [0, 0, 0, 1, 2, 3, 4, 5, 6, 7]);
        assert_eq!(expected_massive(E21Variant::Reference), 36);
        assert_eq!(expected_massive(E21Variant::Tight), 37);
        let tight = astres(E21Variant::Tight);
        assert_eq!(tight[..10], reference[..]);
        assert_eq!((tight[10].a_au, tight[10].mass_kg()), (0.05, EARTH_MASS_KG));
    }
}
