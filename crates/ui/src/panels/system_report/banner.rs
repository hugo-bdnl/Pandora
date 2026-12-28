//! Ligne du bandeau d'un rapport qui porte un tableau (TX-38) et regroupement des répétitions (D75).

use std::collections::BTreeMap;

use pandora_events::{EventEnvelope, SystemReport};
use pandora_i18n::keys::{system as tx, ui};
use pandora_i18n::{Arg, Catalog};
use pandora_model::{EventId, MessageKey};

use super::words::{body_list, body_name, event_key};
use crate::event_index::{EventIndex, KIND_IMPACT};
use crate::names::party_name;
use crate::panels::events::journal;
use crate::panels::notices::{NoticeRow, severity_label};
use crate::ui::{HostNoticeView, NoticeSeverity, UiView};

/// Deux notices de même groupe n'en font qu'une ligne : même événement, mêmes astres.
type Group = (&'static str, Vec<u64>);

fn group_of(notice: &HostNoticeView) -> Option<(EventId, Group)> {
    let system = notice.report.as_ref()?.system.as_ref()?;
    let subjects = system.subjects.iter().map(|b| b.id.0).collect();
    Some((notice.event?, (event_key(system), subjects)))
}

/// Répétitions parmi les notices affichées (D75).
pub(crate) struct Repeats<'a> {
    last: BTreeMap<Group, usize>,
    cases: BTreeMap<Group, Vec<&'a HostNoticeView>>,
}

impl<'a> Repeats<'a> {
    pub(crate) fn of(notices: &[HostNoticeView], shown: &[usize]) -> Self {
        let last = shown
            .iter()
            .filter_map(|&i| Some((group_of(&notices[i])?.1, i)))
            .collect();
        Self {
            last,
            cases: BTreeMap::new(),
        }
    }

    /// `None` : pas de tableau. Sinon l'événement et, au dernier cas du groupe seulement, tous ses cas.
    pub(crate) fn take(
        &mut self,
        at: usize,
        notice: &'a HostNoticeView,
    ) -> Option<(EventId, Option<Vec<&'a HostNoticeView>>)> {
        let (event, group) = group_of(notice)?;
        let cases = self.cases.entry(group.clone()).or_default();
        cases.push(notice);
        let done = (self.last.get(&group) == Some(&at)).then(|| cases.clone());
        Some((event, done))
    }
}

/// Les deux astres d'une fusion, le perdu puis le survivant : l'événement d'impact les nomme.
fn merged_pair(
    report: &SystemReport,
    envelope: Option<&EventEnvelope>,
    view: &UiView<'_>,
    catalog: &Catalog,
) -> Option<String> {
    let envelope = envelope.filter(|e| e.kind.0 == KIND_IMPACT)?;
    let name = |field: &str| {
        let id = envelope.payload.get(field)?.as_u64()?;
        let row = report.bodies.iter().find(|b| b.body.id.0 == id);
        Some(row.map_or_else(
            || party_name(view, catalog, id),
            |b| body_name(&b.body, catalog),
        ))
    };
    let (lost, kept) = (name("projectile")?, name("target")?);
    Some(catalog.tr(
        ui::JOURNAL_OBJECT_PAIR,
        &[("first", Arg::Str(&lost)), ("second", Arg::Str(&kept))],
    ))
}

/// TX-38.
pub(crate) fn text(
    report: &SystemReport,
    envelope: Option<&EventEnvelope>,
    view: &UiView<'_>,
    catalog: &Catalog,
) -> String {
    let key = event_key(report);
    let event = catalog.tr(key, &[]);
    let body = (key == tx::EVENT_MERGER)
        .then(|| merged_pair(report, envelope, view, catalog))
        .flatten()
        .unwrap_or_else(|| body_list(&report.subjects, catalog));
    catalog.tr(
        tx::BANNER,
        &[
            ("event", Arg::Str(&event)),
            ("body", Arg::Str(&body)),
            ("released", Arg::Int(i64::from(report.released_count()))),
            ("broken", Arg::Int(i64::from(report.broken_count()))),
        ],
    )
}

fn warnings_of(notice: &HostNoticeView) -> impl Iterator<Item = &MessageKey> {
    notice.report.iter().flat_map(|r| r.warnings.iter())
}

/// La ligne du dernier cas, pour tous : la gravité la plus haute et les avertissements de chacun, puis, s'il y en a
/// plusieurs, leur nombre et la date du dernier, comptés au journal (D75).
pub(crate) fn repeated_row(
    cases: &[&HostNoticeView],
    mut row: NoticeRow,
    index: &EventIndex,
    view: &UiView<'_>,
    catalog: &Catalog,
) -> NoticeRow {
    let mut said: Vec<&MessageKey> = warnings_of(&row.notice).collect();
    let mut added = Vec::new();
    for warning in cases.iter().flat_map(|n| warnings_of(n)) {
        if !said.contains(&warning) {
            said.push(warning);
            added.push(catalog.tr(&warning.0, &[]));
        }
    }
    if !said.is_empty() && row.severity == NoticeSeverity::Info {
        row.severity = NoticeSeverity::Warning;
        row.severity_label = severity_label(&row.severity, catalog);
    }
    for warning in added {
        row.text = format!("{} {warning}", row.text);
    }
    row.members = cases.iter().map(|n| (*n).clone()).collect();
    let id = row.notice.event;
    let logged: Vec<f64> = id
        .map_or(&[][..], |id| index.same_object(id))
        .iter()
        .filter(|(t, e)| *t <= view.t_tdb_s && !view.event_statuses.skipped.contains_key(e))
        .map(|(t, _)| *t)
        .collect();
    let count = cases.len().max(logged.len());
    if count < 2 {
        return row;
    }
    let epoch = logged
        .last()
        .copied()
        .or_else(|| Some(index.get(id?)?.epoch_tdb_s))
        .unwrap_or(view.t_tdb_s);
    let date = journal::utc_text(view, epoch);
    let count = i64::try_from(count).unwrap_or(i64::MAX);
    row.text = catalog.tr(
        tx::REPEATED,
        &[
            ("text", Arg::Str(&row.text)),
            ("count", Arg::Int(count)),
            ("date", Arg::Str(&date)),
        ],
    );
    row
}
