//! `Renderer` : enregistrement, soumission, présentation (lot R0 seul ; T-E1 remplit les zones de `profiling.rs`).
#![expect(unused_variables, dead_code)]

use std::path::Path;
use std::sync::Arc;

use crate::device::{DeviceState, PresentModeRequest, RenderError, RendererConfig};
use crate::frame::{RenderFrame, StarDraw};

/// Primitives egui tessellées + textures delta.
pub struct UiPaint {
    pub primitives: Vec<egui::ClippedPrimitive>,
    pub textures_delta: egui::TexturesDelta,
    pub pixels_per_point: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FrameTimings {
    pub gpu_pass_ms: Vec<(&'static str, f64)>,
    pub cpu_record_ms: f64,
    pub cpu_submit_ms: f64,
}

/// Device, graphe de frame, passes.
pub struct Renderer {
    device: DeviceState,
}

impl Renderer {
    pub fn new(
        window: Arc<winit::window::Window>,
        cfg: RendererConfig,
        assets: &Path,
    ) -> Result<Self, RenderError> {
        unimplemented!("lot R0")
    }

    pub fn resize(&mut self, width_px: u32, height_px: u32) {
        unimplemented!("lot R0")
    }

    /// Au chargement et après chaque saut de date EF-07 (R3).
    pub fn set_stars(&mut self, stars: &[StarDraw]) {
        unimplemented!("lot R3")
    }

    pub fn render(
        &mut self,
        frame: &RenderFrame<'_>,
        ui: Option<&UiPaint>,
    ) -> Result<FrameTimings, RenderError> {
        unimplemented!("lot R0")
    }

    /// CA-14.
    pub fn present_mode_obtained(&self) -> PresentModeRequest {
        unimplemented!("lot R0")
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
