//! Caméra produit : orbite, suivi, libre, vol, sélection (CPU). Sans GPU.
#![forbid(unsafe_code)]
#![allow(clippy::disallowed_methods)] // hors chemin déterministe (clippy.toml)
#![allow(
    dead_code,
    unused_variables,
    unreachable_code,
    clippy::diverging_sub_expression
)] // squelette L0 : corps `unimplemented!()`, à retirer par le lot propriétaire

pub mod fly_to;
pub mod free;
pub mod limits;
pub mod orbit;
pub mod pick;
pub mod rig;

pub use limits::{MAX_DISTANCE_FROM_SUN_M, min_altitude_m};
pub use rig::{
    CameraMode, CameraModeRequest, CameraRig, KeyState, NavInput, NavOutput, NavTarget, StarTarget,
};

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
