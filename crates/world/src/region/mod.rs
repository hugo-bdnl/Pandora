//! Propagateurs de région par niveau de fidélité (ADR-0013).

pub mod analytic;
pub mod frozen;
pub mod nbody;
pub mod testmass_start;

use pandora_events::Change;
use pandora_model::{Fidelity, ModelId, StateVector};
use pandora_sim::{Contact, SimError};
use sha2::Digest;

use crate::error::WorldError;

pub use analytic::AnalyticRegion;
pub use frozen::FrozenRegion;
pub use nbody::{NBodyRegion, NBodySnapshot};

pub trait RegionPropagator: Send {
    fn fidelity(&self) -> Fidelity;
    /// Pour `Provenance::Derived` des états.
    fn model(&self) -> ModelId;
    fn time_tdb_s(&self) -> f64;
    fn advance_to(&mut self, t_tdb_s: f64) -> Result<Vec<Contact>, WorldError>;
    /// Repère local de la région.
    fn state(&self, local: usize, t_tdb_s: f64) -> Result<StateVector, WorldError>;
    fn apply(&mut self, change: &Change, local: Option<usize>) -> Result<(), WorldError>;
    fn snapshot(&self) -> Box<dyn PropagatorSnapshot>;
    fn restore(&mut self, s: &dyn PropagatorSnapshot) -> Result<(), WorldError>;
    /// Vérifie, sans rien modifier, que `restore(s)` serait accepté (type du snapshot, cohérence avec la région).
    /// `World::rewind_to` l'appelle sur toutes les régions avant de restaurer la première : un refus ne change rien.
    /// Par défaut, accepte (le propagateur détecte alors son refus dans `restore`).
    fn can_restore(&self, s: &dyn PropagatorSnapshot) -> Result<(), WorldError> {
        let _ = s;
        Ok(())
    }
    fn hash_into(&self, h: &mut sha2::Sha256);
    /// Indice local du primaire pour un propagateur qui en a un en propre (région analytique) ; `None` sinon.
    /// Sert à `World::from_parts` pour vérifier la cohérence avec `Region::primary`.
    fn primary_local(&self) -> Option<usize> {
        None
    }
}

pub trait PropagatorSnapshot: Send + Sync {
    fn bytes(&self) -> usize;
    fn as_any(&self) -> &dyn std::any::Any;
}

/// Erreur d'entrée invalide d'un propagateur (message technique, clé i18n `sim-invalid`).
pub(crate) fn invalid(what: impl Into<String>) -> WorldError {
    WorldError::Sim(SimError::Invalid(what.into()))
}

/// Un état dont une composante n'est pas finie est refusé à la frontière du propagateur.
pub(crate) fn check_finite_state(s: &StateVector) -> Result<(), WorldError> {
    let finite = s
        .position_m
        .iter()
        .chain(s.velocity_m_per_s.iter())
        .all(|c| c.is_finite());
    if finite {
        Ok(())
    } else {
        Err(invalid("état non fini"))
    }
}

/// Avancer : l'instant cible est fini et n'est pas antérieur à l'instant courant (le retour en arrière passe par
/// `restore`, jamais par `advance_to`).
pub(crate) fn check_advance(current_tdb_s: f64, target_tdb_s: f64) -> Result<(), WorldError> {
    if target_tdb_s.is_finite() && target_tdb_s >= current_tdb_s {
        Ok(())
    } else {
        Err(WorldError::OutOfRange(target_tdb_s))
    }
}

/// Accumulation d'octets dans un hachage : toujours little-endian, ordre fixe (D7).
pub(crate) fn hash_f64(h: &mut sha2::Sha256, v: f64) {
    h.update(v.to_bits().to_le_bytes());
}

pub(crate) fn hash_u64(h: &mut sha2::Sha256, v: u64) {
    h.update(v.to_le_bytes());
}

pub(crate) fn hash_state(h: &mut sha2::Sha256, s: &StateVector) {
    for v in s.position_m.iter().chain(s.velocity_m_per_s.iter()) {
        hash_f64(h, *v);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn advance_target_must_be_finite_and_not_in_the_past() {
        assert!(check_advance(1.0, 1.0).is_ok());
        assert!(check_advance(1.0, 2.0).is_ok());
        assert!(matches!(
            check_advance(1.0, 0.5),
            Err(WorldError::OutOfRange(_))
        ));
        assert!(matches!(
            check_advance(1.0, f64::NAN),
            Err(WorldError::OutOfRange(_))
        ));
        assert!(matches!(
            check_advance(1.0, f64::INFINITY),
            Err(WorldError::OutOfRange(_))
        ));
    }

    #[test]
    fn non_finite_states_are_refused() {
        let ok = StateVector {
            position_m: [1.0; 3],
            velocity_m_per_s: [0.0; 3],
        };
        assert!(check_finite_state(&ok).is_ok());
        let bad = StateVector {
            velocity_m_per_s: [0.0, f64::NAN, 0.0],
            ..ok
        };
        assert!(check_finite_state(&bad).is_err());
    }
}
