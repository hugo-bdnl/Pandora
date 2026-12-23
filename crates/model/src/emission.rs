//! Émission de lumière d'un corps (ADR-0031 points 1 et 2, spec 005 lot 1a) : ce que le rendu reçoit pour construire une
//! source. Un corps émet parce qu'il PORTE une émission, jamais à cause de son nom ou de sa catégorie.
//!
//! Grandeurs physiques seulement : aucune photométrie ici (bande V, table de D160 : lot 2).
//!
//! L'émission est une fonction pure de (modèle, `t`). En E2.1 le modèle est constant entre deux événements ; un modèle
//! variable dans le temps (E2.2) sera une variante de [`EmissionModel`] de plus, sans changer [`Emission`].
//!
//! # Luminosité
//! Toujours calculée à la lecture par [`luminosity_w`] depuis le rayon et la température en vigueur (CRA § 1 et § 3) :
//! la grandeur `luminosity` du magasin n'est pas lue, elle reste périmée quand le rayon change seul. La température
//! d'équilibre (lot 1b) lit la même valeur.
//!
//! # Le Soleil
//! Les données du Soleil ne portent pas de température : la valeur nominale la complète quand elle est ABSENTE, pour le
//! seul corps de numéro Horizons [`SUN_HORIZONS_ID`]. Non modifié (rayon nominal), il émet exactement `L☉ᴺ`.

use crate::ids::{PropertyKey, keys};
use crate::object::Object;

/// Identifiant Horizons (`COMMAND`) du Soleil.
pub const SUN_HORIZONS_ID: &str = "10";
/// `L☉ᴺ`, W : 3,828 × 10²⁶ (nominale exacte, IAU 2015 B3, `docs/physics/constantes.md`).
pub const LUMINOSITY_SUN_NOMINAL_W: f64 = 3.828e26;
/// `R☉ᴺ`, m : 6,957 × 10⁸ (nominale exacte, IAU 2015 B3, `docs/physics/constantes.md`).
pub const RADIUS_SUN_NOMINAL_M: f64 = 6.957e8;
/// `T☉ᴺ`, K : 5772 (nominale exacte, IAU 2015 B3, `docs/physics/constantes.md`).
pub const TEMPERATURE_SUN_NOMINAL_K: f64 = 5772.0;

/// Luminosité bolométrique, W, sous la forme normalisée obligatoire (CRA § 1, ADR-0032 point 1) :
/// `L = L☉ᴺ (R/R☉ᴺ)² (T/T☉ᴺ)⁴`. Produits seuls : déterministe, et exacte aux valeurs nominales.
pub fn luminosity_w(radius_m: f64, effective_temperature_k: f64) -> f64 {
    let r = radius_m / RADIUS_SUN_NOMINAL_M;
    let t = effective_temperature_k / TEMPERATURE_SUN_NOMINAL_K;
    LUMINOSITY_SUN_NOMINAL_W * (r * r) * ((t * t) * (t * t))
}

/// Ce qu'un corps émet à un instant : les trois grandeurs sont finies et strictement positives.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Emission {
    /// Rayon de la sphère émettrice, m.
    pub radius_m: f64,
    /// Température effective, K.
    pub effective_temperature_k: f64,
    /// Luminosité bolométrique, W.
    pub luminosity_w: f64,
}

/// Modèle d'émission d'un corps, tiré du magasin.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum EmissionModel {
    /// Constant entre deux événements (E2.1).
    Constant(Emission),
}

impl EmissionModel {
    /// Modèle de `object` : rayon et température du magasin, luminosité calculée (voir l'en-tête). `None` : rayon ou
    /// température absent, ou l'une des trois valeurs non finie ou non strictement positive.
    pub fn of(object: &Object) -> Option<Self> {
        let is_sun = object.horizons_id.as_deref() == Some(SUN_HORIZONS_ID);
        let stored = |key: &str| {
            object
                .properties
                .get(&PropertyKey::new(key))
                .map(|q| q.value_si)
        };
        let positive = |v: &f64| v.is_finite() && *v > 0.0;
        let radius_m = stored(keys::RADIUS).filter(positive)?;
        let effective_temperature_k = stored(keys::EFFECTIVE_TEMPERATURE)
            .or(is_sun.then_some(TEMPERATURE_SUN_NOMINAL_K))
            .filter(positive)?;
        let luminosity_w =
            Some(luminosity_w(radius_m, effective_temperature_k)).filter(positive)?;
        Some(Self::Constant(Emission {
            radius_m,
            effective_temperature_k,
            luminosity_w,
        }))
    }

