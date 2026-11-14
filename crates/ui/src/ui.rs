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

/// Date civile UTC (A-5), convertie par `app` (`world::tdb_s_to_utc`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UtcView {
    pub year: i32,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: f64,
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
    /// `HostHandle::earliest_tdb_s` : plus ancien instant de `Rewind`.
    pub earliest_tdb_s: f64,
    /// Instant présenté borné par l'hôte (simulation en retard).
    pub clamped: bool,
    /// Dernier `Progress`, `None` hors recalcul.
    pub replay_fraction: Option<f64>,
    /// `state_of` : état à la date présentée (`true`) ou dernier publié.
    pub selected_state_exact: bool,
    /// Conversion TDB vers UTC fournie par `app`.
    pub utc_of: fn(f64) -> Option<UtcView>,
    /// `G` (m3 kg-1 s-2) : masse = GM / G.
    pub g_m3_per_kg_s2: f64,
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
