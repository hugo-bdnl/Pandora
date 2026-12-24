//! Modèle pur du rapport (EF-26 à EF-29b, EF-44) : titre, lignes (libellé, valeur avec unité, badge, détail) et
//! mentions, tout déjà traduit. Les nombres sont formatés par `format` ; aucun littéral n'est écrit ici.

use pandora_events::{EventEnvelope, Report};
use pandora_i18n::keys::ui;
use pandora_i18n::{Arg, Catalog};
use pandora_model::{BadgeKind, EventId, ObjectId};

use crate::event_index::KIND_IMPACT;
use crate::format::{DetailCtx, badge, detail, display_unit_of, format_value};
use crate::names::{display_name, party_name};
use crate::panels::events::journal::utc_text;
use crate::ui::UiView;

/// Une grandeur du rapport.
#[derive(Debug, Clone, PartialEq)]
pub struct ReportRow {
    pub label: String,
    /// Valeur et unité.
    pub value: String,
    pub kind: BadgeKind,
    pub badge: String,
    /// Détail de l'origine (modèle, source), déplié à la demande.
    pub detail: String,
}

/// Le rapport d'un événement, prêt à dessiner.
#[derive(Debug, Clone, PartialEq)]
pub struct ReportModel {
    pub event: EventId,
    pub title: String,
    /// « Événement n, le … UTC ».
    pub heading: String,
    /// Rapport d'impact : qui a percuté quoi.
    pub parties: Option<String>,
    pub rows: Vec<ReportRow>,
    pub warnings: Vec<String>,
}

/// « Projectile : …, cible : … » d'un événement d'impact. L'enveloppe est passée par l'appelant : le bandeau ne relit
/// pas le journal pour les autres événements.
pub(crate) fn parties(
    envelope: &EventEnvelope,
    view: &UiView<'_>,
    catalog: &Catalog,
) -> Option<String> {
    if envelope.kind.0 != KIND_IMPACT {
        return None;
    }
    let name = |field: &str| {
        let id = envelope.payload.get(field)?.as_u64()?;
        Some(party_name(view, catalog, id))
    };
    let (projectile, target) = (name("projectile")?, name("target")?);
    Some(catalog.tr(
        ui::REPORT_PARTIES,
        &[
            ("projectile", Arg::Str(&projectile)),
            ("target", Arg::Str(&target)),
        ],
    ))
}

/// Modèle du rapport `report` de l'événement `event`, à la date et dans la langue de `view` et `catalog`.
pub fn model(event: EventId, report: &Report, view: &UiView<'_>, catalog: &Catalog) -> ReportModel {
    let name_of = |id: ObjectId| {
        view.objects
            .get(id)
            .map_or_else(|| format!("#{}", id.0), |o| display_name(o, catalog))
    };
    let ctx = DetailCtx {
        sources: view.sources,
        catalog,
        utc_of: view.utc_of,
        name_of: &name_of,
        anchor_tdb_s: None,
        g_m3_per_kg_s2: None,
    };
    let lang = catalog.lang();
    let rows = report
        .items
        .iter()
        .map(|(key, q)| ReportRow {
            label: catalog.tr(&key.0, &[]),
            value: format_value(q.value_si, display_unit_of(q.unit, &key.0), lang),
            kind: q.provenance.badge(),
            badge: catalog.tr(badge(&q.provenance), &[]),
            detail: detail(&q.provenance, &ctx),
        })
        .collect();
    let date = view.event_log.get(event).map_or_else(
        || crate::format::MISSING.to_owned(),
        |e| utc_text(view, e.epoch_tdb_s),
    );
    // Même numéro que le journal et le bandeau : le rang au journal ; l'identifiant brut si l'événement n'y est plus.
    let shown_number = view
        .event_log
        .iter()
        .position(|e| e.id == event)
        .map_or(event.0, |i| i as u64 + 1);
    let shown_number = i64::try_from(shown_number).unwrap_or(i64::MAX);
    ReportModel {
        event,
        // Une création se titre comme au journal (« Création : astéroïde »).
        title: catalog.tr(
            view.event_log
                .get(event)
                .and_then(crate::panels::events::journal::creation_key)
                .unwrap_or(&report.title.0),
            &[],
        ),
        heading: catalog.tr(
            ui::REPORT_EVENT,
            &[("event", Arg::Int(shown_number)), ("date", Arg::Str(&date))],
        ),
        parties: view
            .event_log
            .get(event)
            .and_then(|e| parties(e, view, catalog)),
        rows,
        warnings: report
            .warnings
            .iter()
            .map(|w| catalog.tr(&w.0, &[]))
            .collect(),
    }
}
