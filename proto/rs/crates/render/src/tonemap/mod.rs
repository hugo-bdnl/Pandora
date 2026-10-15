//! Passe `tonemap` (lot G3) : HDR RGBA16F vers la swapchain (format non sRGB : appliquer l'OETF sRGB), ACES.
//! Seuls les fichiers de ce sous-dossier changent ; `lib.rs` est gelé.
//!
//! Contrat (figé en G1) : `create` retourne une `RenderPass` (voir `crate::pass`) ; entrée `targets.hdr_view`,
//! sortie `targets.swapchain_view`.

use crate::device::GpuContext;
use crate::pass::{NoopPass, RenderPass, TargetFormats};

/// Nom de l'emplacement dans le graphe de frame.
pub const PASS_NAME: &str = "tonemap";

/// Construit la passe de l'emplacement `tonemap`.
pub fn create(_gpu: &GpuContext, _formats: &TargetFormats) -> Box<dyn RenderPass> {
    Box::new(NoopPass::new(PASS_NAME))
}

#[cfg(test)]
mod tests {
    /// Test vide : le module est déclaré et compile (squelette L0).
    #[test]
    fn module_is_declared() {}
}
