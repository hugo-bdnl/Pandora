//! Passe `galaxy` (lot G4) : galaxie FACTICE de 10^6 points (1 000 régions x 1 000 objets) produits par le générateur
//! procédural du § 2.3 (`pandora_procgen::generate`). Non physique : aucune donnée réelle. Chaque objet (cellule
//! entière + décalage, F3) devient un sprite de flux réglé visuellement (`flux::GALAXY_POINT_FLUX`), de couleur
//! chaude vers bleutée selon `color_u`, fondu à zéro près du système solaire (`flux::galaxy_visibility`).
//! shortcut: flux par point constant, donc flux total indépendant de la distance (réglage d'affichage, voir `flux`).
//! Dessinée après `stars`, à la profondeur infinie.
//!
//! Seuls les fichiers de ce sous-dossier changent ; `lib.rs` est gelé.

use pandora_coords::UniversePos;
use pandora_procgen::{GalaxyObject, generate};

use crate::device::GpuContext;
use crate::pass::{FrameInputs, PassError, PassResult, RenderPass, TargetFormats};
use crate::stars::color::luminance;
use crate::stars::flux::{GALAXY_POINT_FLUX, galaxy_visibility};
use crate::stars::sprites::{
    LayerDesc, MAX_LOD_LEVEL, Psf, SpriteInstance, SpriteLayer, SpritePass, SpritePolicy,
};

/// Nom de l'emplacement dans le graphe de frame.
pub const PASS_NAME: &str = "galaxy";

/// Graine, version et dimensions de la galaxie (spec F8 : 1 000 régions x 1 000 objets).
pub const SEED: u64 = 42;
pub const VERSION: u32 = 0;
pub const REGIONS: u64 = 1000;
pub const PER_REGION: u64 = 1000;

/// Profil des points : petit Moffat (largeur à mi-hauteur ~0,9 px), quad de 1,2 px de rayon pour un point isolé, qui grandit avec le flux agrégé
/// des niveaux de détail (jusqu'à 24 px pour la galaxie entière à 10^26 m : profil décroissant sans bord franc) ; coupe très basse car le flux d'un point est faible et l'effet vient
/// de la somme de milliers de points.
const GALAXY_PSF: Psf = Psf {
    alpha_px: 0.8,
    beta: 2.5,
    min_radius_px: 1.2,
    max_radius_px: 24.0,
    cutoff: 1.0e-5,
};

/// Couleurs extrêmes (sRGB linéaire, luminance ~1) : étoiles chaudes (bulbe) et bleutées (bras).
const WARM_RGB: [f32; 3] = [1.30, 0.86, 0.50];
const BLUE_RGB: [f32; 3] = [0.62, 0.80, 1.20];

/// Instance d'un objet de la galaxie : flux de 0,25 à 1 fois `GALAXY_POINT_FLUX` selon `luminosity_rel`.
pub fn instance_of(object: &GalaxyObject) -> PassResult<SpriteInstance> {
    // La normalisation F3 (|décalage| <= 2^39) s'applique ici, à la conversion en `UniversePos` (spec § 4.4).
    let position = UniversePos {
        cell: object.cell,
        offset_m: object.offset_m,
    }
    .try_normalize()
    .map_err(|e| PassError(format!("galaxie : {e}")))?;
    let t = object.color_u as f32;
    let mixed: [f32; 3] = std::array::from_fn(|i| WARM_RGB[i] + (BLUE_RGB[i] - WARM_RGB[i]) * t);
    // Luminance 1 : le flux du sprite est un flux lumineux, la couleur ne change que la teinte.
    let rgb = mixed.map(|c| c / luminance(mixed));
    let flux = GALAXY_POINT_FLUX * (0.25 + 0.75 * object.luminosity_rel);
    SpriteInstance::new(position, flux, rgb)
}

