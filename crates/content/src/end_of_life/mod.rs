//! Fin de vie d'une étoile forcée à exploser (`docs/physics/evenements-astres.md` § 1, « EVA ») : seuil et table de
//! [H00], reste par la recette « rapid » de [F12]. Fonctions pures, masses en M☉ nominales (`μ / (GM)☉ᴺ`). Seule
//! source de ces formules : l'événement `supernova` et sa prévision les appellent.
//!
//! - [H00] Hurley, Pols, Tout 2000, MNRAS 315:543, doi:10.1046/j.1365-8711.2000.03426.x (Z = 0,02).
//! - [F12] Fryer et al. 2012, ApJ 749:91, doi:10.1088/0004-637X/749/1/91, § 4.2.
//!
//! Voisins : [`kick`] (impulsion), [`energy`] (énergie reçue), [`remnant`] (propriétés du reste).

pub mod energy;
pub mod kick;
pub mod remnant;
mod table;

use pandora_sim::det_math;

pub use table::{DOMAIN_MAX_SOLAR, TABLE_MAX_SOLAR, table_at};

/// `b36`, `b37`, `b38` de [H00] à Z = 0,02 : `M_c,BAGB = (b36 M^b37 + b38)^(1/4)`.
const B36_ROOT: f64 = 0.144_521_6;
const B37: f64 = 4.0 * 1.304_129;
const B38_ROOT: f64 = 0.511_414_9;
/// L'étoile explose si `M_c,BAGB` atteint cette masse, M☉ (EVA § 1.2).
pub const EXPLOSION_CORE_SOLAR: f64 = 2.25;
/// `M_p`, masse de la proto-étoile à neutrons de [F12], M☉.
const PROTO_SOLAR: f64 = 1.0;
/// Retombée d'un petit cœur, et d'un effondrement direct forcé (EVA § 1.3), M☉.
const SMALL_FALLBACK_SOLAR: f64 = 0.2;
/// Au-dessus : trou noir (EVA § 1.3 ; aussi après une fusion, spec 006 PO-10), M☉.
pub const MAX_NEUTRON_STAR_SOLAR: f64 = 2.5;
/// `M_bar − M = 0,075 M²` (étoile à neutrons, [F12]).
const BINDING_COEFFICIENT: f64 = 0.075;
/// Masse gravitationnelle d'un trou noir : `0,9 M_bar` ([F12]).
const BLACK_HOLE_FRACTION: f64 = 0.9;

/// Ce que l'explosion laisse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Nature {
    /// Étoile entièrement détruite.
    Destroyed,
    NeutronStar,
    BlackHole,
}

/// Ce que le modèle prévoit pour l'étoile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelFate {
    /// Trop légère : elle n'explose jamais d'elle-même.
    BelowThreshold,
    Explodes,
    /// Trou noir sans explosion (`f_fb = 1`).
    DirectCollapse,
}

/// Bilan : `M0 = remnant + ejected + neutrino` (M☉).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Products {
    pub nature: Nature,
    pub remnant_solar: f64,
    pub baryonic_solar: f64,
    pub fallback_solar: f64,
    pub fallback_fraction: f64,
    pub ejected_solar: f64,
    pub neutrino_solar: f64,
}

/// La fin d'une étoile de `M0` à `t_e`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EndOfLife {
    pub mass_solar: f64,
    pub fate: ModelFate,
    /// Ce que donne l'explosion forcée.
    pub forced: Products,
    /// Le trou noir prévu sans explosion, pour un effondrement direct seulement.
    pub collapse: Option<Products>,
    /// Facteur de réduction `f` de l'impulsion (EVA § 1.4).
    pub kick_reduction: f64,
    /// Au-delà des ajustements de [H00] (50 M☉).
    pub extrapolated: bool,
    /// Au-delà de la table (100 M☉) : ses valeurs sont gardées (convention).
    pub beyond_model: bool,
    /// Rayon maximal atteint par l'étoile, R☉ ; `None` sous le seuil.
    pub max_radius_solar: Option<f64>,
}

/// `M_c,BAGB` de [H00], M☉.
pub fn core_mass_bagb_solar(mass_solar: f64) -> f64 {
    let fourth = |x: f64| (x * x) * (x * x);
    let inside = fourth(B36_ROOT) * det_math::pow(mass_solar, B37) + fourth(B38_ROOT);
    inside.sqrt().sqrt()
}

