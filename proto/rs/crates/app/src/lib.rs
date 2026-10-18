//! Application `pandora-proto` : fenêtre, caméra, UI, scénarios (spec § 4.3). Squelette L0.
#![forbid(unsafe_code)]
#![allow(clippy::disallowed_methods)]

pub mod body_source;
pub mod camera;
pub mod cli;
pub mod metrics;
pub mod orientation;
pub mod scenario;
pub mod sim_clock;
pub mod ui;
pub mod window;
