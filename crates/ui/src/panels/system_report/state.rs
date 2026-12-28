//! Tableau mis en forme une fois (à l'ouverture, ou au changement de langue), et rapport à la demande.

use std::sync::Arc;

use pandora_events::SystemReport;
use pandora_i18n::{Catalog, Lang};
use pandora_model::EventId;

use super::model::{SystemTable, model};
use crate::event_index::EventIndex;
use crate::ui::{UiView, UtcView};

/// Ce que le rapport à la demande couvrait quand il est apparu, et la dernière date affichée.
#[derive(Debug, PartialEq)]
struct Watch {
    t_tdb_s: f64,
    covered: Vec<EventId>,
}

/// État des tableaux : le dernier mis en forme, et le rapport à la demande affiché.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct SystemState {
    built: Option<(Arc<SystemReport>, Lang, Arc<SystemTable>)>,
    builds: u32,
    pub on_demand: Option<Arc<SystemReport>>,
    watch: Option<Watch>,
    pub all_elements: bool,
}

impl SystemState {
    pub(crate) fn builds(&self) -> u32 {
        self.builds
    }

    pub(crate) fn open_on_demand(&mut self, report: Arc<SystemReport>) {
        self.on_demand = Some(report);
        self.watch = None;
    }

    /// Faux après un retour arrière avant la fin du rapport, ou quand un événement couvert est annulé ou ignoré. La fin
    /// peut être en avance sur la date affichée : seul un recul de celle-ci compte.
    pub(crate) fn still_true(
        &mut self,
        report: &SystemReport,
        view: &UiView<'_>,
        index: &EventIndex,
    ) -> bool {
        let t = view.t_tdb_s;
        let skipped = &view.event_statuses.skipped;
        let watch = self.watch.get_or_insert_with(|| Watch {
            t_tdb_s: t,
            covered: index
                .iter()
                .filter(|(id, e)| e.epoch_tdb_s <= report.to_tdb_s && !skipped.contains_key(id))
                .map(|(id, _)| id)
                .collect(),
        });
        let rewound = t < watch.t_tdb_s && t < report.to_tdb_s;
        watch.t_tdb_s = t;
        !rewound
            && watch
                .covered
                .iter()
                .all(|id| index.contains(*id) && !skipped.contains_key(id))
    }

    pub(crate) fn table(
        &mut self,
        report: &Arc<SystemReport>,
        catalog: &Catalog,
        utc_of: fn(f64) -> Option<UtcView>,
    ) -> Arc<SystemTable> {
        let lang = catalog.lang();
        if let Some((held, l, table)) = &self.built
            && *l == lang
            && Arc::ptr_eq(held, report)
        {
            return Arc::clone(table);
        }
        let table = Arc::new(model(report, catalog, utc_of));
        self.builds += 1;
        self.built = Some((Arc::clone(report), lang, Arc::clone(&table)));
        table
    }
}
