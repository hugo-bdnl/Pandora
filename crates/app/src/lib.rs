//! Application : démarrage, fenêtre, boucle, pont `FrameState` -> `RenderFrame`, dispatch des commandes UI.
//! Câblé entièrement en R0 sur les stubs du contrat (ADR-0017).
#![forbid(unsafe_code)]
#![allow(clippy::disallowed_methods)] // hors chemin déterministe (clippy.toml)
#![allow(
    dead_code,
    unused_variables,
    unreachable_code,
    clippy::diverging_sub_expression
)] // squelette L0 : corps `unimplemented!()`, à retirer par le lot propriétaire

use std::path::PathBuf;
use std::process::ExitCode;

pub mod bridge;
pub mod cli;
pub mod dispatch;
pub mod driver;
pub mod metrics;
pub mod orientation;
pub mod paths;
pub mod phase_log;
pub mod shell;

pub use driver::{Driver, DriverContext, DriverFrame};
pub use pandora_model::{CategoryId, ObjectId, RenderHint};
pub use pandora_render::PresentModeRequest;
pub use pandora_world::{FrameState, ObjectSample};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppConfig {
    pub root: Option<PathBuf>,
    pub metrics_dir: Option<PathBuf>,
    pub present_mode: PresentModeRequest,
    pub force_no_adapter: bool,
    pub validation: bool,
}

/// Avec un `Driver`, `run` ne charge pas `data/`, ne crée ni `World` ni host (lot R0).
pub fn run(_cfg: AppConfig, _driver: Option<Box<dyn Driver>>) -> ExitCode {
    unimplemented!("lot R0")
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
