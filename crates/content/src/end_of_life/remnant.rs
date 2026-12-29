//! Propriétés d'un reste (EVA § 1.3 et § 1.8), et leur reprise quand sa masse change (fusion, saisie). Un reste ne suit
//! jamais les lois des étoiles ordinaires ; un trou noir ne redevient jamais une étoile à neutrons (spec 006, PO-10).
//!
//! - Rayon d'une étoile à neutrons : Miller et al. 2021, arXiv:2105.06979 (12,45 km).
//! - Luminosité : [H00], `0,02 M^(2/3) / max(t ; 0,1)²` L☉, `t` en millions d'années, donc `t = 0` en E2.2a.

use pandora_events::{Change, EventError};
use pandora_model::emission::{
    LUMINOSITY_SUN_NOMINAL_W, RADIUS_SUN_NOMINAL_M, TEMPERATURE_SUN_NOMINAL_K, luminosity_w,
};
use pandora_model::{
    Category, CategoryId, ModelId, Object, PropertyKey, Provenance, Quantity, Unit, keys,
};
use pandora_sim::constants::SPEED_OF_LIGHT_M_PER_S;
use pandora_sim::det_math;

use super::{MAX_NEUTRON_STAR_SOLAR, Nature};
use crate::bounds;
use crate::categories::{BlackHole, NeutronStar};
use crate::stellar;

pub const NEUTRON_STAR_RADIUS_M: f64 = 12_450.0;
/// Âge plancher de la loi de luminosité, millions d'années : celui d'un reste neuf.
const AGE_FLOOR_MYR: f64 = 0.1;
const LUMINOSITY_COEFFICIENT: f64 = 0.02;
/// Modèle des grandeurs d'une étoile à neutrons.
pub const MODEL_NEUTRON_STAR: &str = "neutron-star-h00";
/// Modèle d'un trou noir : rayon de Schwarzschild, aucune émission.
pub const MODEL_BLACK_HOLE: &str = "black-hole-schwarzschild";

/// `2μ/c²`, m.
pub fn black_hole_radius_m(gm_m3_per_s2: f64) -> f64 {
    2.0 * gm_m3_per_s2 / (SPEED_OF_LIGHT_M_PER_S * SPEED_OF_LIGHT_M_PER_S)
}

/// `(rayon m, température K, luminosité W)`. Trou noir : température et luminosité nulles.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RemnantValues {
    pub radius_m: f64,
    pub temperature_k: f64,
    pub luminosity_w: f64,
}

/// Luminosité d'une étoile à neutrons neuve de masse `mass_solar`, W.
pub fn neutron_star_luminosity_w(mass_solar: f64) -> f64 {
    let two_thirds = det_math::cbrt(mass_solar * mass_solar);
    LUMINOSITY_COEFFICIENT * two_thirds / (AGE_FLOOR_MYR * AGE_FLOOR_MYR) * LUMINOSITY_SUN_NOMINAL_W
}

/// `T = T☉ᴺ [(L/L☉ᴺ) / (R/R☉ᴺ)²]^(1/4)`.
fn temperature_k(luminosity_w: f64, radius_m: f64) -> f64 {
    let l = luminosity_w / LUMINOSITY_SUN_NOMINAL_W;
    let r = radius_m / RADIUS_SUN_NOMINAL_M;
    TEMPERATURE_SUN_NOMINAL_K * (l / (r * r)).sqrt().sqrt()
}

/// Valeurs d'un reste de nature `nature` (jamais [`Nature::Destroyed`]) et de GM `gm_m3_per_s2`.
pub fn values(nature: Nature, gm_m3_per_s2: f64) -> RemnantValues {
    if nature == Nature::BlackHole {
        return RemnantValues {
            radius_m: black_hole_radius_m(gm_m3_per_s2),
            temperature_k: 0.0,
            luminosity_w: 0.0,
        };
    }
    let mass_solar = stellar::to_solar_masses(gm_m3_per_s2);
    let radius_m = NEUTRON_STAR_RADIUS_M;
    let temperature_k = temperature_k(neutron_star_luminosity_w(mass_solar), radius_m);
    RemnantValues {
        radius_m,
        temperature_k,
        // Forme normalisée obligatoire (`creation-astres.md` § 1).
        luminosity_w: luminosity_w(radius_m, temperature_k),
    }
}

pub fn category_of(nature: Nature) -> CategoryId {
    match nature {
        Nature::BlackHole => BlackHole.id(),
        Nature::NeutronStar | Nature::Destroyed => NeutronStar.id(),
    }
}

/// Nature d'un reste existant dont le GM devient `gm_m3_per_s2`. `None` : l'objet n'est pas un reste.
pub fn nature_after(object: &Object, gm_m3_per_s2: f64) -> Option<Nature> {
    if object.category == BlackHole.id() {
        Some(Nature::BlackHole)
    } else if object.category == NeutronStar.id() {
        Some(
            if stellar::to_solar_masses(gm_m3_per_s2) > MAX_NEUTRON_STAR_SOLAR {
                Nature::BlackHole
            } else {
                Nature::NeutronStar
            },
        )
    } else {
        None
    }
}

fn provenance(nature: Nature) -> Provenance {
    let model = if nature == Nature::BlackHole {
        MODEL_BLACK_HOLE
    } else {
        MODEL_NEUTRON_STAR
    };
    Provenance::Estimated {
        model: ModelId(model.to_owned()),
    }
}

/// Catégorie, rayon (sauf `explicit_radius`), température et luminosité d'un reste de GM `gm_m3_per_s2`. Le GM est écrit
/// par l'appelant.
///
/// # Errors
/// Rayon hors bornes.
pub(crate) fn changes(
    object: &Object,
    nature: Nature,
    gm_m3_per_s2: f64,
    explicit_radius: bool,
) -> Result<Vec<Change>, EventError> {
    let v = values(nature, gm_m3_per_s2);
    let set = |key: &str, value_si, unit| Change::SetProperty {
        id: object.id,
        key: PropertyKey::new(key),
        quantity: Quantity {
            value_si,
            unit,
            provenance: provenance(nature),
        },
    };
    let mut out = Vec::new();
    let category = category_of(nature);
    if object.category != category {
        out.push(Change::SetCategory {
            id: object.id,
            category,
        });
    }
    if !explicit_radius {
        bounds::check_property(keys::RADIUS, v.radius_m, Unit::M)?;
        out.push(set(keys::RADIUS, v.radius_m, Unit::M));
    }
    out.push(set(keys::EFFECTIVE_TEMPERATURE, v.temperature_k, Unit::K));
    out.push(set(keys::LUMINOSITY, v.luminosity_w, Unit::W));
    Ok(out)
}
