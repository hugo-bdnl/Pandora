//! Panneaux egui et commandes UI (lots U2 à U4). Ne dépend ni de `world` ni de `sim`.
#![forbid(unsafe_code)]
#![allow(clippy::disallowed_methods)] // hors chemin déterministe (clippy.toml)

pub mod command;
pub mod format;
pub mod names;
pub mod panels;
pub mod ui;

pub use command::{ScaleMode, UiCommand};
pub use ui::{HostNoticeView, NoticeSeverity, StarView, Ui, UiView, UtcView};

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
