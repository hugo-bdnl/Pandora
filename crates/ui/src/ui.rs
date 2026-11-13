//! Point d'entrée de l'UI : `Ui::frame` (lots U2 à U4).

use pandora_data::StarRecord;
use pandora_events::Report;
use pandora_i18n::Catalog;
use pandora_model::{
    CategoryRegistry, MessageKey, ObjectStore, Region, SelectedState, Selection, SourceTable,
};
use pandora_navigation::CameraModeRequest;

use crate::command::{ScaleMode, UiCommand};

/// Étoile sélectionnée : source via `record.source` (EF-44).
#[derive(Debug, Clone, Copy)]
pub struct StarView<'a> {
    pub record: &'a StarRecord,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoticeSeverity {
    Info,
    Warning,
    Error,
}

/// Construit par `app` depuis `HostNotice`.
#[derive(Debug, Clone, PartialEq)]
pub struct HostNoticeView {
    pub key: MessageKey,
    pub args: Vec<(String, String)>,
    pub severity: NoticeSeverity,
    pub report: Option<Report>,
}

pub struct UiView<'a> {
    pub objects: &'a ObjectStore,
    pub regions: &'a [Region],
    pub sources: &'a SourceTable,
    pub categories: &'a CategoryRegistry,
    pub t_tdb_s: f64,
    pub warp_s_per_s: f64,
    pub paused: bool,
    pub scale_mode: ScaleMode,
    pub camera_mode: CameraModeRequest,
    pub selected: Option<Selection>,
    pub selected_state: Option<&'a SelectedState>,
    pub selected_star: Option<StarView<'a>>,
    pub notices: &'a [HostNoticeView],
    pub credits_markdown: &'a str,
}

/// `Catalog`, état des panneaux.
pub struct Ui {
    catalog: Catalog,
}

impl Ui {
    pub fn new(catalog: Catalog) -> Self {
        // bouchon U1g, remplacé par U2
        Self { catalog }
    }

    pub fn frame(&mut self, ctx: &egui::Context, view: &UiView<'_>) -> Vec<UiCommand> {
        // bouchon U1g, remplacé par U2
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
