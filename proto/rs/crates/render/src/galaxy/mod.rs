//! Passe `galaxy` (lot G4). Seuls les fichiers de ce sous-dossier changent ; `lib.rs` est gelé.
//!
//! Contrat (figé en G1) : `create` retourne une `RenderPass` (voir `crate::pass`) ou une erreur (asset manquant) ;
//! jamais de panique. Remplacer le corps de `create` ; les sous-modules se déclarent ici.

use crate::device::GpuContext;
use crate::pass::{NoopPass, PassResult, RenderPass, TargetFormats};

/// Nom de l'emplacement dans le graphe de frame.
pub const PASS_NAME: &str = "galaxy";

/// Construit la passe de l'emplacement `galaxy`.
pub fn create(_gpu: &GpuContext, _formats: &TargetFormats) -> PassResult<Box<dyn RenderPass>> {
    Ok(Box::new(NoopPass::new(PASS_NAME)))
}

#[cfg(test)]
mod tests {
    /// Test vide : le module est déclaré et compile (squelette L0).
    #[test]
    fn module_is_declared() {}
}
