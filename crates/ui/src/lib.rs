//! Panneaux egui et commandes UI (lots U2 à U4). Ne dépend ni de `world` ni de `sim`.
#![forbid(unsafe_code)]
#![allow(clippy::disallowed_methods)] // hors chemin déterministe (clippy.toml)

pub mod command;
pub mod format;
pub mod names;
pub mod panels;
// Bouchon de `Ui::frame` (U1g) : l'assemblage des panneaux est au lot U2e, qui retirera cet `allow`.
#[allow(dead_code, unused_variables)]
pub mod ui;

pub use command::{ScaleMode, UiCommand};
pub use ui::{HostNoticeView, NoticeSeverity, StarView, Ui, UiView, UtcView};

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
