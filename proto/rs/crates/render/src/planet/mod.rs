//! Passes du lot G3 : `atmosphere_lut`, `planets`, `atmosphere` et `tonemap`. Seuls les fichiers de `planet/`,
//! `atmosphere/` et `tonemap/` changent ; `lib.rs` et le graphe sont gelés.
//!
//! Contrat (figé en G1) : `create_g3_passes` construit les quatre passes ENSEMBLE, ce qui permet de partager
//! (`Arc`) les LUT d'atmosphère entre `atmosphere_lut`, `planets` et `atmosphere`, sans état global. Une erreur
//! (asset manquant, shader invalide) est retournée, jamais une panique. Pour les assets, voir `crate::assets`.

pub mod bodies;
pub mod pass;
pub mod textures;

use crate::assets::shared_assets_dir;
use crate::device::GpuContext;
use crate::pass::{G3Passes, PassError, PassResult, TargetFormats, with_validation_scope};
use bodies::{MOON_BOND_ALBEDO, TextureNorms};
use pass::{BodyTextures, PlanetsPass};
use textures::{ColorSpace, DecodedImage, MipGenerator, decode_all, upload};

/// Nom de l'emplacement dans le graphe de frame.
pub const PASS_NAME: &str = "planets";

const TEXTURE_FILES: [&str; 6] = [
    "earth_day_4k.png",
    "earth_night_4k.png",
    "earth_normal_2k.png",
    "earth_specular_2k.png",
    "moon_4k.png",
    "sun_2k.png",
];

fn load_textures(gpu: &GpuContext) -> PassResult<(BodyTextures, TextureNorms)> {
    let dir = shared_assets_dir().map_err(PassError)?.join("textures");
    let paths: Vec<_> = TEXTURE_FILES.iter().map(|f| dir.join(f)).collect();
    let images = decode_all(&paths)?;
    let mips = MipGenerator::new(&gpu.device);
    let mut encoder = gpu
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("planet_textures"),
        });
    let mut send = |image: &DecodedImage, name: &str, space: ColorSpace, expected: [u32; 2]| {
        if [image.width, image.height] != expected {
            return Err(PassError(format!(
                "texture {name} : {}x{} au lieu de {}x{}",
                image.width, image.height, expected[0], expected[1]
            )));
        }
        Ok(upload(gpu, &mips, &mut encoder, name, image, space))
    };
    let textures = BodyTextures {
        earth_day: send(&images[0], "earth_day", ColorSpace::Srgb, [4096, 2048])?,
        earth_night: send(&images[1], "earth_night", ColorSpace::Srgb, [4096, 2048])?,
        earth_normal: send(&images[2], "earth_normal", ColorSpace::Data, [2048, 1024])?,
        earth_specular: send(&images[3], "earth_specular", ColorSpace::Data, [2048, 1024])?,
        moon: send(&images[4], "moon", ColorSpace::Srgb, [4096, 2048])?,
        sun: send(&images[5], "sun", ColorSpace::Srgb, [2048, 1024])?,
    };
    gpu.queue.submit([encoder.finish()]);
    let norms = TextureNorms {
        moon: MOON_BOND_ALBEDO / textures.moon.mean_luminance,
        sun: 1.0 / textures.sun.mean_luminance,
    };
    Ok((textures, norms))
}

/// Construit les passes G3.
pub fn create_g3_passes(gpu: &GpuContext, formats: &TargetFormats) -> PassResult<G3Passes> {
    let atmosphere = crate::atmosphere::create_passes(gpu, formats)?;
    let (textures, norms) = with_validation_scope(&gpu.device, || load_textures(gpu))??;
    let resources = atmosphere.resources.clone();
    let planets = with_validation_scope(&gpu.device, || {
        PlanetsPass::new(gpu, resources, textures, norms, formats)
    })?;
    let tonemap = crate::tonemap::create(gpu, formats)?;
    Ok(G3Passes {
        atmosphere_lut: Box::new(atmosphere.lut),
        planets: Box::new(planets),
        atmosphere: Box::new(atmosphere.composite),
        tonemap: Box::new(tonemap),
    })
}

#[cfg(test)]
mod tests {
    /// Test vide : le module est déclaré et compile (squelette L0).
    #[test]
    fn module_is_declared() {}
}
