//! Région figée : états figés (lot P7, ADR-0013). Le temps n'a aucun effet : chaque objet garde l'état qu'il avait
//! à la construction (position **et** vecteur d'état tel quel, pour qu'un retour vers un niveau dynamique reparte
//! de l'état exact : saut nul). Aucun contact, aucune évolution.

use pandora_events::Change;
use pandora_model::{Fidelity, ModelId, StateVector};
use pandora_sim::Contact;
use std::any::Any;

use super::{
    PropagatorSnapshot, RebuildContext, RegionPropagator, check_advance, check_finite_state,
    hash_f64, hash_state, hash_u64, invalid,
};
use crate::error::WorldError;

/// Identifiant de modèle publié dans `SelectedState::model`.
pub const MODEL_ID: &str = "frozen-state";

#[derive(Debug, Clone, PartialEq)]
pub struct FrozenRegion {
    time_tdb_s: f64,
    states: Vec<StateVector>,
    /// Instant avant lequel la région ne sait rien rendre (voir `AnalyticRegion`). Hors du hachage D7.
    readable_from_tdb_s: Option<f64>,
}

impl FrozenRegion {
    /// États locaux dans l'ordre des indices locaux ; erreur si l'instant ou un état n'est pas fini.
    pub fn new(t0_tdb_s: f64, states: Vec<StateVector>) -> Result<Self, WorldError> {
        if !t0_tdb_s.is_finite() {
            return Err(WorldError::OutOfRange(t0_tdb_s));
        }
        states.iter().try_for_each(check_finite_state)?;
        Ok(Self {
            time_tdb_s: t0_tdb_s,
            states,
            readable_from_tdb_s: None,
        })
    }

    /// La région née d'un changement de niveau à `t_e` n'est lisible qu'à partir de `t_e` (`earliest_readable_tdb_s`).
    #[must_use]
    pub fn readable_from(mut self, t_tdb_s: f64) -> Self {
        self.readable_from_tdb_s = Some(t_tdb_s);
        self
    }

    fn slot(&self, local: usize) -> Result<&StateVector, WorldError> {
        self.states
            .get(local)
            .ok_or_else(|| invalid(format!("région figée : indice local {local} absent")))
    }

    fn require_local(local: Option<usize>) -> Result<usize, WorldError> {
        local.ok_or_else(|| invalid("région figée : indice local requis"))
    }
}

#[derive(Debug, Clone)]
struct FrozenSnapshot(FrozenRegion);

impl PropagatorSnapshot for FrozenSnapshot {
    fn fidelity(&self) -> Option<Fidelity> {
        Some(Fidelity::Frozen)
    }

    fn instantiate(&self, _ctx: &RebuildContext) -> Result<Box<dyn RegionPropagator>, WorldError> {
        Ok(Box::new(self.0.clone()))
    }

