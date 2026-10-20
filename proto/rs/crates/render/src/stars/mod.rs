//! Passe `stars` (lot G4) : champ d'étoiles du catalogue HYG (F7), ~9·10^4 sprites aux positions 3D réelles
//! (parsec vers mètres, placées dans le repère universel : cellule entière + décalage), flux ∝ 10^(-0,4 m) avec un
//! gain d'exposition documenté (`flux`), couleur depuis B-V (`color`). Dessinée dans la cible HDR après
//! l'atmosphère, à la profondeur infinie : le test de profondeur en lecture seule masque les étoiles derrière les
//! planètes, le Soleil et les objets de test. Le rendu lit l'état, il ne le modifie pas.
//!
//! Seuls les fichiers de ce sous-dossier changent ; `lib.rs` est gelé.

pub mod catalog;
pub mod color;
pub mod flux;
pub mod sprites;

use pandora_coords::UniversePos;

use crate::device::GpuContext;
use crate::pass::{FrameInputs, PassError, PassResult, RenderPass, TargetFormats};
use catalog::CatalogStar;
use sprites::{LayerDesc, Psf, SpriteInstance, SpriteLayer, SpritePass, SpritePolicy};

/// Nom de l'emplacement dans le graphe de frame.
pub const PASS_NAME: &str = "stars";

/// Profil des étoiles : Moffat alpha = 1,2 px (largeur à mi-hauteur 1,36 px), beta = 2,5 ; le quad grandit avec le
/// flux jusqu'à 12 px (halo des plus brillantes : sous le niveau 8 bits au-delà de ~10 px) ; coupe à 8e-4 de luminance HDR (sous le niveau 8 bits 1/255).
const STAR_PSF: Psf = Psf {
    alpha_px: 1.2,
    beta: 2.5,
    min_radius_px: 2.5,
    max_radius_px: 12.0,
    cutoff: 8.0e-4,
};

/// Instances des étoiles : position universelle, flux de magnitude, chrominance de B-V.
pub fn star_instances(stars: &[CatalogStar]) -> PassResult<Vec<SpriteInstance>> {
    stars
        .iter()
        .map(|star| {
            let position = UniversePos::try_from_meters(star.position_m)
                .map_err(|e| PassError(format!("étoile {} : {e}", star.id)))?;
            SpriteInstance::new(
                position,
                flux::star_flux(f64::from(star.mag)),
                color::star_rgb(f64::from(star.bv)),
            )
        })
        .collect()
}

/// Politique de la frame (tous les sprites, jamais de niveau de détail), facteur de flux = fondu de sortie avec la distance à l'origine (`flux::star_field_visibility`) et voile
/// du ciel de jour de la Terre (Soleil au-dessus de l'horizon local et caméra dans l'atmosphère). Le voile vaut 1 sans
/// Terre ou sans Soleil dans la scène.
fn policy(frame: &FrameInputs<'_>, _size: [u32; 2]) -> SpritePolicy {
    let from_origin = UniversePos::sub(frame.camera.position, UniversePos::ORIGIN).length();
    SpritePolicy::full((flux::star_field_visibility(from_origin) * sky_veil(frame)) as f32)
}

fn sky_veil(frame: &FrameInputs<'_>) -> f64 {
    let find = |id: &str| frame.bodies.iter().find(|b| b.id == id);
    let (Some(earth), Some(sun)) = (find("earth"), find("sun")) else {
        return 1.0;
    };
    let camera = frame.camera.position;
    let from_earth = UniversePos::sub(camera, earth.position);
    let distance = from_earth.length();
    let altitude = distance - earth.radius_m;
    let to_sun = UniversePos::sub(sun.position, camera);
    if distance == 0.0 || to_sun.length() == 0.0 || altitude > 1.0e6 {
        return 1.0;
    }
    let sin_elevation = (from_earth / distance).dot(to_sun.normalize());
    flux::sky_visibility(sin_elevation.clamp(-1.0, 1.0).asin(), altitude)
}

/// Construit la passe de l'emplacement `stars`.
pub fn create(gpu: &GpuContext, formats: &TargetFormats) -> PassResult<Box<dyn RenderPass>> {
    let path = catalog::default_path().map_err(PassError)?;
    let stars = catalog::load(&path).map_err(PassError)?;
    let instances = star_instances(&stars)?;
    let layer = SpriteLayer::new(
        gpu,
        formats,
        &LayerDesc {
            label: PASS_NAME,
            instances: &instances,
            psf: STAR_PSF,
            inverse_square: true,
            lod_levels: 1,
        },
    )?;
    Ok(Box::new(SpritePass::new(PASS_NAME, layer, policy)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::DVec3;

    #[test]
    fn module_is_declared() {}

    #[test]
    fn instances_carry_flux_color_and_position_of_the_catalogue() {
        let stars = catalog::parse(
            "id,x_pc,y_pc,z_pc,mag,ci,proper\n1,10.0,0.0,0.0,0.0,0.65,\n2,0.0,10.0,0.0,5.0,1.5,\n",
        )
        .expect("catalogue");
        let instances = star_instances(&stars).expect("instances");
        assert_eq!(instances.len(), 2);
        // 5 magnitudes de moins : 100 fois moins de flux.
        let lum = |i: &SpriteInstance| {
            let c = [0, 1, 2].map(|k| f32::from(i.color[k]) / 255.0);
            i.flux * color::luminance(c)
        };
        let ratio = lum(&instances[0]) / lum(&instances[1]);
        assert!((ratio - 100.0).abs() < 0.3, "{ratio}");
        // La deuxième étoile (B-V 1,5) est plus rouge que bleue.
        assert!(instances[1].color[0] > instances[1].color[2]);
        // 10 pc sur x : 3,0857e17 m, soit ~280 600 cellules.
        let x =
            instances[0].cell[0] as f64 * 1_099_511_627_776.0 + f64::from(instances[0].offset_m[0]);
        assert!((x - 10.0 * catalog::PARSEC_M).abs() < 40_000.0, "{x}");
    }

    #[test]
    fn every_catalogue_star_fits_the_instance_range() {
        let path = catalog::default_path().expect("assets");
        let stars = catalog::load(&path).expect("hyg");
        let instances = star_instances(&stars).expect("instances");
        assert_eq!(instances.len(), stars.len());
        assert!(instances.iter().all(|i| i.flux > 0.0));
        // Sirius (id 32263) : environ 2,64 pc.
        let sirius = stars.iter().position(|s| s.id == 32263).expect("Sirius");
        let d = DVec3::from_array(
            instances[sirius]
                .cell
                .map(|c| f64::from(c) * 1_099_511_627_776.0),
        ) + DVec3::from_array(instances[sirius].offset_m.map(f64::from));
        assert!((d.length() / catalog::PARSEC_M - 2.637).abs() < 0.01);
    }
}
