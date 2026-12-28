//! Astéroïdes et comètes du catalogue absorbés par un astre (une étoile créée dans la ceinture en prend des centaines) :
//! une ligne de bandeau par astre touché, tirée de l'index du journal, à la place d'un rapport par impact. Sur le modèle
//! des lignes de lunes : une nouvelle absorption fait revenir une ligne fermée.

use pandora_i18n::keys::ui;
use pandora_i18n::{Arg, Catalog};
use pandora_model::MessageKey;

use crate::event_index::EventIndex;
use crate::names::{is_moon, shown_name};
use crate::panels::events::journal;
use crate::panels::notices::{NoticeRow, ReportOffer};
use crate::ui::{HostNoticeView, NoticeSeverity, UiView};

/// Les absorptions d'un astre jusqu'à la date affichée.
pub(super) struct Absorbed {
    target: u64,
    count: usize,
    pub(super) last_epoch_tdb_s: f64,
    last: pandora_model::EventId,
}

impl Absorbed {
    /// Identité de la ligne pour la fermeture.
    pub(super) fn notice(&self) -> HostNoticeView {
        HostNoticeView {
            key: MessageKey::from_static(ui::NOTICE_CATALOG_ABSORBED),
            args: vec![
                ("body".to_owned(), self.target.to_string()),
                ("count".to_owned(), self.count.to_string()),
                ("last_tdb_s".to_owned(), self.last_epoch_tdb_s.to_string()),
            ],
            severity: NoticeSeverity::Warning,
            report: None,
            event: None,
        }
    }

    pub(super) fn row(&self, view: &UiView<'_>, catalog: &Catalog) -> NoticeRow {
        let notice = self.notice();
        let body = shown_name(view, catalog, self.target);
        let date = journal::utc_text(view, self.last_epoch_tdb_s);
        let text = catalog.tr(
            ui::NOTICE_CATALOG_ABSORBED,
            &[
                ("body", Arg::Str(&body)),
                (
                    "count",
                    Arg::Int(i64::try_from(self.count).unwrap_or(i64::MAX)),
                ),
                ("date", Arg::Str(&date)),
            ],
        );
        NoticeRow {
            members: vec![notice.clone()],
            notice,
            severity: NoticeSeverity::Warning,
            severity_label: catalog.tr(ui::NOTICE_WARNING, &[]),
            text,
            detail: None,
            confirm: None,
            report: Some(ReportOffer {
                label: catalog.tr(ui::NOTICE_VIEW_REPORT, &[]),
                event: self.last,
            }),
            goto: None,
            advance: Vec::new(),
        }
    }
}

/// Les astres touchés à la date affichée. Coût : une recherche dichotomique par astre, pas de parcours du journal. Une
/// lune a déjà sa ligne de collision.
pub(super) fn groups(view: &UiView<'_>, index: &EventIndex) -> Vec<Absorbed> {
    index
        .absorbing_bodies()
        .filter(|target| !is_moon(view, *target))
        .filter_map(|target| {
            let (count, last_epoch_tdb_s, last) = index.absorbed_until(target, view.t_tdb_s)?;
            Some(Absorbed {
                target,
                count,
                last_epoch_tdb_s,
                last,
            })
        })
        .collect()
}
