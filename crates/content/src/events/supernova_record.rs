//! Ce qu'une supernova enregistre à son application (`docs/physics/effets-visuels.md` § 7 et EVA § 1.7) : ce qui n'existe
//! plus après elle. SI, `f64` ; positions et vitesses dans le repère de la région (le barycentre ICRF pour la région
//! solaire), l'instant et l'étoile étant ceux de l'événement.

use pandora_events::EventContext;
use pandora_model::{Category, Object, PropertyKey, keys};
use pandora_sim::disruption::DWARF_PLANET_MIN_RADIUS_M;
use serde::{Deserialize, Serialize};

use super::supernova::Mark;
use crate::categories::{DwarfPlanet, Moon, Planet};
use crate::end_of_life::{Nature, energy};
use crate::stellar::RADIUS_SUN_NOMINAL_M;

/// Énergie reçue par une planète ou une lune, et ses mentions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Received {
    pub object: u64,
    /// Distance à l'étoile à `t_e`, sans retard de propagation, autres systèmes compris.
    pub distance_m: f64,
    pub fluence_j_per_m2: f64,
    pub energy_j: f64,
    pub binding_j: f64,
    /// Borne haute.
    pub ratio: f64,
    /// TX-51.
    pub destruction_possible: bool,
    /// Plus près que le rayon maximal de l'étoile (TX-54).
    pub inside_max_radius: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Record {
    pub mu_before_m3_per_s2: f64,
    /// `M_ej (GM)☉ᴺ`.
    pub ejected_mu_m3_per_s2: f64,
    pub remnant_mu_m3_per_s2: f64,
    pub neutrino_mu_m3_per_s2: f64,
    /// Région de l'étoile ; les positions et vitesses y sont rapportées (axes ICRF, origine de la région).
    pub region: u32,
    pub radius_before_m: f64,
    pub position_before_m: [f64; 3],
    pub velocity_before_m_per_s: [f64; 3],
    pub nature: Nature,
    pub mark: Mark,
    /// Supergéante (E2.2b) ; toujours absent en E2.2a.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hydrogen_envelope_mu_m3_per_s2: Option<f64>,
    /// Par identifiant croissant.
    pub received: Vec<Received>,
}

fn positive(object: &Object, key: &str) -> Option<f64> {
    object
        .properties
        .get(&PropertyKey::new(key))
        .map(|q| q.value_si)
        .filter(|v| v.is_finite() && *v > 0.0)
}

/// Planètes, lunes et grandes planètes naines : les astres que « Détruire » propose.
fn receives(object: &Object) -> bool {
    object.category == Planet.id()
        || object.category == Moon.id()
        || (object.category == DwarfPlanet.id()
            && positive(object, keys::RADIUS).is_some_and(|r| r >= DWARF_PLANET_MIN_RADIUS_M))
}

pub(super) fn received_by_bodies(
    ctx: &EventContext<'_>,
    star: &Object,
    star_position_m: [f64; 3],
    max_radius_solar: Option<f64>,
) -> Vec<Received> {
    let origin = |region| ctx.states.region_offset_m(region);
    let max_radius_m = max_radius_solar.map(|r| r * RADIUS_SUN_NOMINAL_M);
    ctx.objects
        .iter()
        .filter(|o| o.id != star.id && receives(o))
        .filter_map(|o| {
            // Sans décalage connu, seuls les corps de la région de l'étoile ont une distance.
            let shift = if o.region == star.region {
                [0.0; 3]
            } else {
                let (a, b) = (origin(o.region)?, origin(star.region)?);
                std::array::from_fn(|k| a[k] - b[k])
            };
            let at = ctx.states.state(o.id)?.position_m;
            let d: [f64; 3] = std::array::from_fn(|k| shift[k] + (at[k] - star_position_m[k]));
            let distance_m = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            let (radius, gm) = (positive(o, keys::RADIUS)?, positive(o, keys::GM)?);
            if distance_m <= 0.0 {
                return None;
            }
            let r = energy::received(distance_m, radius, gm);
            Some(Received {
                object: o.id.0,
                distance_m,
                fluence_j_per_m2: r.fluence_j_per_m2,
                energy_j: r.energy_j,
                binding_j: r.binding_j,
                ratio: r.ratio,
                destruction_possible: r.destruction_possible(),
                inside_max_radius: max_radius_m.is_some_and(|m| distance_m < m),
            })
        })
        .collect()
}
