//! Atmosphère (lot G3, Hillaire 2020) : passes `atmosphere_lut` et `atmosphere`, construites par
//! `crate::planet::create_g3_passes`. Seuls les fichiers de ce sous-dossier changent ; `lib.rs` est gelé.
//!
//! - `params` : paramètres physiques de la Terre (publication et code de référence, MIT) ;
//! - `luts` : textures et LUT statiques (transmittance, diffusion multiple, éclairement du ciel) ;
//! - `lut_pass` : LUT dépendant de la caméra (sky-view, perspective aérienne), recalculées à chaque frame ;
//! - `composite` : composition sur la cible HDR (scène * T + L) ;
//! - `frame` : tampon de frame (caméra, Soleil) partagé avec les planètes.

pub mod composite;
pub mod frame;
pub mod lut_pass;
pub mod luts;
pub mod params;
pub mod shaders;

use std::sync::Arc;

use crate::device::GpuContext;
use crate::pass::{PassResult, TargetFormats, with_validation_scope};
use params::{AtmosphereParams, EARTH_RADIUS_KM};

/// Nom de l'emplacement dans le graphe de frame (rendu de l'atmosphère).
pub const PASS_NAME: &str = "atmosphere";
/// Nom de l'emplacement des LUT.
pub const LUT_PASS_NAME: &str = "atmosphere_lut";

/// Passes d'atmosphère et ressources qu'elles partagent avec les planètes.
pub struct AtmospherePasses {
    pub resources: Arc<luts::AtmosphereResources>,
    pub lut: lut_pass::AtmosphereLutPass,
    pub composite: composite::AtmospherePass,
}

/// Construit les passes d'atmosphère (calcule les LUT statiques).
pub fn create_passes(gpu: &GpuContext, formats: &TargetFormats) -> PassResult<AtmospherePasses> {
    with_validation_scope(&gpu.device, || {
        let params = AtmosphereParams::earth(EARTH_RADIUS_KM);
        let resources = Arc::new(luts::AtmosphereResources::new(
            &gpu.device,
            &gpu.queue,
            params,
        ));
        AtmospherePasses {
            lut: lut_pass::AtmosphereLutPass::new(&gpu.device, Arc::clone(&resources)),
            composite: composite::AtmospherePass::new(
                &gpu.device,
                Arc::clone(&resources),
                formats,
            ),
            resources,
        }
    })
}

#[cfg(test)]
mod tests {
    /// Test vide : le module est déclaré et compile (squelette L0).
    #[test]
    fn module_is_declared() {}
}
