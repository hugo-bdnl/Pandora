//! Passe `planets` (lot G3). Seuls les fichiers de ce sous-dossier changent ; `lib.rs` est gelé.
//!
//! Contrat (figé en G1) : `create` retourne une `RenderPass` (voir `crate::pass`). Remplacer le corps de `create`
//! par la passe réelle ; les sous-modules se déclarent ici.

use crate::device::GpuContext;
use crate::pass::{NoopPass, RenderPass, TargetFormats};

/// Nom de l'emplacement dans le graphe de frame.
pub const PASS_NAME: &str = "planets";

/// Construit la passe de l'emplacement `planets`.
pub fn create(_gpu: &GpuContext, _formats: &TargetFormats) -> Box<dyn RenderPass> {
    Box::new(NoopPass::new(PASS_NAME))
}

#[cfg(test)]
mod tests {
    /// Test vide : le module est déclaré et compile (squelette L0).
    #[test]
    fn module_is_declared() {}
}
