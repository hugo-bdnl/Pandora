//! `sim::runner` : fil physique, polynômes des pas acceptés, bornage d'horloge (spec F10). Squelette L0.

use crate::ias15::Ias15Config;
use crate::scene::Scene;

/// Résultat d'un échantillonnage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sample {
    /// Vrai si l'instant demandé a été borné à la production disponible.
    pub clamped: bool,
}

/// Statistiques du fil physique.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RunnerStats {
    pub t_sim: f64,
    pub steps: u64,
    pub clamp_count: u64,
    pub busy_ratio: f64,
}

/// Poignée du fil physique.
#[derive(Debug)]
pub struct Handle {}

/// Démarre le fil physique. À implémenter en P3.
pub fn start(_scene: Scene, _config: Ias15Config, _warp_years_per_s: f64) -> Handle {
    todo!("P3")
}

impl Handle {
    pub fn sample_into(&self, _t_tdb_s: f64, _positions_out: &mut [[f64; 3]]) -> Sample {
        todo!("P3")
    }

    pub fn stats(&self) -> RunnerStats {
        todo!("P3")
    }

    pub fn stop(self) {
        todo!("P3")
    }
}

#[cfg(test)]
mod tests {
    /// Test vide : le module est déclaré et compile (squelette L0).
    #[test]
    fn module_is_declared() {}
}
