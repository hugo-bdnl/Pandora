//! Passes du lot G3 : `atmosphere_lut`, `planets`, `atmosphere` et `tonemap`. Seuls les fichiers de `planet/`,
//! `atmosphere/` et `tonemap/` changent ; `lib.rs` et le graphe sont gelés.
//!
//! Contrat (figé en G1) : `create_g3_passes` construit les quatre passes ENSEMBLE, ce qui permet de partager
//! (`Arc`) les LUT d'atmosphère entre `atmosphere_lut`, `planets` et `atmosphere`, sans état global. Une erreur
//! (asset manquant, shader invalide) est retournée, jamais une panique. Pour les assets, voir `crate::assets`.
//! Tant que `tonemap` est une `NoopPass`, le graphe affiche la cible HDR par une copie de secours.

use crate::device::GpuContext;
use crate::pass::{G3Passes, NoopPass, PassResult, TargetFormats};

/// Nom de l'emplacement dans le graphe de frame.
pub const PASS_NAME: &str = "planets";

/// Construit les passes G3.
pub fn create_g3_passes(_gpu: &GpuContext, _formats: &TargetFormats) -> PassResult<G3Passes> {
    Ok(G3Passes {
        atmosphere_lut: Box::new(NoopPass::new(crate::atmosphere::LUT_PASS_NAME)),
        planets: Box::new(NoopPass::new(PASS_NAME)),
        atmosphere: Box::new(NoopPass::new(crate::atmosphere::PASS_NAME)),
        tonemap: Box::new(NoopPass::new(crate::tonemap::PASS_NAME)),
    })
}

#[cfg(test)]
mod tests {
    /// Test vide : le module est déclaré et compile (squelette L0).
    #[test]
    fn module_is_declared() {}
}
