//! Rendu wgpu : un sous-dossier par passe ; `hal_trap.rs` est le seul fichier contenant `unsafe` (ADR-0010 règle 5).
#![deny(unsafe_code)]
#![allow(clippy::disallowed_methods)] // hors chemin déterministe (clippy.toml)

pub mod assets;
pub mod atmosphere;
pub mod blit;
pub mod depth;
pub mod device;
mod finisher;
pub mod frame;
pub mod frame_graph;
pub mod geometry;
#[allow(unsafe_code)]
pub mod hal_trap;
pub mod light;
pub mod markers;
pub mod pass;
pub mod photometry;
pub mod planet;
pub mod points;
pub mod preview;
pub mod profiling;
pub mod rings;
pub mod shadows;
pub mod shape;
pub mod stars;
pub mod submit;
pub mod timestamps;
pub mod tonemap;
pub mod validation;

pub use device::{AdapterInfo, PresentModeRequest, RenderError, RendererConfig, probe_adapter};
pub use frame::{BodyDraw, ENLARGED_RADIUS_SCALE, MarkerDraw, MaterialKey, RenderFrame, StarDraw};
pub use light::{DEBRIS_CLUSTER_GREY_REFLECTANCE, Emission, LightSource, Tint, TintClass};
pub use pandora_coords::CameraView;
pub use preview::PreviewDraw;
pub use submit::{Capture, FrameTimings, Renderer, UiPaint};

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
