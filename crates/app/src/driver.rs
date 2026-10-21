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
}

/// Avec un `Driver`, l'état affiché vient de `frame_state` (mesures possibles sans P2 ni P4).
pub trait Driver {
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
