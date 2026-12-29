//! Application : démarrage, fenêtre, boucle, pont `FrameState` -> `RenderFrame`, dispatch des commandes UI.
//! Câblé entièrement en R0 sur les stubs du contrat (ADR-0017).
#![forbid(unsafe_code)]
#![allow(clippy::disallowed_methods)] // hors chemin déterministe (clippy.toml)

use std::path::PathBuf;
use std::process::ExitCode;

pub mod advance_host;
pub mod bridge;
pub mod cli;
pub mod creator_eval;
pub mod creator_host;
pub mod creator_preview;
pub mod dispatch;
pub mod disruption_host;
pub mod driver;
pub mod e21_scene;
pub mod file_dialog;
pub mod light_time;
pub mod load_scene;
pub mod messages;
pub mod metrics;
pub mod nav_input;
pub mod notice_queue;
pub mod orientation;
pub mod paths;
pub mod phase_log;
pub mod png;
pub mod preview_bridge;
pub mod product;
pub mod product_camera;
pub mod product_events;
pub mod product_file;
pub mod product_ui;
pub mod shell;
pub mod sky;
pub mod supernova_host;
pub mod surfaces;
pub mod survivor;
pub mod system_report;
pub mod unmapped;
pub mod visitor_eval;
pub mod visitor_line;
pub mod visitor_scene;

pub use driver::{Driver, DriverContext, DriverFrame, DriverInfo};
pub use pandora_model::emission::{TEMPERATURE_SUN_NOMINAL_K, luminosity_w};
pub use pandora_model::{CategoryId, Emission, ObjectId, RenderHint};
pub use pandora_render::PresentModeRequest;
pub use pandora_world::{FrameState, ObjectSample};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppConfig {
    pub root: Option<PathBuf>,
    pub metrics_dir: Option<PathBuf>,
    pub present_mode: PresentModeRequest,
    pub force_no_adapter: bool,
    pub validation: bool,
    /// `--load-scene` : mode de mesure ENF-26 (300 corps massifs et 10^4 masses-tests, `load_scene.rs`). Faux : produit inchangé.
    pub load_scene: bool,
    /// `--e21-scene` : banc d'entrée d'E2.1 (CA-169, `e21_scene.rs`). `None` : produit inchangé.
    pub e21_scene: Option<e21_scene::E21Variant>,
}

/// Avec un `Driver`, `run` ne charge pas `data/`, ne crée ni `World` ni host (lot R0). Code de sortie : 0 si le run
/// (ou la session) s'est terminé normalement, 1 sur toute erreur (déjà signalée par boîte de dialogue ou `stderr`).
pub fn run(cfg: AppConfig, driver: Option<Box<dyn Driver>>) -> ExitCode {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."));
    let code = shell::run_with(cfg, driver, &pandora_win_dialog::show, &exe_dir);
    ExitCode::from(u8::try_from(code).unwrap_or(1))
}