pub fn explodes(mass_solar: f64) -> bool {
    core_mass_bagb_solar(mass_solar) >= EXPLOSION_CORE_SOLAR
}

/// Masse qui retombe et fraction `f_fb`, recette « rapid » ; `true` : effondrement direct.
fn fallback(core_co_solar: f64, final_solar: f64) -> (f64, f64, bool) {
    let envelope = final_solar - PROTO_SOLAR;
    let partial = |m_fb: f64| (m_fb, m_fb / envelope, false);
    let whole = (envelope, 1.0, true);
    if core_co_solar < 2.5 {
        partial(SMALL_FALLBACK_SOLAR)
    } else if core_co_solar < 6.0 {
        partial(0.286 * core_co_solar - 0.514)
    } else if core_co_solar < 7.0 {
        whole
    } else if core_co_solar < 11.0 {
        let a1 = 0.25 - 1.275 / envelope;
        let f_fb = a1 * core_co_solar + (1.0 - 11.0 * a1);
        (f_fb * envelope, f_fb, false)
    } else {
        whole
    }
}

/// Reste d'une masse retombée `m_fb` : étoile à neutrons jusqu'à 2,5 M☉, trou noir au-delà.
fn products(mass_solar: f64, fallback_solar: f64, fallback_fraction: f64) -> Products {
    let baryonic = PROTO_SOLAR + fallback_solar;
    // Racine de `M_bar − M = 0,075 M²`.
    let k = BINDING_COEFFICIENT;
    let neutron = (-1.0 + (1.0 + 4.0 * k * baryonic).sqrt()) / (2.0 * k);
    let (nature, remnant) = if neutron <= MAX_NEUTRON_STAR_SOLAR {
        (Nature::NeutronStar, neutron)
    } else {
        (Nature::BlackHole, BLACK_HOLE_FRACTION * baryonic)
    };
    Products {
        nature,
        remnant_solar: remnant,
        baryonic_solar: baryonic,
        fallback_solar,
        fallback_fraction,
        ejected_solar: mass_solar - baryonic,
        neutrino_solar: baryonic - remnant,
    }
}

/// Fin de vie d'une étoile de `mass_solar` > 0.
pub fn end_of_life(mass_solar: f64) -> EndOfLife {
    let extrapolated = mass_solar > DOMAIN_MAX_SOLAR;
    let beyond_model = mass_solar > TABLE_MAX_SOLAR;
    if !explodes(mass_solar) {
        return EndOfLife {
            mass_solar,
            fate: ModelFate::BelowThreshold,
            forced: Products {
                nature: Nature::Destroyed,
                remnant_solar: 0.0,
                baryonic_solar: 0.0,
                fallback_solar: 0.0,
                fallback_fraction: 0.0,
                ejected_solar: mass_solar,
                neutrino_solar: 0.0,
            },
            collapse: None,
            kick_reduction: 1.0,
            extrapolated: false,
            beyond_model: false,
            max_radius_solar: None,
        };
    }
    let row = table_at(mass_solar);
    let (m_fb, f_fb, direct) = fallback(row.core_co_solar, row.final_solar);
    let predicted = products(mass_solar, m_fb, f_fb);
    let (fate, forced, collapse) = if direct {
        // Explosion forcée d'un effondrement direct : une étoile à neutrons (EVA § 1.3).
        let envelope = row.final_solar - PROTO_SOLAR;
        let forced = products(
            mass_solar,
            SMALL_FALLBACK_SOLAR,
            SMALL_FALLBACK_SOLAR / envelope,
        );
        (ModelFate::DirectCollapse, forced, Some(predicted))
    } else {
        (ModelFate::Explodes, predicted, None)
    };
    let kick_reduction = if forced.fallback_solar <= SMALL_FALLBACK_SOLAR {
        1.0
    } else {
        1.0 - forced.fallback_fraction
    };
    EndOfLife {
        mass_solar,
        fate,
        forced,
        collapse,
        kick_reduction,
        extrapolated,
        beyond_model,
        max_radius_solar: Some(row.max_radius_solar),
    }
}

#[cfg(test)]
mod tests;
