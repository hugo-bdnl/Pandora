//! Interface commune des intégrateurs (ENF-10, CA-28), lot P1.

use crate::forces::ForceModel;
use crate::ias15::StepResult;
use crate::state::{SimError, State};
use crate::step_polynomial::StepPolynomial;

/// Interface commune ENF-10 / CA-28.
pub trait Integrator: Send {
    /// État interne complet (t, x, v et résidus, b, e, dt, compteurs, premier pas).
    type Snapshot: Clone + Send + 'static;
    fn reset(&mut self, initial: &State, forces: ForceModel) -> Result<(), SimError>;
    /// Ne dépasse jamais `t_tdb_s` (EF-14).
    fn step_toward(&mut self, t_tdb_s: f64) -> Result<StepResult, SimError>;
    fn time_tdb_s(&self) -> f64;
    fn state(&self) -> State;
    /// Sortie dense du dernier pas (ADR-0009).
    fn step_polynomial(&self) -> &StepPolynomial;
    /// État de reprise au DÉBUT du pas courant (ADR-0009 règle 7).
    fn snapshot(&self) -> Self::Snapshot;
    fn restore(&mut self, s: &Self::Snapshot);
}

/// Paramètres de pas EN VIGUEUR (modele-dynamique.md § Snapshots et reprise) : champs obligatoires, sans `Option`
/// ni `Default` utilisé à la restauration ; un snapshot sans eux ne peut pas exister (refus par le type).
#[derive(Debug, Clone, PartialEq)]
pub struct StepParams {
    pub dt_max_massive_s: f64,
    pub dt_max_test_mass_s: f64,
    pub epsilon: f64,
    pub safety_factor: f64,
    pub corrector_threshold: f64,
    pub corrector_max_iterations: u32,
    pub level_max: u32,
    pub limiter_eta: f64,
    /// `t_g` : origine de la grille.
    pub grid_origin_tdb_s: f64,
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
