//! Grandeur `surface` d'une planète créée (ADR-0032 point 5, lot 4 d'E2.1) : quel générateur, quelle version, quelle
//! graine, et la température figée à la création. Les pixels ne sont jamais enregistrés : ils se recalculent.
//!
//! Une partie sans cette grandeur (E1.2, lots 1 à 3) garde la teinte unie.

use pandora_model::{Object, PropertyKey, Provenance, Quantity, RenderHint, Unit, keys};

/// Générateur et version donnés aux nouvelles planètes ; `app` vérifie que le générateur les connaît.
pub const SURFACE_GENERATOR_ID: &str = "pandora-surface";
pub const SURFACE_VERSION: u32 = 1;

/// Sel de la graine tirée de l'identifiant quand la saisie n'en donne pas.
const SEED_SALT: u64 = 0x5355_5246_4143_4531;

/// Graine par défaut : finaliseur SplitMix64 de l'identifiant de l'objet, donc la même à l'aperçu et à la création.
pub fn default_surface_seed(object: u64) -> u64 {
    let mut z = (object ^ SEED_SALT).wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

pub(crate) fn surface_quantity(seed: u64, temperature_k: f64) -> Quantity {
    Quantity {
        value_si: temperature_k,
        unit: Unit::K,
        provenance: Provenance::Generated {
            generator: SURFACE_GENERATOR_ID.to_owned(),
            version: SURFACE_VERSION,
            seed,
        },
    }
}

/// Indice de rendu de la surface d'un astre créé. `None` : corps réel, ou pas de surface.
pub(crate) fn surface_hint(object: &Object) -> Option<RenderHint> {
    if object.horizons_id.is_some() {
        return None;
    }
    let quantity = object.properties.get(&PropertyKey::new(keys::SURFACE))?;
    match &quantity.provenance {
        Provenance::Generated {
            generator,
            version,
            seed,
        } => Some(RenderHint::GeneratedSurface {
            generator: generator.clone(),
            version: *version,
            seed: *seed,
            temperature_k: quantity.value_si,
        }),
        _ => None,
    }
}
