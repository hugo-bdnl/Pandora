//! Propagateurs de région par niveau de fidélité (ADR-0013).

pub mod analytic;
pub mod frozen;
pub mod nbody;

use pandora_events::Change;
use pandora_model::{Fidelity, ModelId, StateVector};
use pandora_sim::Contact;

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
    fn hash_into(&self, h: &mut sha2::Sha256);
}

pub trait PropagatorSnapshot: Send + Sync {
    fn bytes(&self) -> usize;
    fn as_any(&self) -> &dyn std::any::Any;
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
