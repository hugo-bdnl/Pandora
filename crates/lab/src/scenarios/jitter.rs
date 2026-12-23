//! Scénario `jitter` (CA-67, spec 002 § 4.5) : cube de 1 m à 10²⁶ m de la Terre, caméra fixe par rapport au cube, à
//! 2 m de son centre. Le cube et la caméra sont exprimés relativement à une référence qui CHANGE à chaque frame
//! (position de la Terre, qui traverse des cellules) et leur pose est recalculée à chaque frame par
//! `UniversePos::try_add` / `delta_m`. Le masque du cube (blanc sur noir) est rendu hors écran sur un device
//! « sans fenêtre » propre au scénario, relu, et son centroïde (px) écrit dans `centroid.csv` :
//! `frame,cx_px,cy_px,mask_px`. Un masque vide ou qui touche le bord de l'image est un échec explicite.
//!
//! CONTRÔLES NÉGATIFS (CA-67) : avec `absolute_f32`, les positions de la caméra et du cube sont arrondies en f32
//! ABSOLU avant la même chaîne de rendu (ce que ferait un pipeline sans soustraction entière des cellules). Sans
//! contrôle, un test qui passe ne prouverait rien. Il y en a deux :
//! - à 10²⁶ m, l'espacement des f32 vaut 2⁶³ = 9,2 × 10¹⁸ m : l'œil (à 2 m du cube) et le cube s'arrondissent sur la
//!   MÊME valeur, la caméra est dans le cube et la scène est détruite ; la mesure doit échouer par
//!   `MeasureError::Mask` (test `negative_control_at_1e26_m_merges_eye_and_cube`) ;
//! - à une échelle où f32 décale le cube sans le confondre avec l'œil (référence réduite d'un facteur 10⁵, cube à
//!   10⁶ m : composantes de 10⁵ à 2 × 10⁶ m, espacement f32 de 2⁻⁷ à 2⁻³ m, soit 1 à 20 px à 156 px/m), la mesure
//!   RÉUSSIT et l'écart dépasse 0,5 px (test `negative_control_measures_a_jitter_above_half_a_pixel`). À cette
//!   échelle toutes les positions restent dans la cellule 0 : ce témoin prouve la dégradation f32, pas la
//!   préservation au franchissement de cellule, couverte par le test positif à 10²⁶ m (`cube.cell` change).

use std::fmt::Write as _;
use std::path::Path;

use pandora_app::{Driver, DriverContext, DriverFrame, DriverInfo, FrameState};
use pandora_coords::glam::{DQuat, DVec3};
use pandora_coords::{CameraView, DEFAULT_FOV_Y_RAD, UniversePos};
use pandora_render::BodyDraw;
use pandora_render::device::{GpuContext, create_instance};
use pandora_render::geometry::{
    Clear, GeometryRenderer, MeshKind, OFFSCREEN_FORMAT, OffscreenTarget, test_material,
};
use pandora_render::pass::CameraInput;
use pandora_render::profiling::{Zone, zone};
use pandora_render::validation;

use crate::Options;
use crate::bodies::{JULIAN_YEAR_S, Scene};

/// Décalage du cube par rapport à la référence (m).
pub const CUBE_OFFSET_M: f64 = 1.0e26;
/// Distance caméra - centre du cube (m).
pub const CAMERA_DISTANCE_M: f64 = 2.0;
/// Contrôle mesurable : distance référence - cube (m) et facteur appliqué à la position de la Terre.
#[cfg(test)]
const SCALED_CONTROL_OFFSET_M: f64 = 1.0e6;
#[cfg(test)]
const SCALED_CONTROL_REFERENCE_SCALE: f64 = 1.0e-5;
/// Seuil de CA-67 : écart du centroïde à sa moyenne (px).
pub const MAX_DEVIATION_PX: f64 = 0.5;

/// Une ligne de `centroid.csv`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CentroidRow {
    pub frame: u64,
    pub cx_px: f64,
    pub cy_px: f64,
    pub mask_px: u64,
}

/// Axe fixe (unitaire) du décalage de 10²⁶ m.
fn offset_axis() -> DVec3 {
    DVec3::new(0.6, -0.48, 0.64).normalize()
}

fn camera_direction() -> DVec3 {
    DVec3::new(0.7, 0.35, 0.62).normalize()
}

