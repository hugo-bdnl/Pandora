//! Coordonnées hiérarchiques (ADR-0010 règle 2) : position universelle et vue de caméra.
#![forbid(unsafe_code)]
#![allow(
    dead_code,
    unused_variables,
    unreachable_code,
    clippy::diverging_sub_expression
)] // squelette L0 : corps `unimplemented!()`, à retirer par le lot propriétaire

pub mod camera;
pub mod universe_pos;

pub use camera::CameraView;
pub use universe_pos::{CELL_SIZE_M, PositionError, UniversePos};

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
