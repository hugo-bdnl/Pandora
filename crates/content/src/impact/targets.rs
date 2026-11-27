//! Tables de cibles par identifiant Horizons du CORPS (`data/bodies`, E1.2 : 499, 599 ... 999 ; constantes.md § Choix barycentre ou corps) : densité de
//! surface, surface solide, atmosphère non modélisée, cible glacée (impacts.md § Cratère, domaine de validité).

use pandora_model::{Object, keys};
use pandora_sim::constants::GRAVITATIONAL_CONSTANT_M3_PER_KG_S2 as G;

use crate::categories::star::STAR_ID;
use crate::impact::report::impact_mass_m3_per_s2;

const PI: f64 = std::f64::consts::PI;
/// Densité de surface de la Terre, kg/m³ : cible cristalline de Collins et al. 2005, Table 6 (impacts.md).
pub const EARTH_SURFACE_DENSITY_KG_M3: f64 = 2750.0;
/// Densité de surface de Pluton, kg/m³ : [PHYS], Pluton seul (impacts.md, constantes.md).
pub const PLUTO_SURFACE_DENSITY_KG_M3: f64 = 1853.0;

const EARTH_ID: &str = "399";
const PLUTO_ID: &str = "999";
/// Jupiter, Saturne, Uranus, Neptune (systèmes) : sans surface solide.
const GAS_GIANT_IDS: [&str; 4] = ["599", "699", "799", "899"];
/// Vénus, Terre, Mars : atmosphère non modélisée.
const ATMOSPHERE_IDS: [&str; 3] = ["299", "399", "499"];
/// Pluton et Cérès : cibles glacées (extrapolation de la loi de cratère).
const ICY_IDS: [&str; 2] = ["999", "1;"];

/// Densité moyenne `3 μ / (4 π G R³)`, kg/m³.
pub fn mean_density_kg_m3(gm_m3_per_s2: f64, radius_m: f64) -> f64 {
    3.0 * gm_m3_per_s2 / (4.0 * PI * G * radius_m * radius_m * radius_m)
}

fn horizons(object: &Object) -> Option<&str> {
    object.horizons_id.as_deref()
}

fn is_listed(object: &Object, ids: &[&str]) -> bool {
    horizons(object).is_some_and(|id| ids.contains(&id))
}

fn property(object: &Object, key: &str) -> f64 {
    object
        .properties
        .iter()
        .find(|(k, _)| k.0 == key)
        .map_or(0.0, |(_, q)| q.value_si)
}

/// Densité de surface pour la loi de cratère : Terre 2750, Pluton 1853, sinon densité moyenne (masse d'impact et
/// rayon de l'objet) ; `None` si elle n'est pas calculable.
pub fn surface_density_kg_m3(object: &Object) -> Option<f64> {
    match horizons(object) {
        Some(EARTH_ID) => return Some(EARTH_SURFACE_DENSITY_KG_M3),
        Some(PLUTO_ID) => return Some(PLUTO_SURFACE_DENSITY_KG_M3),
        _ => {}
    }
    let mu = impact_mass_m3_per_s2(object)?;
    let radius = property(object, keys::RADIUS);
    (radius.is_finite() && radius > 0.0).then(|| mean_density_kg_m3(mu, radius))
}

/// Faux pour une étoile et pour Jupiter, Saturne, Uranus, Neptune.
pub fn has_solid_surface(object: &Object) -> bool {
    object.category.0 != STAR_ID && !is_listed(object, &GAS_GIANT_IDS)
}

/// Vrai pour Vénus, Terre, Mars.
pub fn atmosphere_not_modelled(object: &Object) -> bool {
    is_listed(object, &ATMOSPHERE_IDS)
}

/// Vrai pour Pluton et Cérès.
pub fn icy_target(object: &Object) -> bool {
    is_listed(object, &ICY_IDS)
}