/// Position du cube : référence courante + 10²⁶ m sur l'axe fixe.
#[cfg(test)]
pub fn cube_position(reference: UniversePos) -> Result<UniversePos, String> {
    cube_position_at(reference, CUBE_OFFSET_M)
}

/// Position du cube à `offset_m` de la référence, sur l'axe fixe.
fn cube_position_at(reference: UniversePos, offset_m: f64) -> Result<UniversePos, String> {
    reference
        .try_add(offset_axis() * offset_m)
        .map_err(|e| format!("cube : {e}"))
}

/// Échec d'une mesure de centroïde : seul `Mask` est un échec de MESURE (scène détruite ou mal cadrée).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MeasureError {
    /// Pose impossible (valeur non finie, dépassement de cellules).
    Pose(String),
    /// Rendu ou relecture GPU (délai, mappage, validation).
    Gpu(String),
    /// Masque vide ou rogné par le bord (`mask_measure`).
    Mask(String),
}

impl std::fmt::Display for MeasureError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Pose(e) | Self::Gpu(e) | Self::Mask(e) => f.write_str(e),
        }
    }
}

/// Mesure du masque : centroïde (px, centres de pixels) et nombre de pixels ; erreur si vide ou rogné par le bord.
pub fn mask_measure(rgba: &[u8], width: u32, height: u32) -> Result<(f64, f64, u64), String> {
    let (mut sx, mut sy, mut count) = (0.0, 0.0, 0u64);
    let mut touches_border = false;
    for (i, pixel) in rgba.as_chunks::<4>().0.iter().enumerate() {
        if pixel[0] > 127 {
            let (x, y) = (i as u32 % width, i as u32 / width);
            touches_border |= x == 0 || y == 0 || x + 1 == width || y + 1 == height;
            sx += f64::from(x) + 0.5;
            sy += f64::from(y) + 0.5;
            count += 1;
        }
    }
    if count == 0 {
        return Err("masque du cube vide : le cube n'est pas visible".to_owned());
    }
    if touches_border {
        return Err("masque du cube rogné par le bord de l'image : cadrage invalide".to_owned());
    }
    Ok((sx / count as f64, sy / count as f64, count))
}

/// Position arrondie en f32 absolu (contrôle négatif) : chaque coordonnée métrique passe par un `f32`.
fn round_to_f32_absolute(p: UniversePos) -> Result<UniversePos, String> {
    let m = UniversePos::delta_m(UniversePos::ORIGIN, p);
    let q = |v: f64| f64::from(v as f32);
    UniversePos::try_from_meters(DVec3::new(q(m.x), q(m.y), q(m.z)))
        .map_err(|e| format!("f32 absolu : {e}"))
}

/// Écart maximal des centroïdes à leur moyenne (px), en x et y confondus (norme).
pub fn max_deviation_px(rows: &[CentroidRow]) -> f64 {
    if rows.is_empty() {
        return 0.0;
    }
    let n = rows.len() as f64;
    let (mx, my) = (
        rows.iter().map(|r| r.cx_px).sum::<f64>() / n,
        rows.iter().map(|r| r.cy_px).sum::<f64>() / n,
    );
    rows.iter()
        .map(|r| ((r.cx_px - mx).powi(2) + (r.cy_px - my).powi(2)).sqrt())
        .fold(0.0, f64::max)
}

pub struct JitterDriver {
    scene: Scene,
    earth: usize,
    gpu: GpuContext,
    renderer: GeometryRenderer,
    target: OffscreenTarget,
    rows: Vec<CentroidRow>,
    warmup_s: f64,
    duration_s: f64,
    warp_years_per_s: f64,
    /// Contrôle négatif : positions en f32 absolu.
    absolute_f32: bool,
    /// Facteur appliqué à la position de la Terre (1 hors contrôle mesurable).
    reference_scale: f64,
    /// Distance référence - cube (m) ; `CUBE_OFFSET_M` hors contrôle mesurable.
    offset_m: f64,
}

impl JitterDriver {
    pub fn new(options: &Options) -> Result<Self, String> {
        Self::with_size(
            options.warmup_s,
            options.duration_s,
            options.warp_years_per_s(),
            options.validation,
            [1920, 1080],
        )
    }

