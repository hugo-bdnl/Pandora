//! Orientation publiée de chaque corps (lot 3g d'E1.2, D136, CA-128 ; `docs/physics/orientation-corps.md`).
//!
//! L'orientation d'un corps est une fonction PURE de (corps, `t` TDB) : aucun état intégré, aucun effet d'un événement
//! (§ 1, règle 1). Les éléments sont ceux de `data/bodies/subsystems.json` (`pck00011.tpc`), lus par le même [`IauPole`] que le
//! zonal, la collision et la forme aplatie : [`crate::zonal::iau_pole`] fournit le pôle, [`orientation_pole`] y ajoute `W`. Le
//! pôle du rendu (`orientation * Y`) est donc exactement `IauPole::direction_at(t)` (`TOL-80` (c)).
//!
//! La table est indexée par le numéro Horizons de l'OBJET (`Object::horizons_id` : `10` Soleil, `399` Terre, `499` Mars, `1;`
//! Cérès...). Un objet créé par un événement, ou sans élément, reçoit `DQuat::IDENTITY` (§ 7) : aucune donnée, rien d'inventé.

use std::sync::Arc;

use glam::DQuat;
use pandora_data::DataSet;
use pandora_data::subsystem_bodies::Pole;
use pandora_model::{Object, PropertyKey, keys};
use pandora_sim::IauPole;

use crate::error::WorldError;
use crate::region::invalid;
use crate::zonal::iau_pole;

/// Le modèle de pôle d'un corps AVEC son méridien origine `W` : [`iau_pole`] (le pôle du zonal) plus `pm_deg_poly` et
/// `pm_sin_terms_deg`.
///
/// # Errors
/// `W` absent du jeu de données, valeur non finie ou indice d'angle hors de la table.
pub fn orientation_pole(pole: &Pole) -> Result<IauPole, WorldError> {
    let w = pole
        .pm_deg_poly
        .ok_or_else(|| invalid("élément de rotation sans méridien origine (pm_deg_poly)"))?;
    iau_pole(pole)?
        .with_prime_meridian(w, pole.pm_sin_terms_deg.clone())
        .map_err(WorldError::Sim)
}

/// Rotation du repère « sphère » du rendu vers l'ICRF à `t_tdb_s` (`+Y` = pôle nord IAU) ; `IDENTITY` sans `W`.
pub fn orientation_at(pole: &IauPole, t_tdb_s: f64) -> DQuat {
    pole.orientation_xyzw(t_tdb_s)
        .map_or(DQuat::IDENTITY, |[x, y, z, w]| DQuat::from_xyzw(x, y, z, w))
}

/// Pôle et méridien d'un corps créé par `create-body` (creation-astres.md § 5), depuis les grandeurs du magasin :
/// période, `alpha0`, `delta0`, `W0`. `None` pour un corps réel, ou si une des quatre manque ou est inutilisable (corps
/// d'E1.2 : identité).
pub fn created_pole(object: &Object) -> Option<IauPole> {
    if object.horizons_id.is_some() {
        return None;
    }
    let value = |key: &str| {
        object
            .properties
            .get(&PropertyKey::new(key))
            .map(|q| q.value_si)
    };
    IauPole::uniform_rotation(
        value(keys::POLE_RIGHT_ASCENSION)?,
        value(keys::POLE_DECLINATION)?,
        value(keys::PRIME_MERIDIAN_J2000)?,
        value(keys::ROTATION_PERIOD)?,
    )
    .ok()
}

/// Les modèles d'orientation du monde, par numéro Horizons de l'objet. Immuable, partagé par `Arc` avec les plans de lecture.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OrientationTable {
    entries: Vec<(String, Arc<IauPole>)>,
}

impl OrientationTable {
    /// Aucun élément : tous les corps en identité (monde assemblé sans jeu de données).
    pub fn empty() -> Self {
        Self::default()
    }

    /// Les 26 corps du jeu de données (`subsystems.json`) ; vide pour la scène d'E1.1 (fichier non lu).
    ///
    /// # Errors
    /// Élément mal formé (`W` absent, valeur non finie).
    pub fn from_dataset(ds: &DataSet) -> Result<Self, WorldError> {
        match &ds.subsystems {
            Some(subs) => Self::from_poles(subs.poles()),
            None => Ok(Self::empty()),
        }
    }

    /// Table de `(numéro Horizons, pôle)`.
    ///
    /// # Errors
    /// Voir [`orientation_pole`] ; numéro en double.
    pub fn from_poles<'a>(
        poles: impl IntoIterator<Item = (&'a str, &'a Pole)>,
    ) -> Result<Self, WorldError> {
        let mut entries: Vec<(String, Arc<IauPole>)> = Vec::new();
        for (horizons_id, pole) in poles {
            if entries.iter().any(|(h, _)| h == horizons_id) {
                return Err(invalid(format!(
                    "élément de rotation en double pour {horizons_id}"
                )));
            }
            entries.push((horizons_id.to_owned(), Arc::new(orientation_pole(pole)?)));
        }
        Ok(Self { entries })
    }

    /// Le modèle de l'objet de numéro Horizons `horizons_id` ; `None` : sans élément.
    pub fn get(&self, horizons_id: &str) -> Option<&Arc<IauPole>> {
        self.entries
            .iter()
            .find(|(h, _)| h == horizons_id)
            .map(|(_, pole)| pole)
    }

    /// Nombre de corps qui ont des éléments.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use pandora_model::{CategoryId, EventId, ObjectId, Provenance, Quantity, RegionId, Unit};

    use super::*;

    fn object(horizons_id: Option<&str>, values: &[(&str, f64)]) -> Object {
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
            name: "Earth".to_owned(),
            horizons_id: horizons_id.map(str::to_owned),
            region: RegionId(0),
            provenance: provenance.clone(),
            state_provenance: provenance,
            properties,
        }
    }

    #[test]
    fn a_created_body_turns_from_its_stored_quantities_only() {
        let values = [
            (keys::POLE_RIGHT_ASCENSION, 1.0),
            (keys::POLE_DECLINATION, 0.5),
            (keys::PRIME_MERIDIAN_J2000, 2.0),
            (keys::ROTATION_PERIOD, 86_400.0),
        ];
        let pole = created_pole(&object(None, &values)).expect("pôle");
        let (alpha, delta) = pole.angles_deg(1.0e9);
        assert!((alpha.to_radians() - 1.0).abs() < 1.0e-12);
        assert!((delta.to_radians() - 0.5).abs() < 1.0e-12);
        // Un tour par jour : W avance de 90° en un quart de jour.
        let w = |t: f64| pole.prime_meridian_deg(t).expect("W");
        assert!((w(21_600.0) - w(0.0) - 90.0).abs() < 1.0e-9);
        assert_eq!(created_pole(&object(Some("399"), &values)), None);
        for missing in 0..values.len() {
            let mut partial = values.to_vec();
            partial.remove(missing);
            assert_eq!(created_pole(&object(None, &partial)), None, "{missing}");
        }
    }
}
