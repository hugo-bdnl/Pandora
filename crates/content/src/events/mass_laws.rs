//! Grandeurs dérivées d'un changement de masse d'un corps massif (lot P5c ; EF-17, EF-18, EF-19), pour `modify-body`.
//!
//! Le GM d'un corps massif change (`mass` devient `mu = G m`, ou `gm` saisi tel quel) : `derived_changes` rend les
//! `SetProperty` qui suivent, à écrire DANS LE MÊME événement atomique (donc annulés ensemble, bit à bit) :
//!
//! | Cible | Loi de rayon (`radius_law`) | Écrit |
//! |---|---|---|
//! | Non-étoile | `constant-density` (défaut) : `R_new = R_old (GM_new/GM_old)^{1/3}` | rayon |
//! | Non-étoile | `constant-radius` | rien : le rayon reste, au bit près |
//! | Étoile | `stellar` (défaut) : relation d'Eker et al. 2018 ([`crate::stellar`]) | rayon, L, T |
//! | Étoile | `constant-density` ou `constant-radius` (modele-dynamique.md « Rayon après changement de masse ») | L et T, plus le rayon pour la densité constante |
//!
//! Un rayon saisi dans la même charge utile prime sur la loi (choix explicite de l'utilisateur) ; L et T d'une étoile
//! restent ceux de la relation.
//!
//! Provenances (ADR-0012) : une valeur calculée est `Derived { modèle, [GM de l'objet] }`, `Speculative { modèle, motif }`
//! quand la masse d'une étoile sort de 0,179 à 31 M☉ (EF-19, D27 : valeurs extrapolées, simulation non bloquée ; le
//! monde émet l'avertissement « hors domaine »). Étoile : [`crate::categories::star::STAR_ID`] ; le Soleil, ancré, se
//! reconnaît à son identifiant Horizons ([`crate::stellar::SUN_HORIZONS_ID`]).

use pandora_events::{Change, EventError};
use pandora_model::{
    DerivedInput, MessageKey, ModelError, ModelId, Object, ObjectId, PropertyKey, Provenance,
    Quantity, QuantityRef, Unit, keys,
};
use pandora_sim::det_math;
use serde::{Deserialize, Serialize};

use crate::bounds;
use crate::categories::star::STAR_ID;
use crate::end_of_life::remnant;
use crate::stellar::{self, SUN_ANCHOR, SUN_HORIZONS_ID, StellarValues};

/// Identifiant du modèle « rayon à densité constante » dans les provenances `Derived`.
pub const CONSTANT_DENSITY_MODEL_ID: &str = "radius-constant-density";

/// Loi de rayon après un changement de masse (EF-17).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RadiusLaw {
    /// `R ∝ m^{1/3}` (défaut hors étoiles).
    ConstantDensity,
    /// Le rayon ne change pas.
    ConstantRadius,
    /// Relation stellaire d'etoiles.md (étoiles seulement ; défaut d'une étoile).
    Stellar,
}

