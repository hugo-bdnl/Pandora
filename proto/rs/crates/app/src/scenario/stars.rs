//! Scénario `stars` (lot G4, spec § 4.3) : depuis le centre de la Terre, champ vertical de 60°, visée successive des
//! 20 étoiles les plus brillantes du sous-ensemble HYG (magnitude croissante, puis id croissant). Pour chaque étoile,
//! l'image tonemappée est capturée (`stars-NN-<id>.png`), le centroïde du sprite y est mesuré, et `stars.csv` reçoit
//! la position mesurée en pixels : `star_id,x_px,y_px,aim_x,aim_y,aim_z`.
//!
//! Conventions de `stars.csv` (pour le harnais) : repère de l'ICRF de la scène (axes du catalogue) ; image 1920x1080,
//! x vers la droite, y vers le bas, bord gauche/haut = 0, le centre du pixel (i, j) est (i + 0,5 ; j + 0,5) ; champ
//! vertical 60° ; `aim_*` = direction de visée unitaire (haut de référence : +Z) ; la direction catalogue d'une étoile
//! est la direction du centre de la Terre à sa position (UniversePos, mêmes coordonnées que le rendu).
//! La visée est la direction de l'étoile : elle apparaît au centre de l'image (960 ; 540), la mesure vient du rendu.
//!
//! Ce fichier fournit aussi les poses des captures 4 à 6 de `shots` (`far_shot_poses`), à brancher dans `shots.rs`.

use std::path::Path;

use glam::DVec3;
use pandora_coords::UniversePos;
use pandora_render::device::GpuContext;
use pandora_render::stars::catalog::{self, CatalogStar};

use super::shots::{ShotGeometry, ShotPose, schedule};
use super::{Scenario, ScenarioContext, ScenarioFrame, solar_bodies};
use crate::body_source::LinearSource;
use crate::camera::Camera;
use crate::cli::Options;

/// Nombre d'étoiles visées.
pub const STAR_COUNT: usize = 20;
/// Demi-largeur (px) de la fenêtre de recherche du sprite autour de la position attendue.
const SEARCH_RADIUS_PX: i64 = 6;
/// Rayon (px) d'intégration du centroïde autour du pixel le plus brillant.
const CENTROID_RADIUS_PX: i64 = 4;
/// Luminance minimale (0 à 1, sRGB 8 bits) du pixel le plus brillant pour accepter une détection.
const MIN_PEAK_LUMA: f64 = 0.06;
/// Seuil de bruit (tramage du tonemapping compris) retiré des poids du centroïde.
const NOISE_LUMA: f64 = 0.012;

/// Cible d'une visée : étoile, caméra et position attendue (calcul indépendant du rendu).
#[derive(Debug, Clone)]
pub struct StarTarget {
    pub star: CatalogStar,
    pub camera: Camera,
    /// Projection de la direction catalogue (px), calculée en f64.
    pub expected_px: [f64; 2],
}

/// Projette une direction monde sur l'image : `None` derrière la caméra. Même convention que `Camera::view`.
pub fn project_to_pixels(camera: &Camera, direction: DVec3, size: [u32; 2]) -> Option<[f64; 2]> {
    let forward = camera.forward.normalize();
    let right = forward.cross(camera.up).normalize();
    let up = right.cross(forward);
    let depth = direction.dot(forward);
    if depth <= 0.0 {
        return None;
    }
    let tan_y = (f64::from(camera.fov_y_rad) * 0.5).tan();
    let tan_x = tan_y * f64::from(camera.aspect);
    let ndc_x = direction.dot(right) / depth / tan_x;
    let ndc_y = direction.dot(up) / depth / tan_y;
    Some([
        (ndc_x * 0.5 + 0.5) * f64::from(size[0]),
        (0.5 - ndc_y * 0.5) * f64::from(size[1]),
    ])
}

