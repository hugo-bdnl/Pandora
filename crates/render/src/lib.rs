//! Rendu wgpu : un sous-dossier par passe ; `hal_trap.rs` est le seul fichier contenant `unsafe` (ADR-0010 règle 5).
#![deny(unsafe_code)]
#![allow(clippy::disallowed_methods)] // hors chemin déterministe (clippy.toml)
#![allow(
    dead_code,
    unused_variables,
    unreachable_code,
    clippy::diverging_sub_expression
)] // squelette L0 : corps `unimplemented!()`, à retirer par le lot propriétaire

pub mod assets;
pub mod atmosphere;
pub mod blit;
pub mod depth;
pub mod device;
pub mod frame;
pub mod frame_graph;
#[allow(unsafe_code)]
pub mod hal_trap;
pub mod markers;
pub mod pass;
pub mod planet;
pub mod points;
pub mod profiling;
pub mod rings;
pub mod stars;
pub mod submit;
pub mod timestamps;
pub mod tonemap;
pub mod validation;

pub use device::{AdapterInfo, PresentModeRequest, RenderError, RendererConfig, probe_adapter};
pub use frame::{BodyDraw, MarkerDraw, MaterialKey, RenderFrame, StarDraw};
pub use pandora_coords::CameraView;
pub use submit::{FrameTimings, Renderer, UiPaint};

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
