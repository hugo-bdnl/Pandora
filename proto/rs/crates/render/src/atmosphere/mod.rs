//! Passes `atmosphere_lut` et `atmosphere` (lot G3, Hillaire 2020). Seuls les fichiers de ce sous-dossier changent ;
//! `lib.rs` est gelé.
//!
//! Contrat (figé en G1) : `create_passes` retourne les deux passes ensemble (LUT puis rendu) afin qu'elles
//! partagent leurs textures (`Arc`) sans état global.

use crate::device::GpuContext;
use crate::pass::{NoopPass, RenderPass, TargetFormats};

/// Nom de l'emplacement dans le graphe de frame (rendu de l'atmosphère).
pub const PASS_NAME: &str = "atmosphere";
/// Nom de l'emplacement des LUT.
pub const LUT_PASS_NAME: &str = "atmosphere_lut";

/// Construit (passe des LUT, passe de rendu).
pub fn create_passes(
    _gpu: &GpuContext,
    _formats: &TargetFormats,
) -> (Box<dyn RenderPass>, Box<dyn RenderPass>) {
    (
        Box::new(NoopPass::new(LUT_PASS_NAME)),
        Box::new(NoopPass::new(PASS_NAME)),
    )
}

#[cfg(test)]
mod tests {
    /// Test vide : le module est déclaré et compile (squelette L0).
    #[test]
    fn module_is_declared() {}
}