/// Les 20 visées pour une caméra posée en `position`.
pub fn build_targets(
    stars: &[CatalogStar],
    position: UniversePos,
    aspect: f32,
    size: [u32; 2],
) -> Result<Vec<StarTarget>, String> {
    catalog::brightest(stars, STAR_COUNT)
        .into_iter()
        .map(|star| {
            let star_pos = UniversePos::try_from_meters(star.position_m)
                .map_err(|e| format!("étoile {} : {e}", star.id))?;
            let direction = UniversePos::sub(star_pos, position).normalize();
            let camera = Camera::new(position, direction, DVec3::Z, aspect);
            let expected_px = project_to_pixels(&camera, direction, size)
                .ok_or_else(|| format!("étoile {} hors du demi-espace de visée", star.id))?;
            Ok(StarTarget {
                star,
                camera,
                expected_px,
            })
        })
        .collect()
}

fn luma(rgba: &[u8], size: [u32; 2], x: i64, y: i64) -> f64 {
    let i = (y as usize * size[0] as usize + x as usize) * 4;
    (0.2126 * f64::from(rgba[i])
        + 0.7152 * f64::from(rgba[i + 1])
        + 0.0722 * f64::from(rgba[i + 2]))
        / 255.0
}

/// Centroïde pondéré (px, centre du pixel = +0,5) du sprite le plus brillant près de `expected`. `None` si rien de
/// visible dans la fenêtre ou si l'image n'a pas la taille annoncée.
pub fn measure_star(rgba: &[u8], size: [u32; 2], expected: [f64; 2]) -> Option<[f64; 2]> {
    if rgba.len() != size[0] as usize * size[1] as usize * 4 {
        return None;
    }
    let (w, h) = (i64::from(size[0]), i64::from(size[1]));
    let (ex, ey) = (expected[0].floor() as i64, expected[1].floor() as i64);
    let inside = |x: i64, y: i64| (0..w).contains(&x) && (0..h).contains(&y);
    let mut window = Vec::new();
    let mut peak: Option<(f64, i64, i64)> = None;
    for y in ey - SEARCH_RADIUS_PX..=ey + SEARCH_RADIUS_PX {
        for x in ex - SEARCH_RADIUS_PX..=ex + SEARCH_RADIUS_PX {
            if !inside(x, y) {
                continue;
            }
            let l = luma(rgba, size, x, y);
            window.push(l);
            if peak.is_none_or(|(best, _, _)| l > best) {
                peak = Some((l, x, y));
            }
        }
    }
    let (peak_luma, px, py) = peak?;
    if peak_luma < MIN_PEAK_LUMA {
        return None;
    }
    window.sort_by(f64::total_cmp);
    let background = window[window.len() / 5];
    let (mut sum, mut sx, mut sy) = (0.0, 0.0, 0.0);
    for y in py - CENTROID_RADIUS_PX..=py + CENTROID_RADIUS_PX {
        for x in px - CENTROID_RADIUS_PX..=px + CENTROID_RADIUS_PX {
            if !inside(x, y) {
                continue;
            }
            let weight = (luma(rgba, size, x, y) - background - NOISE_LUMA).max(0.0);
            sum += weight;
            sx += weight * (x as f64 + 0.5);
            sy += weight * (y as f64 + 0.5);
        }
    }
    (sum > 0.0).then(|| [sx / sum, sy / sum])
}

fn capture_name(k: usize, id: u32) -> String {
    format!("stars-{:02}-{id}.png", k + 1)
}

pub struct StarsScenario {
    source: LinearSource,
    targets: Vec<StarTarget>,
    size: [u32; 2],
}

/// Fabrique appelée par `scenario/mod.rs`.
pub fn create(
    options: &Options,
    _gpu: &GpuContext,
    size: [u32; 2],
) -> Result<Box<dyn Scenario>, String> {
    let source = LinearSource::load(&options.scene)?;
    let stars = catalog::load(&catalog::default_path()?)?;
    Ok(Box::new(StarsScenario::new(source, &stars, size)?))
}

