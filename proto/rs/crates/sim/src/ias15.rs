//! Port de `ias15.ts` : intégrateur Gauss-Radau, `Ias15` (spec § 4.1). Squelette L0.

use crate::scene::State;

/// Noyau de force.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForceKernel {
    /// Paires i < j, ordre du TS.
    Pairwise,
    /// Somme par corps cible sur j croissant, parallélisable.
    PerTarget,
}

/// Configuration de l'intégrateur.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ias15Config {
    pub eps: f64,
    pub pn: bool,
    pub kernel: ForceKernel,
    pub threads: usize,
}

/// Copie complète de l'état de l'intégrateur (`snapshot` / `restore`).
#[derive(Debug, Clone)]
pub struct Snapshot {}

/// Intégrateur IAS15.
#[derive(Debug)]
pub struct Ias15 {}

impl Ias15 {
    pub fn new(_config: Ias15Config) -> Self {
        todo!("P2")
    }

    pub fn reset(&mut self, _initial: &State) {
        todo!("P2")
    }

    pub fn step(&mut self) {
        todo!("P2")
    }

    pub fn step_to(&mut self, _t_tdb_s: f64) {
        todo!("P2")
    }

    pub fn state(&self) -> State {
        todo!("P2")
    }

    pub fn snapshot(&self) -> Snapshot {
        todo!("P2")
    }

    pub fn restore(&mut self, _snapshot: &Snapshot) {
        todo!("P2")
    }

    /// Sortie dense au temps `t` : positions et vitesses par corps.
    pub fn dense_output_into(&self, _t_tdb_s: f64, _pos: &mut [[f64; 3]], _vel: &mut [[f64; 3]]) {
        todo!("P2")
    }
}

#[cfg(test)]
mod tests {
    /// Test vide : le module est déclaré et compile (squelette L0).
    #[test]
    fn module_is_declared() {}
}
