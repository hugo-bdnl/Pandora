//! Coordonnées hiérarchiques (ADR-0010 règle 2) : position universelle et vue de caméra.
#![forbid(unsafe_code)]

pub mod camera;
pub mod universe_pos;

pub use camera::{CameraView, DEFAULT_FOV_Y_RAD};
pub use glam;
pub use universe_pos::{CELL_SIZE_M, PositionError, UniversePos};
