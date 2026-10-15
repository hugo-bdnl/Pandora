//! Scénarios de l'application (spec § 4.3). Un scénario fournit à chaque frame la caméra et les objets de test, et
//! écrit ses fichiers propres (`centroid.csv`, `zfight.csv`, …) à la fin du run.

pub mod drawcalls;
pub mod free;
pub mod jitter;
pub mod path;
pub mod shots;
pub mod stars;
pub mod zfight;

use std::path::Path;

use glam::DVec3;
use pandora_coords::UniversePos;
use pandora_render::device::GpuContext;
use pandora_render::geometry::TestObject;
use pandora_render::pass::CameraInput;
use winit::event::WindowEvent;

use crate::body_source::FrozenSource;
use crate::camera::Camera;
use crate::cli::{Options, ScenarioKind};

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

/// Ce que le scénario fournit pour la frame.
pub struct ScenarioFrame {
    pub camera: CameraInput,
    pub objects: Vec<TestObject>,
    /// Altitude de la caméra au-dessus de la surface de référence (m), colonne `cam_altitude_m`.
    pub cam_altitude_m: f64,
    /// Distance de la caméra à l'objet d'ancrage (m), affichée dans l'UI.
    pub cam_distance_m: f64,
}

pub trait Scenario {
    /// Calcule la frame (caméra recalculée à chaque frame depuis la définition du scénario, sans dérive).
    fn update(&mut self, ctx: &ScenarioContext<'_>) -> Result<ScenarioFrame, String>;

    /// Événements fenêtre (navigation libre).
    fn on_window_event(&mut self, _event: &WindowEvent) {}

    /// Écrit les fichiers propres au scénario dans `out_dir`.
    fn finish(&mut self, _out_dir: &Path) -> Result<(), String> {
        Ok(())
    }
}

/// Scénario vide (fenêtre mesurée) : `drawcalls` (G5), `shots` (G5) et `stars` (G4) y sont raccordés plus tard.
struct Empty;

impl Scenario for Empty {
    fn update(&mut self, ctx: &ScenarioContext<'_>) -> Result<ScenarioFrame, String> {
        let camera = Camera::new(UniversePos::ORIGIN, DVec3::NEG_Z, DVec3::Y, ctx.aspect());
        Ok(ScenarioFrame {
            camera: camera.input(),
            objects: Vec::new(),
            cam_altitude_m: 0.0,
            cam_distance_m: 0.0,
        })
    }
}

/// Construit le scénario demandé par les options.
pub fn create(
    options: &Options,
    gpu: &GpuContext,
    size: [u32; 2],
) -> Result<Box<dyn Scenario>, String> {
    Ok(match options.scenario {
        ScenarioKind::Path => Box::new(path::PathScenario::new(FrozenSource::load(
            &options.scene,
        )?)?),
        ScenarioKind::Free => Box::new(free::FreeScenario::new(FrozenSource::load(
            &options.scene,
        )?)?),
        ScenarioKind::Jitter => Box::new(jitter::JitterScenario::new(gpu, size)?),
        ScenarioKind::Zfight => Box::new(zfight::ZfightScenario::new(gpu, size, options)?),
        ScenarioKind::Drawcalls | ScenarioKind::Shots | ScenarioKind::Stars => Box::new(Empty),
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_is_declared() {}
}