impl StarsScenario {
    pub fn new(
        source: LinearSource,
        stars: &[CatalogStar],
        size: [u32; 2],
    ) -> Result<Self, String> {
        let t = source.epoch_tdb_s();
        let earth = source.index_of("earth").ok_or("corps `earth` absent")?;
        let position =
            UniversePos::try_from_meters(DVec3::from_array(source.position_of(earth, t)))
                .map_err(|e| format!("position de la Terre : {e}"))?;
        let aspect = size[0] as f32 / size[1].max(1) as f32;
        Ok(Self {
            targets: build_targets(stars, position, aspect, size)?,
            source,
            size,
        })
    }

    pub fn targets(&self) -> &[StarTarget] {
        &self.targets
    }
}

impl Scenario for StarsScenario {
    fn fixed_time_tdb_s(&self) -> Option<f64> {
        Some(self.source.epoch_tdb_s())
    }

    fn update(&mut self, ctx: &ScenarioContext<'_>) -> Result<ScenarioFrame, String> {
        let step = schedule(ctx.frame_index, self.targets.len());
        let target = &self.targets[step.shot];
        let mut frame = ScenarioFrame::new(target.camera.input(), Vec::new());
        frame.bodies = solar_bodies(&self.source, self.source.epoch_tdb_s())?;
        if step.capture {
            frame.capture = Some(capture_name(step.shot, target.star.id));
        }
        frame.done = step.done;
        Ok(frame)
    }

