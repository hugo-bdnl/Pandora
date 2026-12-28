//! Branchement du terme zonal J2 / J4 (lot 1b d'E1.2, EF-04 (3)) : des corps aplatis du jeu de données ([`OblateBody`]) au champ
//! de `sim` ([`ZonalField`]), et deux lectures du monde pour les panneaux (EF-44) : constantes avec leur statut « non
//! recalculé » ([`World::zonal_constants`]) et pôle cinématique ([`World::zonal_pole`]).
//!
//! **« Non recalculé » (EF-04 (3), CA-111, lunes § 3.3).** J2, J4 et `R_ref` sont des constantes sourcées : un événement qui
//! change la masse ou le rayon d'un corps aplati (EF-16 et lois qui en dérivent) ne les recalcule pas. Le statut se LIT dans
//! le magasin, il ne s'y écrit pas : la masse, le GM ou le rayon de l'objet portent `Provenance::Modified { event, .. }` (ADR-0024)
//! ⇒ [`ZonalStatus::NotRecomputed`] avec cet événement ; sinon [`ZonalStatus::FromSource`]. Dérivé du magasin, il suit donc
//! l'annulation d'un événement et le retour arrière sans état propre. L'affichage du badge est au lot 3a (ui-dev).
//!
//! **Pôle cinématique (CA-111).** Le pôle est le modèle IAU/pck du fichier de données : fonction pure du temps, jamais lue ni
//! écrite par un événement. [`World::zonal_pole`] rend la direction pour un instant donné, identique avant et après un événement.

use std::collections::BTreeSet;
use std::sync::Arc;

use pandora_data::OblateBody;
use pandora_data::subsystem_bodies::Pole;
use pandora_events::DEBRIS_PROPERTY;
use pandora_model::{DynamicsRole, EventId, ObjectId, PropertyKey, Provenance, Quantity, keys};
use pandora_sim::{IauPole, PoleAngle, ZonalBody, ZonalBodySpec, ZonalField};

use crate::error::WorldError;
use crate::region::invalid;
use crate::world::{RegionBody, World};

/// Pôle IAU de sim depuis l'orientation de `pck00011` du jeu de données (indices d'angles à partir de 0, comme le fichier).
pub fn iau_pole(pole: &Pole) -> Result<IauPole, WorldError> {
    IauPole::new(
        pole.alpha0_deg_poly,
        pole.delta0_deg_poly,
        pole.angles
            .iter()
            .map(|a| PoleAngle {
                phase_deg: a.phase_deg,
                rate_deg_per_cy: a.rate_deg_per_cy,
                accel_deg_per_cy2: a.accel_deg_per_cy2,
            })
            .collect(),
        pole.alpha_sin_terms_deg.clone(),
        pole.delta_cos_terms_deg.clone(),
    )
    .map_err(WorldError::Sim)
}

/// Le champ zonal des corps massifs de `bodies` (indices de l'état massif : l'ordre des corps de rôle massif). Un corps aplati
/// absent de la région, ou un membre absent, est ignoré (région partielle : bascule de fidélité, corps retiré) ; `None` s'il
/// n'en reste aucun.
///
/// # Errors
/// Constante invalide (`ZonalBody::new`), pôle mal formé.
pub fn zonal_field_for(
    bodies: &[RegionBody],
    oblate: &[OblateBody],
) -> Result<Option<Arc<ZonalField>>, WorldError> {
    let massive: Vec<ObjectId> = bodies
        .iter()
        .filter(|b| b.role == DynamicsRole::Massive)
        .map(|b| b.id)
        .collect();
    zonal_field_for_ids(&massive, oblate)
}

/// Comme [`zonal_field_for`] pour la liste des identifiants des corps massifs, dans l'ordre de l'état massif.
///
/// # Errors
/// Voir [`zonal_field_for`].
pub fn zonal_field_for_ids(
    massive: &[ObjectId],
    oblate: &[OblateBody],
) -> Result<Option<Arc<ZonalField>>, WorldError> {
    let index_of = |id: ObjectId| massive.iter().position(|m| *m == id);
    let mut out = Vec::new();
    for b in oblate {
        let Some(index) = index_of(b.object) else {
            continue;
        };
        let members: Vec<usize> = b.members.iter().filter_map(|m| index_of(*m)).collect();
        out.push(
            ZonalBody::new(ZonalBodySpec {
                index,
                mu_alone_m3_per_s2: b.mu_alone_m3_per_s2.value_si,
                folded_gm_m3_per_s2: b.folded_gm_m3_per_s2,
                r_ref_m: b.r_ref_m.value_si,
                j2: b.j2.value_si,
                j4: b.j4.as_ref().map_or(0.0, |q| q.value_si),
                members,
                delta_j2: b.delta_j2,
                delta_j4: b.delta_j4,
                pole: iau_pole(&b.pole)?,
            })
            .map_err(WorldError::Sim)?,
        );
    }
    if out.is_empty() {
        return Ok(None);
    }
    let field = ZonalField::new(out).map_err(WorldError::Sim)?;
    field
        .validate_for(massive.len())
        .map_err(|e| invalid(format!("champ zonal incohérent avec la région : {e}")))?;
    Ok(Some(Arc::new(field)))
}

