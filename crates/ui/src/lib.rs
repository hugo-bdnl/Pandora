//! Panneaux egui et commandes UI (lots U2 à U4). Ne dépend ni de `world` ni de `sim`.
#![forbid(unsafe_code)]
#![allow(clippy::disallowed_methods)] // hors chemin déterministe (clippy.toml)
#![allow(
    dead_code,
    unused_variables,
    unreachable_code,
    clippy::diverging_sub_expression
)] // squelette L0 : corps `unimplemented!()`, à retirer par le lot propriétaire

pub mod command;
pub mod format;
pub mod panels;
pub mod ui;

pub use command::{ScaleMode, UiCommand};
pub use ui::{HostNoticeView, NoticeSeverity, StarView, Ui, UiView, UtcView};

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