    /// Émission à `t_tdb_s` (fonction pure).
    pub fn at(&self, _t_tdb_s: f64) -> Emission {
        match self {
            Self::Constant(emission) => *emission,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::{CategoryId, EventId, ObjectId, Provenance, Quantity, RegionId, Unit};

    fn object(name: &str, horizons_id: Option<&str>, values: &[(&str, f64)]) -> Object {
        let provenance = Provenance::Created { event: EventId(0) };
        let properties: BTreeMap<_, _> = values
            .iter()
            .map(|(key, value_si)| {
                let quantity = Quantity {
                    value_si: *value_si,
                    unit: Unit::Dimensionless,
                    provenance: provenance.clone(),
                };
                (PropertyKey::new(key), quantity)
            })
            .collect();
        Object {
            id: ObjectId(1),
            category: CategoryId::new("any"),
            name: name.to_owned(),
            horizons_id: horizons_id.map(str::to_owned),
            region: RegionId(0),
            provenance: provenance.clone(),
            state_provenance: provenance,
            properties,
        }
    }

    fn emission(o: &Object) -> Option<Emission> {
        EmissionModel::of(o).map(|m| m.at(0.0))
    }

    #[test]
    fn a_body_with_a_radius_and_a_temperature_emits_the_normalised_luminosity() {
        // La luminosité du magasin, périmée ou non, n'est pas lue.
        let star = object(
            "Alpha",
            None,
            &[
                (keys::RADIUS, 2.0 * RADIUS_SUN_NOMINAL_M),
                (keys::EFFECTIVE_TEMPERATURE, TEMPERATURE_SUN_NOMINAL_K / 2.0),
                (keys::LUMINOSITY, 1.0),
            ],
        );
        let expected = Emission {
            radius_m: 2.0 * RADIUS_SUN_NOMINAL_M,
            effective_temperature_k: TEMPERATURE_SUN_NOMINAL_K / 2.0,
            luminosity_w: LUMINOSITY_SUN_NOMINAL_W / 4.0,
        };
        let model = EmissionModel::of(&star).expect("émission");
        assert_eq!(model.at(0.0), expected);
        assert_eq!(model.at(1.0e12), expected);
    }

    #[test]
    fn the_unmodified_sun_has_exactly_the_nominal_values() {
        let sun = object("Sun", Some("10"), &[(keys::RADIUS, 6.957e8)]);
        assert_eq!(
            emission(&sun),
            Some(Emission {
                radius_m: 6.957e8,
                effective_temperature_k: 5772.0,
                luminosity_w: 3.828e26,
            })
        );
        // Une température du magasin (Soleil modifié) prime.
        let modified = object(
            "Sun",
            Some("10"),
            &[(keys::RADIUS, 7.0e8), (keys::EFFECTIVE_TEMPERATURE, 6000.0)],
        );
        let e = emission(&modified).expect("émission");
        assert_eq!(e.effective_temperature_k, 6000.0);
        assert_eq!(e.luminosity_w, luminosity_w(7.0e8, 6000.0));
    }

    #[test]
    fn a_name_or_a_category_never_makes_a_body_emit() {
        let named = object("Sun", None, &[(keys::RADIUS, 6.957e8)]);
        assert_eq!(emission(&named), None);
        let jupiter = object("Sun", Some("599"), &[(keys::RADIUS, 6.9911e7)]);
        assert_eq!(emission(&jupiter), None);
    }

    #[test]
    fn without_a_positive_finite_radius_and_temperature_there_is_no_emission() {
        let t = (keys::EFFECTIVE_TEMPERATURE, 3000.0);
        assert_eq!(emission(&object("a", None, &[t])), None);
        assert_eq!(emission(&object("a", Some("10"), &[])), None);
        for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            let o = object("a", None, &[(keys::RADIUS, bad), t]);
            assert_eq!(emission(&o), None, "rayon {bad}");
            let o = object(
                "a",
                None,
                &[(keys::RADIUS, 1.0e8), (keys::EFFECTIVE_TEMPERATURE, bad)],
            );
            assert_eq!(emission(&o), None, "température {bad}");
        }
    }
}