    fn with_size(
        warmup_s: f64,
        duration_s: f64,
        warp: f64,
        validation_on: bool,
        size: [u32; 2],
    ) -> Result<Self, String> {
        let scene = Scene::r1()?;
        let earth = scene
            .index_of("earth")
            .ok_or("corps `earth` absent de la scène")?;
        if validation_on {
            validation::install();
        }
        let gpu =
            GpuContext::new(create_instance(validation_on), None).map_err(|e| e.to_string())?;
        let renderer = GeometryRenderer::new(&gpu, OFFSCREEN_FORMAT).map_err(|e| e.to_string())?;
        let target = OffscreenTarget::new(&gpu.device, size);
        Ok(Self {
            scene,
            earth,
            gpu,
            renderer,
            target,
            rows: Vec::new(),
            warmup_s,
            duration_s,
            warp_years_per_s: warp,
            absolute_f32: false,
            reference_scale: 1.0,
            offset_m: CUBE_OFFSET_M,
        })
    }

    fn t_tdb_s(&self, wall_s: f64) -> f64 {
        self.scene.epoch_tdb_s() + self.warp_years_per_s * JULIAN_YEAR_S * wall_s
    }

    /// Cube et caméra à `wall_s` : référence courante, cube à 10²⁶ m, caméra à 2 m du cube.
    fn pose(&self, wall_s: f64) -> Result<(BodyDraw, CameraView), String> {
        let dt = self.t_tdb_s(wall_s) - self.scene.epoch_tdb_s();
        let earth_m = self.scene.position_m(self.earth, dt) * self.reference_scale;
        let reference =
            UniversePos::try_from_meters(earth_m).map_err(|e| format!("terre : {e}"))?;
        let cube = cube_position_at(reference, self.offset_m)?;
        let eye = cube
            .try_add(camera_direction() * CAMERA_DISTANCE_M)
            .map_err(|e| format!("caméra : {e}"))?;
        // La visée vient de la pose exacte ; le contrôle négatif ne dégrade que les POSITIONS.
        let view = CameraView::looking_along(eye, -camera_direction(), DVec3::Y, DEFAULT_FOV_Y_RAD);
        let (cube, eye) = if self.absolute_f32 {
            (round_to_f32_absolute(cube)?, round_to_f32_absolute(eye)?)
        } else {
            (cube, eye)
        };
        let body = BodyDraw {
            key: 1,
            position: cube,
            radius_m: 0.5,
            orientation: DQuat::from_rotation_y(0.4) * DQuat::from_rotation_x(0.3),
            material: test_material(MeshKind::Cube, [255, 255, 255], true),
            shape: None,
            emission: None,
            tint: None,
        };
        Ok((
            body,
            CameraView {
                position: eye,
                ..view
            },
        ))
    }

    /// Rend le masque de la frame et mesure son centroïde.
    pub fn measure_frame(
        &mut self,
        frame_index: u64,
        wall_s: f64,
        size: [u32; 2],
    ) -> Result<CentroidRow, MeasureError> {
        if self.target.size() != size {
            self.target = OffscreenTarget::new(&self.gpu.device, size);
        }
        let (cube, view) = self.pose(wall_s).map_err(MeasureError::Pose)?;
        let camera = CameraInput::from_view(&view, size[0] as f32 / size[1] as f32);
        let mask = self
            .target
            .render_and_read(
                &self.gpu,
                &mut self.renderer,
                &camera,
                &[cube],
                Clear::BLACK,
            )
            .map_err(|e| MeasureError::Gpu(e.to_string()))?;
        let (cx_px, cy_px, mask_px) = mask_measure(&mask, size[0], size[1])
            .map_err(|e| MeasureError::Mask(format!("frame {frame_index} : {e}")))?;
        Ok(CentroidRow {
            frame: frame_index,
            cx_px,
            cy_px,
            mask_px,
        })
    }
}

impl Driver for JitterDriver {
    fn info(&self) -> DriverInfo {
        DriverInfo {
            scenario: "jitter".to_owned(),
            warmup_s: self.warmup_s,
            duration_s: self.duration_s,
        }
    }

    fn fixed_time_tdb_s(&self) -> Option<f64> {
        None
    }

