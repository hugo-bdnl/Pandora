//! Trait `Driver` (ADR-0017), implémenté par `lab` seulement.

use std::path::Path;

use pandora_coords::CameraView;
use pandora_render::BodyDraw;
use pandora_world::FrameState;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DriverContext {
    pub frame_index: u64,
    pub wall_s: f64,
    pub viewport_px: [u32; 2],
}

#[derive(Debug, Clone, PartialEq)]
pub struct DriverFrame {
    pub camera: CameraView,
    pub extra_bodies: Vec<BodyDraw>,
    pub done: bool,
    /// Altitude de la caméra au-dessus de la surface de référence (m) : colonne `cam_altitude_m`. Ajout de R0.
    pub cam_altitude_m: f64,
    /// Vrai si la source d'état a borné l'instant demandé : colonne `sim_clamped`. Ajout de R0.
    pub clamped: bool,
    /// Nom de fichier PNG (dans le dossier de sortie) sous lequel capturer cette frame, avant l'UI. Ajout de R0.
    pub capture: Option<String>,
}

/// Identité d'un run de mesure, écrite dans `run.json` (ajout de R0 : `AppConfig` ne porte pas ces champs).
#[derive(Debug, Clone, PartialEq)]
pub struct DriverInfo {
    pub scenario: String,
    pub warmup_s: f64,
    pub duration_s: f64,
}

/// Avec un `Driver`, l'état affiché vient de `frame_state` (mesures possibles sans P2 ni P4).
pub trait Driver {
    /// Scénario, chauffe et durée du run (`run.json`, délai maximal du chien de garde).
    fn info(&self) -> DriverInfo;
    fn fixed_time_tdb_s(&self) -> Option<f64>;
    /// Corps synthétiques ou issus de `sim::runner`.
    fn frame_state(&mut self, ctx: &DriverContext) -> Result<FrameState, String>;
    /// Caméra et objets de test imposés.
    fn update(&mut self, ctx: &DriverContext) -> Result<DriverFrame, String>;
    fn finish(&mut self, out_dir: &Path) -> Result<(), String>;
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