    fn finish(&mut self, out_dir: &Path) -> Result<(), String> {
        let mut csv = String::from("star_id,x_px,y_px,aim_x,aim_y,aim_z\n");
        for (k, target) in self.targets.iter().enumerate() {
            let path = out_dir.join(capture_name(k, target.star.id));
            let image = image::open(&path)
                .map_err(|e| format!("lecture de {} : {e}", path.display()))?
                .to_rgba8();
            if image.dimensions() != (self.size[0], self.size[1]) {
                return Err(format!("{} : dimensions inattendues", path.display()));
            }
            let [x, y] =
                measure_star(image.as_raw(), self.size, target.expected_px).ok_or_else(|| {
                    format!(
                        "étoile {} : aucun sprite détecté près de {:?}",
                        target.star.id, target.expected_px
                    )
                })?;
            let aim = target.camera.forward;
            csv.push_str(&format!(
                "{},{x:.4},{y:.4},{:.12},{:.12},{:.12}\n",
                target.star.id, aim.x, aim.y, aim.z
            ));
        }
        let path = out_dir.join("stars.csv");
        std::fs::write(&path, csv).map_err(|e| format!("écriture de {} : {e}", path.display()))
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Captures 4 à 6 du scénario `shots` (poses fournies à `shots.rs`).
// ---------------------------------------------------------------------------------------------------------------

/// Distances des captures 4 à 6 au centre de la Terre (m).
pub const SHOT4_DISTANCE_M: f64 = 1.0e13;
pub const SHOT5_DISTANCE_M: f64 = 1.0e21;
pub const SHOT6_DISTANCE_M: f64 = 1.0e26;
/// Angle entre la normale du plan de la galaxie factice (axe z de l'ICRF) et la direction d'observation des captures
/// 5 et 6 : la galaxie, un disque mince dans le plan xy, est vue de biais.
const GALAXY_VIEW_INCLINATION_DEG: f64 = 55.0;
const GALAXY_VIEW_AZIMUTH_DEG: f64 = -60.0;

/// Poses des captures 4 (Soleil et étoiles, 10^13 m), 5 (galaxie, 10^21 m) et 6 (10^26 m), distances au centre de
/// la Terre. 4 : sur la normale au plan Soleil-Terre-Lune, visée vers le Soleil. 5 et 6 : même direction, visée vers
/// l'origine (centre de la galaxie factice).
pub fn far_shot_poses(g: &ShotGeometry) -> Vec<ShotPose> {
    let sun_dir = (g.sun - g.earth).normalize();
    let moon_dir = (g.moon - g.earth).normalize();
    let axis4 = sun_dir.cross(moon_dir).normalize();
    let position4 = g.earth + axis4 * SHOT4_DISTANCE_M;
    let forward4 = (g.sun - position4).normalize();
    let shot4 = ShotPose {
        file: "shot-4-soleil-etoiles.png",
        position: position4,
        forward: forward4,
        up: g.pole,
    };

    let (inclination, azimuth) = (
        GALAXY_VIEW_INCLINATION_DEG.to_radians(),
        GALAXY_VIEW_AZIMUTH_DEG.to_radians(),
    );
    let view_dir = DVec3::new(
        inclination.sin() * azimuth.cos(),
        inclination.sin() * azimuth.sin(),
        inclination.cos(),
    );
    let galaxy_pose = |file: &'static str, distance_m: f64| {
        let position = g.earth + view_dir * distance_m;
        ShotPose {
            file,
            position,
            forward: (-position).normalize(),
            up: DVec3::Z,
        }
    };
    vec![
        shot4,
        galaxy_pose("shot-5-galaxie.png", SHOT5_DISTANCE_M),
        galaxy_pose("shot-6-univers.png", SHOT6_DISTANCE_M),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: [u32; 2] = [1920, 1080];

    fn camera(forward: DVec3) -> Camera {
        Camera::new(UniversePos::ORIGIN, forward, DVec3::Z, 16.0 / 9.0)
    }

    #[test]
    fn module_is_declared() {}

    #[test]
    fn the_forward_direction_projects_to_the_image_centre() {
        let [x, y] = project_to_pixels(&camera(DVec3::X), DVec3::X, SIZE).expect("devant");
        assert!((x - 960.0).abs() < 1.0e-9 && (y - 540.0).abs() < 1.0e-9);
    }

    #[test]
    fn the_field_edges_project_to_the_image_borders() {
        let c = camera(DVec3::X);
        // 30° au-dessus : bord haut (champ vertical de 60°).
        let up = DVec3::new(
            30.0_f64.to_radians().cos(),
            0.0,
            30.0_f64.to_radians().sin(),
        );
        let [x, y] = project_to_pixels(&c, up, SIZE).expect("devant");
        assert!((x - 960.0).abs() < 1.0e-3 && y.abs() < 1.0e-3, "{x} {y}");
        // Droite de l'image = -Y quand on regarde +X avec +Z en haut.
        let right = DVec3::new(1.0, -(30.0_f64.to_radians().tan()), 0.0).normalize();
        let [x, _] = project_to_pixels(&c, right, SIZE).expect("devant");
        assert!(x > 960.0 + 300.0, "{x}");
        assert!(project_to_pixels(&c, -DVec3::X, SIZE).is_none());
    }

    #[test]
    fn each_star_is_aimed_at_and_projects_to_the_image_centre() {
        let stars = catalog::load(&catalog::default_path().expect("assets")).expect("hyg");
        let position = UniversePos::from_meters(DVec3::new(1.0e11, -9.0e10, 3.0e10));
        for t in build_targets(&stars, position, 16.0 / 9.0, SIZE).expect("cibles") {
            let [x, y] = t.expected_px;
            assert!(
                (x - 960.0).abs() < 1.0e-3 && (y - 540.0).abs() < 1.0e-3,
                "{x} {y}"
            );
        }
    }

    /// Image synthétique : un profil gaussien centré en `(cx, cy)` (px), niveaux 8 bits gris.
    fn blob_image(cx: f64, cy: f64, sigma: f64, peak: f64) -> Vec<u8> {
        let mut rgba = vec![0u8; SIZE[0] as usize * SIZE[1] as usize * 4];
        for y in 0..SIZE[1] as usize {
            for x in 0..SIZE[0] as usize {
                let (dx, dy) = (x as f64 + 0.5 - cx, y as f64 + 0.5 - cy);
                let v = (peak * (-(dx * dx + dy * dy) / (2.0 * sigma * sigma)).exp() * 255.0)
                    .round() as u8;
                let i = (y * SIZE[0] as usize + x) * 4;
                rgba[i..i + 4].copy_from_slice(&[v, v, v, 255]);
            }
        }
        rgba
    }

    #[test]
    fn the_centroid_recovers_the_subpixel_position() {
        for (cx, cy) in [
            (960.5, 540.5),
            (400.27, 300.81),
            (1500.93, 777.34),
            (12.4, 1000.6),
        ] {
            let image = blob_image(cx, cy, 0.8, 0.9);
            let [mx, my] = measure_star(&image, SIZE, [cx + 1.5, cy - 2.0]).expect("détecté");
            assert!(
                (mx - cx).abs() < 0.15 && (my - cy).abs() < 0.15,
                "({cx},{cy}) -> ({mx},{my})"
            );
        }
    }

    #[test]
    fn nothing_is_detected_in_an_empty_or_mis_sized_image() {
        let empty = vec![0u8; SIZE[0] as usize * SIZE[1] as usize * 4];
        assert!(measure_star(&empty, SIZE, [100.0, 100.0]).is_none());
        assert!(measure_star(&empty[..100], SIZE, [100.0, 100.0]).is_none());
    }

    #[test]
    fn the_twenty_brightest_are_targeted_and_expected_inside_the_image() {
        let stars = catalog::load(&catalog::default_path().expect("assets")).expect("hyg");
        let position = UniversePos::from_meters(DVec3::new(1.0e11, -9.0e10, 3.0e10));
        let targets = build_targets(&stars, position, 16.0 / 9.0, SIZE).expect("cibles");
        assert_eq!(targets.len(), STAR_COUNT);
        assert_eq!(targets[0].star.id, 32263, "Sirius d'abord");
        for t in &targets {
            let [x, y] = t.expected_px;
            assert!(
                (0.0..1920.0).contains(&x) && (0.0..1080.0).contains(&y),
                "{x} {y}"
            );
            assert!((t.camera.forward.length() - 1.0).abs() < 1.0e-12);
        }
    }

    fn geometry() -> ShotGeometry {
        ShotGeometry {
            earth: DVec3::new(-2.5e10, 1.45e11, 6.0e10),
            sun: DVec3::new(-1.0e9, -1.0e9, 0.0),
            moon: DVec3::new(-2.5e10 + 3.0e8, 1.45e11 + 1.5e8, 6.0e10 + 1.0e8),
            pole: DVec3::new(0.0, -0.4, 0.917).normalize(),
            earth_radius_m: 6_371_008.4,
        }
    }

    #[test]
    fn far_shots_are_at_the_specified_distances_and_face_their_targets() {
        let g = geometry();
        let poses = far_shot_poses(&g);
        assert_eq!(poses.len(), 3);
        for (pose, d) in poses.iter().zip([1.0e13, 1.0e21, 1.0e26]) {
            let r = (pose.position - g.earth).length();
            assert!((r / d - 1.0).abs() < 1.0e-12, "{} : {r}", pose.file);
            assert!((pose.forward.length() - 1.0).abs() < 1.0e-12);
        }
        // 4 : le Soleil au centre de l'image.
        let to_sun = (g.sun - poses[0].position).normalize();
        assert!(to_sun.dot(poses[0].forward) > 1.0 - 1.0e-12);
        // 5 et 6 : visée vers l'origine, côté +z du plan de la galaxie (vue de biais, pas de profil).
        for pose in &poses[1..] {
            let to_origin = (-pose.position).normalize();
            assert!(to_origin.dot(pose.forward) > 1.0 - 1.0e-12);
            let incidence = pose.position.normalize().z.acos().to_degrees();
            assert!((incidence - 55.0).abs() < 0.01, "{incidence}");
        }
        let names: Vec<_> = poses.iter().map(|p| p.file).collect();
        assert_eq!(
            names,
            [
                "shot-4-soleil-etoiles.png",
                "shot-5-galaxie.png",
                "shot-6-univers.png"
            ]
        );
    }

    #[test]
    fn far_shot_positions_are_representable_as_universe_positions() {
        for pose in far_shot_poses(&geometry()) {
            assert!(
                UniversePos::try_from_meters(pose.position).is_ok(),
                "{}",
                pose.file
            );
        }
    }
}
