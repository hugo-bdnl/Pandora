//! Composition d'une planète et teinte unie d'un corps créé (ADR-0032 points 1 et 4, `docs/physics/creation-astres.md`
//! § 2 ; spec 005 lot 1a). Aucune loi de calcul ici (rayon, valeurs par défaut : lot 1b).

use crate::error::ModelError;
use crate::ids::{PropertyKey, keys};
use crate::object::Object;

/// Dépassement de 1 admis pour la somme glace + gaz : quelques ulp d'arrondi de saisie (0,71 % et 99,29 % donnent
/// 1,0000000000000002).
pub const FRACTION_SUM_TOLERANCE: f64 = 4.0 * f64::EPSILON;
/// Seuil de fraction de gaz de la classe `Gas` (CRA § 2.2, convention).
pub const GAS_CLASS_MIN_FRACTION: f64 = 0.01;
/// Seuil de fraction de glace de la classe `Ice` (CRA § 2.2, convention).
pub const ICE_CLASS_MIN_FRACTION: f64 = 0.05;

/// Classe d'une composition (CRA § 2.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompositionClass {
    Rock,
    Ice,
    Gas,
}

/// Fractions de masse de glace et de gaz (H/He) ; le reste est de la roche.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Composition {
    ice_fraction: f64,
    gas_fraction: f64,
}

impl Composition {
    /// `None` : fraction non finie ou hors de [0 ; 1], ou somme supérieure à 1 (CRA § 2.1) de plus de
    /// [`FRACTION_SUM_TOLERANCE`].
    pub fn new(ice_fraction: f64, gas_fraction: f64) -> Option<Self> {
        let unit = 0.0..=1.0;
        let valid = unit.contains(&ice_fraction)
            && unit.contains(&gas_fraction)
            && ice_fraction + gas_fraction <= 1.0 + FRACTION_SUM_TOLERANCE;
        valid.then_some(Self {
            ice_fraction,
            gas_fraction,
        })
    }

    pub fn ice_fraction(&self) -> f64 {
        self.ice_fraction
    }

    pub fn gas_fraction(&self) -> f64 {
        self.gas_fraction
    }

    /// Part de roche, jamais négative.
    pub fn rock_fraction(&self) -> f64 {
        (1.0 - self.ice_fraction - self.gas_fraction).max(0.0)
    }

    /// Contrôle entre grandeurs d'un objet ENTIER (une fraction absente vaut 0). Le magasin l'applique à tout objet ajouté
    /// ou chargé, pas à une écriture seule (`with_property`), dont l'état peut être intermédiaire : un événement qui
    /// réécrit les fractions l'appelle sur l'objet FINAL, sinon sa partie enregistrée serait refusée au chargement.
    ///
    /// # Errors
    /// `OutOfRange` sur `gas_fraction`.
    pub fn check_object(object: &Object) -> Result<(), ModelError> {
        let value = |key: &str| {
            object
                .properties
                .get(&PropertyKey::new(key))
                .map_or(0.0, |q| q.value_si)
        };
        let (ice, gas) = (value(keys::ICE_FRACTION), value(keys::GAS_FRACTION));
        match Self::new(ice, gas) {
            Some(_) => Ok(()),
            None => Err(ModelError::OutOfRange {
                key: PropertyKey::new(keys::GAS_FRACTION),
                value_si: gas,
            }),
        }
    }

    pub fn class(&self) -> CompositionClass {
        if self.gas_fraction >= GAS_CLASS_MIN_FRACTION {
            CompositionClass::Gas
        } else if self.ice_fraction >= ICE_CLASS_MIN_FRACTION {
            CompositionClass::Ice
        } else {
            CompositionClass::Rock
        }
    }
}

/// Ce que le rendu lit pour la teinte unie d'un corps créé (`create-body` écrit toujours les DEUX fractions, zéros
/// compris, sans quoi une planète rocheuse n'aurait pas de teinte) : réflectance lambertienne égale à l'albédo de Bond, la même en
/// R, V et B avant teinte (CRA § 2.2). La couleur par classe est au choix du rendu.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UniformTint {
    pub composition: Composition,
    /// Albédo de Bond, dans [0 ; 1].
    pub bond_albedo: f64,
}

impl UniformTint {
    /// `None` pour un corps réel (`horizons_id`), ou si la glace, le gaz ou l'albédo de Bond manque ou est hors bornes
    /// (corps d'E1.2 : il garde la couleur par défaut du rendu).
    pub fn of(object: &Object) -> Option<Self> {
        if object.horizons_id.is_some() {
            return None;
        }
        let value = |key: &str| {
            object
                .properties
                .get(&PropertyKey::new(key))
                .map(|q| q.value_si)
        };
        let composition = Composition::new(value(keys::ICE_FRACTION)?, value(keys::GAS_FRACTION)?)?;
        let bond_albedo = value(keys::BOND_ALBEDO).filter(|a| (0.0..=1.0).contains(a))?;
        Some(Self {
            composition,
            bond_albedo,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_composition_is_two_positive_fractions_of_sum_at_most_one() {
        for (ice, gas) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (0.3, 0.7)] {
            assert!(Composition::new(ice, gas).is_some(), "{ice} {gas}");
        }
        for (ice, gas) in [(-0.1, 0.0), (0.0, -0.1), (0.6, 0.5), (f64::NAN, 0.0)] {
            assert!(Composition::new(ice, gas).is_none(), "{ice} {gas}");
        }
    }

    #[test]
    fn the_class_follows_cra_2_2() {
        let class = |ice, gas| Composition::new(ice, gas).expect("composition").class();
        assert_eq!(class(0.0, 0.0), CompositionClass::Rock);
        assert_eq!(class(0.049, 0.009), CompositionClass::Rock);
        assert_eq!(class(0.05, 0.0), CompositionClass::Ice);
        assert_eq!(class(0.5, 0.01), CompositionClass::Gas);
    }
}
