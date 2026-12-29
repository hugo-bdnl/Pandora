//! Panneaux egui et commandes UI (lots U2 à U4). Ne dépend ni de `world` ni de `sim`.
#![forbid(unsafe_code)]
#![allow(clippy::disallowed_methods)] // hors chemin déterministe (clippy.toml)

pub mod advance;
pub mod command;
pub mod creator;
pub mod demo;
pub mod disruption;
pub mod event_index;
pub mod events_view;
pub mod format;
pub mod map_coverage;
pub mod marker_labels;
pub mod names;
pub mod panels;
pub mod planet_mass;
pub mod remnant;
pub mod supernova;
pub mod ui;
pub mod visitor;

pub use advance::{AdvanceFeed, AdvanceProgress, Estimates, Wait};
pub use command::{ScaleMode, UiCommand};
pub use disruption::{DisruptionFeed, Forecast, ForecastError, ForecastView};
pub use event_index::EventIndex;
pub use events_view::{
    DateInput, EventLimits, EventStatusesView, SkipView, SpawnKindView, SpawnPreset,
};
pub use map_coverage::{MapCoverage, MapCoverages};
pub use marker_labels::MarkerAnchor;
pub use names::{BodyNames, MoonNames, body_names, moon_names};
pub use planet_mass::{PlanetMass, PlanetMasses, planet_masses};
pub use supernova::{Request as SupernovaRequest, SupernovaFeed};
pub use ui::{FileView, HostNoticeView, NoticeSeverity, StarView, Ui, UiView, UtcView};
pub use visitor::{
    VisitorAnswer, VisitorAssessment, VisitorCentre, VisitorDraft, VisitorEntry, VisitorRefusal,
};

#[cfg(test)]
mod tests {
    #[test]
    fn module_placeholder() {}
}
