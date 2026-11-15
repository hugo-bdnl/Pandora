//! Vue des événements pour l'interface (lot U3). U3a : cache vide, limites provisoires et lecture de date ; U3d y
//! branche la vue du journal de l'hôte, les limites de `content` et les préréglages (plan U3 § 2.2 : `product.rs` n'est
//! plus modifié ensuite).

use pandora_data::DataSet;
use pandora_events::EventLog;
use pandora_ui::{DateInput, EventLimits, EventStatusesView, SpawnPreset};
use pandora_world::{HostHandle, HostNotice};

use pandora_i18n::keys::ui as ui_keys;

use crate::dispatch::resolve_date;

/// Ce que `UiView` emprunte chaque image : journal, statuts, limites, préréglages. Valeurs remplacées, jamais mutées.
#[derive(Debug, Default)]
pub struct EventsCache {
    pub log: EventLog,
    pub statuses: EventStatusesView,
    pub limits: EventLimits,
    pub presets: Vec<SpawnPreset>,
}

impl EventsCache {
    /// Rafraîchit la vue après les notices de l'image (U3d : relecture de `HostHandle::events`, au plus 4 fois par
    /// seconde et après une notice d'événement ; limites et préréglages tirés de `content` et de `data`). U3a : inchangé.
    pub fn refreshed(self, _host: &HostHandle, _data: &DataSet, _notices: &[HostNotice]) -> Self {
        self
    }
}

/// Date UTC saisie vers un instant TDB, avec les règles de `JumpUtc` (`dispatch::resolve_date`).
pub fn tdb_of_text(text: &str) -> DateInput {
    let notice = match resolve_date(text) {
        Ok(t) => return DateInput::Tdb(t),
        Err(notice) => notice,
    };
    let arg = |name: &str| {
        notice
            .args
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.clone())
            .unwrap_or_default()
    };
    match notice.key.0.as_ref() {
        ui_keys::DATE_FORMAT => DateInput::Format,
        ui_keys::DATE_OUT_OF_RANGE => DateInput::OutOfRange {
            min: arg("min"),
            max: arg("max"),
        },
        _ => DateInput::Invalid,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_cache_is_an_empty_journal() {
        let cache = EventsCache::default();
        assert!(cache.log.is_empty() && cache.presets.is_empty());
        assert!(cache.statuses.skipped.is_empty());
    }

    #[test]
    fn tdb_of_text_follows_the_jump_rules() {
        assert!(matches!(
            tdb_of_text("2026-01-01 00:00:00"),
            DateInput::Tdb(t) if t.is_finite()
        ));
        assert_eq!(tdb_of_text("demain"), DateInput::Format);
        assert_eq!(tdb_of_text("2026-02-30 00:00:00"), DateInput::Invalid);
        assert!(matches!(
            tdb_of_text("2100-01-01 00:00:00"),
            DateInput::OutOfRange { .. }
        ));
    }
}
