//! Scénario `drawcalls` (lot G5) : fabrique appelée par `scenario/mod.rs` (jamais à modifier). Remplacer le corps de
//! `create` par le scénario réel.

use pandora_render::device::GpuContext;

use super::Scenario;
use crate::cli::Options;

/// Construit le scénario `drawcalls` (pour l'instant : fenêtre vide mesurée).
pub fn create(
    _options: &Options,
    _gpu: &GpuContext,
    _size: [u32; 2],
) -> Result<Box<dyn Scenario>, String> {
    Ok(Box::new(super::Empty))
}

#[cfg(test)]
mod tests {
    /// Test vide : le module est déclaré et compile (squelette L0).
    #[test]
    fn module_is_declared() {}
}
