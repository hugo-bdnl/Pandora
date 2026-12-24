//! Caméra produit : orbite, suivi, libre, vol, sélection (CPU). Sans GPU.
#![forbid(unsafe_code)]
#![allow(clippy::disallowed_methods)] // hors chemin déterministe (clippy.toml)

pub mod fly_to;
pub mod free;
mod handover;
pub mod input;
pub mod limits;
pub mod oblate;
pub mod orbit;
pub mod pick;
pub mod rig;
pub mod search;
pub(crate) mod zoom_pan;

pub use limits::{MAX_DISTANCE_FROM_SUN_M, min_altitude_m};
pub use oblate::Oblate;
pub use orbit::ECLIPTIC_NORTH_ICRF;
pub use rig::{
    CameraMode, CameraModeRequest, CameraRig, KeyState, NavInput, NavOutput, NavTarget, StarTarget,
};