/// Les corps aplatis moins les amas de débris (`J_n = 0`, EVA § 2.4) : un amas n'a plus de terme zonal et ne ressent plus
/// de `ΔJ_n`. Les autres corps gardent les leurs.
pub(crate) fn without_debris(
    oblate: &[OblateBody],
    debris: &BTreeSet<ObjectId>,
) -> Vec<OblateBody> {
    oblate
        .iter()
        .filter(|b| !debris.contains(&b.object))
        .map(|b| {
            let mut b = b.clone();
            b.members.retain(|m| !debris.contains(m));
            b
        })
        .collect()
}

/// Statut des constantes zonales d'un corps (EF-44, CA-111).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZonalStatus {
    /// Valeurs de la source, la masse et le rayon du corps n'ont pas été modifiés par un événement.
    FromSource,
    /// « non recalculé » / « not recomputed » : un événement a modifié la masse ou le rayon, J2, J4 et `R_ref` sont
    /// restés ceux de la source. `event` : l'événement qui a modifié la masse, le GM ou le rayon.
    NotRecomputed { event: EventId },
}

/// Constantes zonales d'un corps aplati : valeurs et provenance de la source (jamais modifiées), et statut.
#[derive(Debug, Clone, PartialEq)]
pub struct ZonalConstants {
    pub r_ref_m: Quantity,
    pub j2: Quantity,
    pub j4: Option<Quantity>,
    pub status: ZonalStatus,
}

impl World {
    /// Les amas de débris du monde.
    pub(crate) fn debris_ids(&self) -> BTreeSet<ObjectId> {
        let key = PropertyKey::new(DEBRIS_PROPERTY);
        self.store
            .iter()
            .filter(|o| o.properties.contains_key(&key))
            .map(|o| o.id)
            .collect()
    }

    /// Constantes zonales de `id` (`None` : le corps n'est pas aplati, ou le monde n'a pas de corps aplati).
    pub fn zonal_constants(&self, id: ObjectId) -> Option<ZonalConstants> {
        let body = self.oblate.iter().find(|b| b.object == id)?;
        let object = self.store.get(id)?;
        // Un amas de débris n'a plus d'aplatissement (EVA § 2.4).
        if object
            .properties
            .contains_key(&PropertyKey::new(DEBRIS_PROPERTY))
        {
            return None;
        }
        let modified_by = [keys::MASS, keys::GM, keys::RADIUS]
            .into_iter()
            .find_map(|key| match object.properties.get(&PropertyKey::new(key)) {
                Some(Quantity {
                    provenance: Provenance::Modified { event, .. },
                    ..
                }) => Some(*event),
                _ => None,
            });
        Some(ZonalConstants {
            r_ref_m: body.r_ref_m.clone(),
            j2: body.j2.clone(),
            j4: body.j4.clone(),
            status: modified_by.map_or(ZonalStatus::FromSource, |event| {
                ZonalStatus::NotRecomputed { event }
            }),
        })
    }

    /// Direction du pôle nord de `id` dans les axes ICRF à `t_tdb_s` (modèle IAU 2015 de `pck00011`), fonction pure du temps :
    /// aucun événement ne la change (CA-111). `None` : pas un corps aplati.
    ///
    /// # Errors
    /// Pôle mal formé (jeu de données altéré).
    pub fn zonal_pole(&self, id: ObjectId, t_tdb_s: f64) -> Result<Option<[f64; 3]>, WorldError> {
        let Some(body) = self.oblate.iter().find(|b| b.object == id) else {
            return Ok(None);
        };
        Ok(Some(iau_pole(&body.pole)?.direction_at(t_tdb_s)))
    }
}
