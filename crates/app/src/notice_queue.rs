//! La file des notices du bandeau, et le chemin d'une notice de l'hôte vers l'interface.

use std::collections::BTreeSet;

use pandora_events::EventLog;
use pandora_model::EventId;
use pandora_ui::{HostNoticeView, Ui};
use pandora_world::HostNotice;

use crate::advance_host::AdvanceHost;
use crate::product::notice_view;
use crate::system_report::{self, is_catalog_impact};

/// Nombre de notices gardées.
pub const MAX_NOTICES: usize = 64;

/// Ce qui quitte la file d'abord, puis, à rang égal, la plus ancienne.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Keep {
    /// Impact d'un corps du catalogue (rapport et « événement appliqué ») : le bandeau le dit par astre touché.
    CatalogImpact,
    Other,
    /// Rapport à tableau.
    Table,
}

fn trim(queue: &mut Vec<HostNoticeView>, log: &EventLog) {
    if queue.len() <= MAX_NOTICES {
        return;
    }
    let queued: BTreeSet<EventId> = queue.iter().filter_map(|n| n.event).collect();
    let catalog: BTreeSet<EventId> = log
        .iter()
        .filter(|e| queued.contains(&e.id) && is_catalog_impact(e))
        .map(|e| e.id)
        .collect();
    let keep = |n: &HostNoticeView| {
        if n.report.as_ref().is_some_and(|r| r.system.is_some()) {
            Keep::Table
        } else if n.event.is_some_and(|id| catalog.contains(&id)) {
            Keep::CatalogImpact
        } else {
            Keep::Other
        }
    };
    while queue.len() > MAX_NOTICES {
        let Some((at, _)) = queue.iter().enumerate().min_by_key(|(_, n)| keep(n)) else {
            return;
        };
        queue.remove(at);
    }
}

/// Ajoute au bandeau, `MAX_NOTICES` au plus. Les rapports sont rangés par l'interface dès maintenant : une rafale plus
/// longue que la file n'en perd aucun.
pub fn enqueue(
    ui: &mut Ui,
    queue: &mut Vec<HostNoticeView>,
    new: impl IntoIterator<Item = HostNoticeView>,
    log: &EventLog,
) {
    for notice in new {
        if let (Some(event), Some(report)) = (notice.event, &notice.report) {
            ui.hold_report(event, report);
        }
        queue.push(notice);
    }
    trim(queue, log);
}

/// Une notice de l'hôte, précédée des messages de fichier `files` qu'elle a produits.
pub fn route(
    ui: &mut Ui,
    advance: &mut AdvanceHost,
    queue: &mut Vec<HostNoticeView>,
    log: &EventLog,
    files: Vec<HostNoticeView>,
    notice: &HostNotice,
) {
    system_report::deliver(ui, notice);
    let view = advance.receive(notice, notice_view(notice.clone()), log);
    enqueue(ui, queue, files.into_iter().chain(view), log);
}

#[cfg(test)]
#[path = "notice_queue_tests.rs"]
mod tests;