    fn bytes(&self) -> usize {
        std::mem::size_of::<f64>() + self.0.states.len() * std::mem::size_of::<StateVector>()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

impl RegionPropagator for FrozenRegion {
    fn fidelity(&self) -> Fidelity {
        Fidelity::Frozen
    }

    fn model(&self) -> ModelId {
        ModelId(MODEL_ID.to_owned())
    }

    fn time_tdb_s(&self) -> f64 {
        self.time_tdb_s
    }

    fn advance_to(&mut self, t_tdb_s: f64) -> Result<Vec<pandora_sim::Contact>, WorldError> {
        check_advance(self.time_tdb_s, t_tdb_s)?;
        self.time_tdb_s = t_tdb_s;
        Ok(Vec::<Contact>::new())
    }

    fn state(&self, local: usize, t_tdb_s: f64) -> Result<StateVector, WorldError> {
        // Région née d'un changement de niveau : pas de lecture avant `t_e` (comme l'anneau d'une région N-corps).
        if !t_tdb_s.is_finite() || self.readable_from_tdb_s.is_some_and(|from| t_tdb_s < from) {
            return Err(WorldError::OutOfRange(t_tdb_s));
        }
        self.slot(local).copied()
    }

    /// `SetState` remplace l'état figé ; `AddObject` (avec état) ajoute un emplacement en fin de liste ;
    /// `RemoveObject` retire l'emplacement et décale les suivants (comme `Vec::remove`) ; les autres changements
    /// (`SetProperty`, `SetFidelity`) n'agissent pas sur un état figé (le monde gère le niveau).
    fn apply(&mut self, change: &Change, local: Option<usize>) -> Result<(), WorldError> {
        match change {
            Change::SetState { state, .. } => {
                check_finite_state(state)?;
                let i = Self::require_local(local)?;
                self.slot(i)?;
                self.states[i] = *state;
            }
            Change::AddObject {
                state: Some(state), ..
            } => {
                check_finite_state(state)?;
                self.states.push(*state);
            }
            Change::AddObject { state: None, .. } => {
                return Err(invalid(
                    "région figée : un objet ajouté doit porter un état",
                ));
            }
            Change::RemoveObject { .. } => {
                let i = Self::require_local(local)?;
                self.slot(i)?;
                self.states.remove(i);
            }
            Change::SetProperty { .. } | Change::SetFidelity { .. } => {}
        }
        Ok(())
    }

    fn earliest_readable_tdb_s(&self) -> Option<f64> {
        self.readable_from_tdb_s
    }

    fn exact_states_at(&mut self, t_e_tdb_s: f64) -> Result<Vec<StateVector>, WorldError> {
        (0..self.states.len())
            .map(|local| self.state(local, t_e_tdb_s))
            .collect()
    }

    fn snapshot(&self) -> Box<dyn PropagatorSnapshot> {
        Box::new(FrozenSnapshot(self.clone()))
    }

    fn can_restore(&self, s: &dyn PropagatorSnapshot) -> Result<(), WorldError> {
        s.as_any()
            .downcast_ref::<FrozenSnapshot>()
            .map(|_| ())
            .ok_or_else(|| invalid("snapshot d'un autre propagateur que la région figée"))
    }

    fn restore(&mut self, s: &dyn PropagatorSnapshot) -> Result<(), WorldError> {
        let snapshot = s
            .as_any()
            .downcast_ref::<FrozenSnapshot>()
            .ok_or_else(|| invalid("snapshot d'un autre propagateur que la région figée"))?;
        *self = snapshot.0.clone();
        Ok(())
    }

    fn hash_into(&self, h: &mut sha2::Sha256) {
        sha2::Digest::update(h, b"pandora-frozen/1");
        hash_f64(h, self.time_tdb_s);
        hash_u64(h, self.states.len() as u64);
        for s in &self.states {
            hash_state(h, s);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(x: f64) -> StateVector {
        StateVector {
            position_m: [x, 0.0, 0.0],
            velocity_m_per_s: [0.0, 1.0, 0.0],
        }
    }

    #[test]
    fn time_has_no_effect_on_states() {
        let mut r = FrozenRegion::new(0.0, vec![state(1.0), state(2.0)]).unwrap();
        r.advance_to(1.0e9).unwrap();
        assert_eq!(r.state(1, 5.0e9).unwrap(), state(2.0));
        assert_eq!(r.time_tdb_s(), 1.0e9);
        assert_eq!(r.fidelity(), Fidelity::Frozen);
    }

    #[test]
    fn snapshot_restores_states_and_time() {
        let mut r = FrozenRegion::new(0.0, vec![state(1.0)]).unwrap();
        let snap = r.snapshot();
        r.advance_to(10.0).unwrap();
        r.apply(
            &Change::SetState {
                id: pandora_model::ObjectId(1),
                state: state(9.0),
            },
            Some(0),
        )
        .unwrap();
        r.restore(snap.as_ref()).unwrap();
        assert_eq!(r, FrozenRegion::new(0.0, vec![state(1.0)]).unwrap());
    }
}
