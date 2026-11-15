//! Vue des événements des tests de l'interface (lot U3a) : journal vide, limites nulles, aucun préréglage. Les lots
//! U3c à U3f y ajoutent des journaux et des limites réalistes sans toucher à `support/mod.rs`.

use pandora_events::EventLog;
use pandora_ui::{DateInput, EventLimits, EventStatusesView, SpawnPreset};

#[derive(Default)]
pub struct EventsFixture {
    pub log: EventLog,
    pub statuses: EventStatusesView,
    pub limits: EventLimits,
    pub presets: Vec<SpawnPreset>,
}

/// Lecture de date factice : tout texte est « mal formé ».
pub fn no_date(_text: &str) -> DateInput {
    DateInput::Format
}