    fn frame_state(&mut self, ctx: &DriverContext) -> Result<FrameState, String> {
        // Zone « notre code » (CA-11) : échantillonnage du runner et construction du `FrameState`.
        let _zone = zone(Zone::Ours);
        self.scene.frame_state(self.t_tdb_s(ctx.wall_s))
    }

    fn update(&mut self, ctx: &DriverContext) -> Result<DriverFrame, String> {
        let row = self
            .measure_frame(ctx.frame_index, ctx.wall_s, ctx.viewport_px)
            .map_err(|e| e.to_string())?;
        // Une frame sautée par la présentation rappelle la même `frame_index` : la dernière mesure l'emporte.
        if self.rows.last().is_some_and(|r| r.frame == row.frame) {
            self.rows.pop();
        }
        self.rows.push(row);
        let (mut cube, view) = self.pose(ctx.wall_s)?;
        cube.material = test_material(MeshKind::Cube, [217, 204, 77], false);
        Ok(DriverFrame {
            camera: view,
            extra_bodies: vec![cube],
            done: false,
            cam_altitude_m: CAMERA_DISTANCE_M,
            clamped: self.scene.take_clamped(),
            capture: None,
        })
    }

    fn finish(&mut self, out_dir: &Path) -> Result<(), String> {
        let mut csv = String::from("frame,cx_px,cy_px,mask_px\n");
        for r in &self.rows {
            let _ = writeln!(csv, "{},{},{},{}", r.frame, r.cx_px, r.cy_px, r.mask_px);
        }
        println!(
            "PANDORA_JITTER max_deviation_px={:.4} threshold_px={MAX_DEVIATION_PX} frames={}",
            max_deviation_px(&self.rows),
            self.rows.len()
        );
        let path = out_dir.join("centroid.csv");
        std::fs::write(&path, csv).map_err(|e| format!("écriture de {} : {e}", path.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn centroid_of_a_known_mask() {
        // Image 6x4 : pixels (2,1) et (4,2) allumés (loin du bord).
        let mut rgba = vec![0u8; 6 * 4 * 4];
        rgba[(6 + 2) * 4] = 255;
        rgba[(2 * 6 + 4) * 4] = 255;
        assert_eq!(mask_measure(&rgba, 6, 4), Ok((3.5, 2.0, 2)));
    }

    #[test]
    fn empty_and_clipped_masks_fail() {
        assert!(mask_measure(&[0; 6 * 4 * 4], 6, 4).is_err());
        let mut rgba = vec![0u8; 6 * 4 * 4];
        rgba[0] = 255; // pixel (0,0) : touche le bord
        assert!(mask_measure(&rgba, 6, 4).is_err());
    }

    #[test]
    fn deviation_is_the_largest_distance_to_the_mean() {
        let row = |frame, cx_px, cy_px| CentroidRow {
            frame,
            cx_px,
            cy_px,
            mask_px: 1,
        };
        assert_eq!(
            max_deviation_px(&[row(0, 10.0, 5.0), row(1, 10.0, 5.0)]),
            0.0
        );
        let d = max_deviation_px(&[row(0, 0.0, 0.0), row(1, 6.0, 8.0)]);
        assert!((d - 5.0).abs() < 1e-12);
    }

    #[test]
    fn the_cube_lies_at_1e26_m_from_a_moving_reference() {
        let scene = Scene::r1().expect("scène");
        let earth = scene.index_of("earth").expect("terre");
        let at = |t: f64| {
            let r = UniversePos::try_from_meters(scene.position_m(earth, t)).expect("finie");
            (r, cube_position(r).expect("cube"))
        };
        let (r0, c0) = at(0.0);
        let (r1, c1) = at(3.0e7);
        assert!(UniversePos::delta_m(r0, r1).length() > 1.0e9);
        for (r, c) in [(r0, c0), (r1, c1)] {
            let d = UniversePos::delta_m(r, c).length();
            assert!((d / 1.0e26 - 1.0).abs() < 1.0e-12);
        }
    }

    fn series(driver: &mut JitterDriver, frames: u64) -> Result<Vec<CentroidRow>, MeasureError> {
        (0..frames)
            .map(|i| driver.measure_frame(i, i as f64 * 0.37, [640, 360]))
            .collect()
    }

    fn driver() -> JitterDriver {
        JitterDriver::with_size(0.0, 1.0, 1.0, false, [640, 360]).expect("GPU requis")
    }

    /// Contrôle mesurable (voir l'en-tête du module) : référence réduite, cube à 10⁶ m.
    fn scaled_driver() -> JitterDriver {
        let mut d = driver();
        d.reference_scale = SCALED_CONTROL_REFERENCE_SCALE;
        d.offset_m = SCALED_CONTROL_OFFSET_M;
        d
    }

    /// CA-67 : sur une série de frames dont la référence traverse des cellules, le centroïde reste à moins de 0,5 px
    /// de sa moyenne (la mesure de 60 s complète se fait par `pandora-lab`).
    #[test]
    fn the_centroid_does_not_jitter_at_1e26_m() {
        let mut d = driver();
        // La traversée de cellule annoncée est vérifiée : la cellule du cube change au moins une fois.
        let mut cells: Vec<[i64; 3]> = (0..24)
            .map(|i| d.pose(f64::from(i) * 0.37).expect("pose").0.position.cell)
            .collect();
        cells.dedup();
        assert!(
            cells.len() > 1,
            "la cellule du cube ne change jamais : {cells:?}"
        );
        let rows = series(&mut d, 24).expect("mesures valides");
        let deviation = max_deviation_px(&rows);
        println!(
            "CA-67 jitter : {} frames, {} cellules successives du cube, écart max {deviation:.4} px, masque {} px",
            rows.len(),
            cells.len(),
            rows[0].mask_px
        );
        assert!(deviation <= MAX_DEVIATION_PX, "écart {deviation} px");
        assert!(rows.iter().all(|r| r.mask_px > 100));
    }

    /// CA-67, contrôle négatif 1 : à 10²⁶ m, f32 absolu confond l'œil et le cube (mécanisme), et la mesure échoue par
    /// `MeasureError::Mask` ; toute autre erreur (GPU, délai, mappage) fait échouer le test.
    #[test]
    fn negative_control_at_1e26_m_merges_eye_and_cube() {
        let mut d = driver();
        let (cube, view) = d.pose(0.0).expect("pose");
        let gap_m = UniversePos::delta_m(cube.position, view.position).length();
        assert!(
            (gap_m - CAMERA_DISTANCE_M).abs() < 1.0e-3,
            "écart exact {gap_m} m"
        );
        d.absolute_f32 = true;
        for i in 0..24 {
            let (cube, view) = d.pose(f64::from(i) * 0.37).expect("pose");
            assert_eq!(
                cube.position, view.position,
                "frame {i} : f32 doit arrondir l'œil et le cube sur la même valeur"
            );
        }
        match series(&mut d, 24) {
            Err(MeasureError::Mask(e)) => {
                println!("CA-67 contrôle négatif 1 : mesure impossible ({e})");
            }
            Err(other) => panic!("erreur étrangère au masque : {other:?}"),
            Ok(rows) => panic!(
                "scène détruite mais mesurée : écart {:.4} px",
                max_deviation_px(&rows)
            ),
        }
    }

    /// CA-67, contrôle négatif 2 : là où f32 décale le cube sans le confondre avec l'œil, la mesure RÉUSSIT et l'écart
    /// dépasse 0,5 px ; la même scène sans f32 absolu reste sous 0,5 px (l'écart vient bien de l'arrondi f32).
    #[test]
    fn negative_control_measures_a_jitter_above_half_a_pixel() {
        let mut exact = scaled_driver();
        let reference = max_deviation_px(&series(&mut exact, 24).expect("scène exacte mesurable"));
        let mut d = scaled_driver();
        d.absolute_f32 = true;
        let rows =
            series(&mut d, 24).expect("le contrôle doit MESURER l'écart, pas détruire la scène");
        let deviation = max_deviation_px(&rows);
        println!(
            "CA-67 contrôle négatif 2 : écart max {deviation:.4} px en f32 absolu, {reference:.4} px sans (seuil {MAX_DEVIATION_PX})"
        );
        assert!(
            reference <= MAX_DEVIATION_PX,
            "scène réduite exacte : {reference} px"
        );
        assert!(
            deviation > MAX_DEVIATION_PX,
            "le contrôle négatif passe le critère : test non probant"
        );
    }
}
