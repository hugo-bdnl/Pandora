//! Scénarios de l'application (spec § 4.3). Un scénario fournit à chaque frame la caméra, les corps et les objets de
//! test, et écrit ses fichiers propres (`centroid.csv`, `zfight.csv`, captures…) à la fin du run.
//!
//! Chaque scénario expose une fabrique `create(options, gpu, size)` dans son propre fichier : ce fichier n'a jamais à
//! être modifié pour brancher un scénario (G4, G5).

pub mod drawcalls;
pub mod free;
pub mod jitter;
pub mod path;
pub mod shots;
pub mod stars;
pub mod zfight;

use std::path::Path;

use glam::{DQuat, DVec3};
use pandora_coords::UniversePos;
use pandora_render::device::GpuContext;
use pandora_render::geometry::TestObject;
use pandora_render::pass::CameraInput;
use winit::event::WindowEvent;

use crate::body_source::LinearSource;
use crate::camera::Camera;
use crate::cli::{Options, ScenarioKind};
use crate::orientation::body_orientation;

/// Contexte d'une frame.
pub struct ScenarioContext<'a> {
    pub gpu: &'a GpuContext,
    /// Taille de la cible en pixels.
    pub size: [u32; 2],
    pub frame_index: u64,
    /// Temps mural depuis la première frame (s).
    pub wall_s: f64,
    pub t_tdb_s: f64,
    pub warmup_s: f64,
    pub duration_s: f64,
}

impl ScenarioContext<'_> {
    /// Temps depuis la fin de la chauffe (0 pendant la chauffe).
    pub fn measure_t_s(&self) -> f64 {
        (self.wall_s - self.warmup_s).max(0.0)
    }

    pub fn aspect(&self) -> f32 {
        self.size[0] as f32 / self.size[1].max(1) as f32
    }
}

/// Corps céleste fourni par le scénario (propriétaire de son identifiant).
#[derive(Debug, Clone)]
pub struct ScenarioBody {
    pub id: String,
    pub position: UniversePos,
    pub radius_m: f64,
    /// Repère « sphère » vers ICRF (voir `crate::orientation`).
    pub orientation: DQuat,
}

/// Ce que le scénario fournit pour la frame.
pub struct ScenarioFrame {
    pub camera: CameraInput,
    pub objects: Vec<TestObject>,
    pub bodies: Vec<ScenarioBody>,
    /// Altitude de la caméra au-dessus de la surface de référence (m), colonne `cam_altitude_m`.
    pub cam_altitude_m: f64,
    /// Distance de la caméra à l'objet d'ancrage (m), affichée dans l'UI.
    pub cam_distance_m: f64,
    /// Nom de fichier (dans `--out-dir`) sous lequel capturer cette frame (avant l'UI), si demandé.
    pub capture: Option<String>,
    /// Vrai quand le scénario a terminé : le run s'arrête après cette frame.
    pub done: bool,
}

impl ScenarioFrame {
    /// Frame sans corps, sans capture, sans fin.
    pub fn new(camera: CameraInput, objects: Vec<TestObject>) -> Self {
        Self {
            camera,
            objects,
            bodies: Vec::new(),
            cam_altitude_m: 0.0,
            cam_distance_m: 0.0,
            capture: None,
            done: false,
        }
    }
}

pub trait Scenario {
    /// Calcule la frame (caméra recalculée à chaque frame depuis la définition du scénario, sans dérive).
    fn update(&mut self, ctx: &ScenarioContext<'_>) -> Result<ScenarioFrame, String>;

    /// Temps TDB imposé par le scénario (physique en pause), sinon l'horloge de simulation décide.
    fn fixed_time_tdb_s(&self) -> Option<f64> {
        None
    }

    /// Événements fenêtre (navigation libre).
    fn on_window_event(&mut self, _event: &WindowEvent) {}

    /// Écrit les fichiers propres au scénario dans `out_dir`.
    fn finish(&mut self, _out_dir: &Path) -> Result<(), String> {
        Ok(())
    }
}

/// Corps de la scène à `t_tdb_s`, avec leur orientation IAU.
pub fn solar_bodies(source: &LinearSource, t_tdb_s: f64) -> Result<Vec<ScenarioBody>, String> {
    source
        .bodies()
        .iter()
        .enumerate()
        .map(|(index, body)| {
            let position =
                UniversePos::try_from_meters(DVec3::from_array(source.position_of(index, t_tdb_s)))
                    .map_err(|e| format!("{} : {e}", body.id))?;
            Ok(ScenarioBody {
                id: body.id.clone(),
                position,
                radius_m: body.radius_m,
                orientation: body_orientation(&body.id, t_tdb_s),
            })
        })
        .collect()
}

/// Scénario vide (fenêtre mesurée) : base des scénarios non encore remplis (`drawcalls`, `stars`).
pub(crate) struct Empty;

impl Scenario for Empty {
    fn update(&mut self, ctx: &ScenarioContext<'_>) -> Result<ScenarioFrame, String> {
        let camera = Camera::new(UniversePos::ORIGIN, DVec3::NEG_Z, DVec3::Y, ctx.aspect());
        Ok(ScenarioFrame::new(camera.input(), Vec::new()))
    }
}

/// Construit le scénario demandé par les options.
pub fn create(
    options: &Options,
    gpu: &GpuContext,
    size: [u32; 2],
) -> Result<Box<dyn Scenario>, String> {
    match options.scenario {
        ScenarioKind::Path => path::create(options, gpu, size),
        ScenarioKind::Free => free::create(options, gpu, size),
        ScenarioKind::Jitter => jitter::create(options, gpu, size),
        ScenarioKind::Zfight => zfight::create(options, gpu, size),
        ScenarioKind::Drawcalls => drawcalls::create(options, gpu, size),
        ScenarioKind::Shots => shots::create(options, gpu, size),
        ScenarioKind::Stars => stars::create(options, gpu, size),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_is_declared() {}
}