/// Les `SetProperty` dérivés d'un nouveau GM `new_gm` de l'objet `object` (classe `Massif`).
///
/// `explicit_radius` : la charge utile fixe déjà le rayon ; `law` : choix de l'utilisateur, absent = défaut de la cible.
///
/// # Errors
/// `InvalidPayload` (relation stellaire pour un corps qui n'est pas une étoile), `OutOfBounds` (rayon dérivé hors de
/// `]0, 10¹²]` m, ou valeur non finie), `Model(UnitMismatch)` (L ou T existant d'une autre unité).
pub(crate) fn derived_changes(
    object: &Object,
    new_gm: f64,
    law: Option<RadiusLaw>,
    explicit_radius: bool,
) -> Result<Vec<Change>, EventError> {
    // Un reste reprend ses propres formules, quelle que soit la loi choisie (EVA § 1.8).
    if let Some(nature) = remnant::nature_after(object, new_gm) {
        return remnant::changes(object, nature, new_gm, explicit_radius);
    }
    let is_star = object.category.0 == STAR_ID;
    let law = law.unwrap_or(if is_star {
        RadiusLaw::Stellar
    } else {
        RadiusLaw::ConstantDensity
    });
    if law == RadiusLaw::Stellar && !is_star {
        return Err(EventError::InvalidPayload(
            "relation stellaire : réservée aux étoiles".to_owned(),
        ));
    }
    let stellar = is_star.then(|| {
        let anchor =
            (object.horizons_id.as_deref() == Some(SUN_HORIZONS_ID)).then_some(&SUN_ANCHOR);
        stellar::star_values(new_gm, anchor)
    });
    let mut changes = Vec::new();
    if !explicit_radius {
        let radius = match (law, &stellar) {
            (RadiusLaw::Stellar, Some(values)) => {
                Some((values.radius_m, stellar_provenance(object.id, values)))
            }
            (RadiusLaw::ConstantDensity, _) => {
                constant_density_radius(object, new_gm).map(|r| (r, density_provenance(object.id)))
            }
            _ => None,
        };
        if let Some((value_si, provenance)) = radius {
            bounds::check_property(keys::RADIUS, value_si, Unit::M)?;
            changes.push(set(object, keys::RADIUS, value_si, Unit::M, provenance)?);
        }
    }
    if let Some(values) = stellar {
        let provenance = stellar_provenance(object.id, &values);
        for (key, value_si, unit) in [
            (keys::LUMINOSITY, values.luminosity_w, Unit::W),
            (
                keys::EFFECTIVE_TEMPERATURE,
                values.effective_temperature_k,
                Unit::K,
            ),
        ] {
            if !(value_si.is_finite() && value_si > 0.0) {
                return Err(EventError::OutOfBounds {
                    quantity: key.to_owned(),
                    value: value_si,
                });
            }
            changes.push(set(object, key, value_si, unit, provenance.clone())?);
        }
    }
    Ok(changes)
}

/// `R_old (GM_new/GM_old)^{1/3}` ; `None` sans rayon ou sans GM antérieurs (rien à mettre à l'échelle).
fn constant_density_radius(object: &Object, new_gm: f64) -> Option<f64> {
    let old_radius = object.properties.get(&PropertyKey::new(keys::RADIUS))?;
    let old_gm = object.properties.get(&PropertyKey::new(keys::GM))?;
    Some(old_radius.value_si * det_math::cbrt(new_gm / old_gm.value_si))
}

fn gm_input(id: ObjectId) -> DerivedInput {
    DerivedInput::Quantity(QuantityRef {
        object: id,
        key: PropertyKey::new(keys::GM),
    })
}

fn density_provenance(id: ObjectId) -> Provenance {
    Provenance::Derived {
        model: ModelId(CONSTANT_DENSITY_MODEL_ID.to_owned()),
        inputs: vec![gm_input(id)],
    }
}

/// Dans le domaine : dérivé du GM par le modèle ; hors domaine : spéculatif (EF-19, ADR-0012).
fn stellar_provenance(id: ObjectId, values: &StellarValues) -> Provenance {
    let model = ModelId(stellar::MODEL_ID.to_owned());
    if values.is_extrapolated() {
        Provenance::Speculative {
            model,
            reason: MessageKey::from_static(stellar::EXTRAPOLATED_REASON_KEY),
        }
    } else {
        Provenance::Derived {
            model,
            inputs: vec![gm_input(id)],
        }
    }
}

/// `SetProperty` d'une grandeur dérivée ; l'unité d'une grandeur existante doit être la même.
fn set(
    object: &Object,
    key: &str,
    value_si: f64,
    unit: Unit,
    provenance: Provenance,
) -> Result<Change, EventError> {
    let key = PropertyKey::new(key);
    if let Some(previous) = object.properties.get(&key)
        && previous.unit != unit
    {
        return Err(EventError::Model(ModelError::UnitMismatch(key)));
    }
    Ok(Change::SetProperty {
        id: object.id,
        key,
        quantity: Quantity {
            value_si,
            unit,
            provenance,
        },
    })
}

#[cfg(test)]
mod tests {
    use pandora_model::Category;

    use super::*;
    use crate::categories::Star;

    #[test]
    fn the_star_id_is_the_category_id() {
        assert_eq!(Star.id().0, STAR_ID);
    }

    #[test]
    fn laws_use_the_kebab_case_names_of_the_payload() {
        for (law, name) in [
            (RadiusLaw::ConstantDensity, "constant-density"),
            (RadiusLaw::ConstantRadius, "constant-radius"),
            (RadiusLaw::Stellar, "stellar"),
        ] {
            assert_eq!(serde_json::to_value(law).unwrap(), name);
            assert_eq!(
                serde_json::from_value::<RadiusLaw>(name.into()).unwrap(),
                law
            );
        }
    }
}
