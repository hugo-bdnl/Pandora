//! Masses-tests en pas découplés (ADR-0009), dossier du lot P3.

pub mod blocks;
pub mod propagator;
pub mod ring;

pub use propagator::{TestMassConfig, TestMassPropagator, TestMassSet, TestMassSnapshot};

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