/// Les `regions x per_region` instances, dans l'ordre canonique (région puis index).
pub fn galaxy_instances(
    seed: u64,
    regions: u64,
    per_region: u64,
    version: u32,
) -> PassResult<Vec<SpriteInstance>> {
    let mut instances = Vec::with_capacity((regions * per_region) as usize);
    for region in 0..regions {
        for index in 0..per_region {
            instances.push(instance_of(&generate(seed, region, index, version))?);
        }
    }
    Ok(instances)
}

/// Rayon de la galaxie (m) : demi-étendue des centres de région sur x et y (spec § 2.3).
const GALAXY_RADIUS_M: f64 = 5.0e20;
/// Rayon apparent (px) à partir duquel tous les points sont dessinés ; plus petit, la galaxie est sous-échantillonnée
/// en proportion de sa surface apparente (1 point sur `(RÉF / rayon)^2`, arrondi à la puissance de deux supérieure).
const FULL_DETAIL_RADIUS_PX: f64 = 400.0;

/// Niveau de détail pour un rayon apparent `radius_px` : 0 = tous les points, au plus `MAX_LOD_LEVEL`.
pub fn lod_level(radius_px: f64) -> u32 {
    if radius_px >= FULL_DETAIL_RADIUS_PX {
        return 0;
    }
    let ratio = (FULL_DETAIL_RADIUS_PX / radius_px.max(1.0e-12)).powi(2);
    (ratio.log2().ceil() as u32).min(MAX_LOD_LEVEL)
}

/// Rayon apparent (px) en dessous duquel la galaxie tient dans un pixel : le nombre de sprites est alors plafonné.
const POINT_LIKE_RADIUS_PX: f64 = 1.0;
/// Plafond de sprites quand la galaxie tient dans un pixel (leur position n'importe plus, seul le flux total compte).
// shortcut: un seul sprite (le premier, donc sa teinte) porte tout le flux ; une teinte moyenne serait plus fidèle.
const POINT_LIKE_SPRITES: u32 = 1;
/// Côté d'une région (m) : les objets d'une région sont uniformes dans un cube de demi-côté 1e18 m (spec § 2.3).
const REGION_SIDE_M: f64 = 2.0e18;
/// Sprites par pixel carré au-delà desquels en dessiner davantage n'ajoute rien de visible : ils s'empilent en additif
/// sur les mêmes pixels (coût de remplissage ∝ empilement, aspect inchangé).
const MAX_SPRITES_PER_PX2: f64 = 4.0;

/// Niveau de détail selon la densité de points par pixel d'une région vue sous `region_px` pixels de côté : on garde
/// un point sur `2^l`, flux conservé, tel que la densité dessinée reste sous `MAX_SPRITES_PER_PX2`.
pub fn density_level(region_px: f64) -> u32 {
    let density = PER_REGION as f64 / (region_px * region_px).max(1.0);
    if density <= MAX_SPRITES_PER_PX2 {
        return 0;
    }
    ((density / MAX_SPRITES_PER_PX2).log2().ceil() as u32).min(MAX_LOD_LEVEL)
}

/// Fondu d'entrée selon la distance de la caméra au centre de la galaxie (l'origine de l'univers), niveau de détail
/// (le plus fort de celui du rayon apparent de la galaxie et de celui de la densité d'une région), plafond de sprites
/// quand elle tient dans un pixel.
pub fn galaxy_policy(distance_m: f64, proj_y: f32, height_px: u32) -> SpritePolicy {
    // Angle d'un pixel au centre : 2 tan(fov / 2) / hauteur = 2 / (proj[1][1] hauteur).
    let pixel_angle = 2.0 / (f64::from(proj_y) * f64::from(height_px.max(1)));
    let distance = distance_m.max(1.0);
    let radius_px = GALAXY_RADIUS_M / distance / pixel_angle;
    let region_px = REGION_SIDE_M / distance / pixel_angle;
    SpritePolicy {
        visibility: galaxy_visibility(distance_m) as f32,
        level: lod_level(radius_px).max(density_level(region_px)),
        max_sprites: if radius_px < POINT_LIKE_RADIUS_PX {
            POINT_LIKE_SPRITES
        } else {
            u32::MAX
        },
    }
}

fn policy(frame: &FrameInputs<'_>, size: [u32; 2]) -> SpritePolicy {
    let distance = UniversePos::sub(frame.camera.position, UniversePos::ORIGIN).length();
    galaxy_policy(distance, frame.camera.proj.y_axis.y, size[1])
}

/// Construit la passe de l'emplacement `galaxy`.
pub fn create(gpu: &GpuContext, formats: &TargetFormats) -> PassResult<Box<dyn RenderPass>> {
    let instances = galaxy_instances(SEED, REGIONS, PER_REGION, VERSION)?;
    let layer = SpriteLayer::new(
        gpu,
        formats,
        &LayerDesc {
            label: PASS_NAME,
            instances: &instances,
            psf: GALAXY_PSF,
            inverse_square: false,
            lod_levels: MAX_LOD_LEVEL + 1,
        },
    )?;
    Ok(Box::new(SpritePass::new(PASS_NAME, layer, policy)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_is_declared() {}

    #[test]
    fn instances_follow_the_generator_in_canonical_order() {
        let instances = galaxy_instances(SEED, 3, 5, VERSION).expect("instances");
        assert_eq!(instances.len(), 15);
        let object = generate(SEED, 2, 4, VERSION);
        let last = instances[14];
        let normalized = UniversePos {
            cell: object.cell,
            offset_m: object.offset_m,
        }
        .normalize();
        assert_eq!(last.cell, normalized.cell.map(|c| c as i32));
        assert_eq!(last.offset_m, normalized.offset_m.map(|o| o as f32));
    }

    #[test]
    fn offsets_are_normalized_and_positions_stay_within_the_galaxy() {
        let instances = galaxy_instances(SEED, 20, 50, VERSION).expect("instances");
        let half = 2.0_f32.powi(39);
        for i in &instances {
            assert!(i.offset_m.iter().all(|o| o.abs() <= half), "{i:?}");
            let p = [0, 1, 2]
                .map(|a| f64::from(i.cell[a]) * 1_099_511_627_776.0 + f64::from(i.offset_m[a]));
            // Etendue : +-(5e20 + 1e18) en x et y, +-(2,5e19 + 1e18) en z.
            assert!(
                p[0].abs() < 5.1e20 && p[1].abs() < 5.1e20 && p[2].abs() < 2.7e19,
                "{p:?}"
            );
        }
    }

    #[test]
    fn detail_follows_the_apparent_radius() {
        assert_eq!(lod_level(1.0e4), 0);
        assert_eq!(lod_level(400.0), 0);
        assert_eq!(lod_level(399.0), 1);
        assert_eq!(lod_level(200.0), 2);
        assert_eq!(lod_level(100.0), 4);
        assert_eq!(lod_level(0.005), MAX_LOD_LEVEL);
        assert_eq!(lod_level(0.0), MAX_LOD_LEVEL);
        // Monotone : plus la galaxie est petite, moins de points.
        let mut last = 0;
        for r in (1..4000).rev() {
            let level = lod_level(f64::from(r) / 10.0);
            assert!(level >= last);
            last = level;
        }
    }

    #[test]
    fn a_pixel_sized_galaxy_is_capped_but_keeps_its_energy_scale() {
        // proj[1][1] = 1 / tan 30°, 1080 lignes : pixel de 1,07e-3 rad.
        let f = 1.0 / 30.0_f32.to_radians().tan();
        let near = galaxy_policy(1.0e21, f, 1080);
        assert_eq!(near.max_sprites, u32::MAX);
        assert!(near.visibility > 0.99);
        let far = galaxy_policy(1.0e26, f, 1080);
        assert_eq!(far.max_sprites, POINT_LIKE_SPRITES);
        assert_eq!(far.level, MAX_LOD_LEVEL);
        let inside = galaxy_policy(1.5e11, f, 1080);
        assert_eq!(inside.visibility, 0.0);
    }

    #[test]
    fn detail_follows_the_region_density() {
        // Région de 1,9 px (10^21 m) : ~280 points par pixel carré, donc le niveau maximal.
        assert_eq!(density_level(1.9), MAX_LOD_LEVEL);
        // Région de 40 px : 0,6 point par pixel carré, tous les points.
        assert_eq!(density_level(40.0), 0);
        assert_eq!(density_level(1.0e-3), MAX_LOD_LEVEL);
        let mut last = MAX_LOD_LEVEL;
        for r in 1..2000 {
            let level = density_level(f64::from(r) / 10.0);
            assert!(level <= last);
            last = level;
        }
        // Politique à 10^21 m (capture 5) : la densité impose le niveau 6, sans plafond de sprites.
        let f = 1.0 / 30.0_f32.to_radians().tan();
        let shot5 = galaxy_policy(1.0e21, f, 1080);
        assert_eq!(shot5.level, MAX_LOD_LEVEL);
        assert_eq!(shot5.max_sprites, u32::MAX);
        // Plus près, plus de détail.
        assert!(galaxy_policy(2.0e20, f, 1080).level < shot5.level);
    }

    #[test]
    fn galaxy_instances_carry_luminous_flux_whatever_the_color() {
        let objects = [generate(SEED, 0, 0, VERSION), generate(SEED, 7, 3, VERSION)];
        for object in &objects {
            let inst = instance_of(object).expect("instance");
            let decoded = [0, 1, 2].map(|i| f32::from(inst.color[i]) / 255.0);
            let expected = GALAXY_POINT_FLUX * (0.25 + 0.75 * object.luminosity_rel);
            let lum = f64::from(inst.flux * luminance(decoded));
            assert!((lum / expected - 1.0).abs() < 0.02, "{lum} {expected}");
        }
        for t in [0.0, 0.5, 1.0] {
            let object = GalaxyObject {
                color_u: t,
                luminosity_rel: 1.0,
                ..objects[0]
            };
            let inst = instance_of(&object).expect("instance");
            let decoded = [0, 1, 2].map(|i| f32::from(inst.color[i]) / 255.0);
            let lum = f64::from(inst.flux * luminance(decoded));
            assert!(
                (lum / GALAXY_POINT_FLUX - 1.0).abs() < 0.02,
                "t {t} : {lum}"
            );
        }
    }

    #[test]
    fn flux_and_color_stay_in_range() {
        let instances = galaxy_instances(SEED, 5, 100, VERSION).expect("instances");
        for i in &instances {
            let decoded = [0, 1, 2].map(|k| f32::from(i.color[k]) / 255.0);
            let lum = f64::from(i.flux * luminance(decoded));
            assert!(lum >= GALAXY_POINT_FLUX * 0.25 * 0.98);
            assert!(lum <= GALAXY_POINT_FLUX * 1.02);
        }
        // Les couleurs couvrent la plage chaud-froid.
        assert!(instances.iter().any(|i| i.color[0] > i.color[2]));
        assert!(instances.iter().any(|i| i.color[2] > i.color[0]));
    }

    #[test]
    fn the_full_galaxy_has_one_million_points_and_is_deterministic() {
        let a = galaxy_instances(SEED, REGIONS, PER_REGION, VERSION).expect("galaxie");
        assert_eq!(a.len(), 1_000_000);
        let b = galaxy_instances(SEED, 2, 2, VERSION).expect("petite galaxie");
        assert_eq!(a[0], b[0]);
        assert_eq!(
            a[PER_REGION as usize],
            galaxy_instances(SEED, 2, PER_REGION, VERSION).expect("g")[PER_REGION as usize]
        );
    }
}
