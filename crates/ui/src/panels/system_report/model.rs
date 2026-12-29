//! Modèle pur du tableau avant / après (EF-66) : tout déjà traduit et formaté, les astres qui changent d'abord.

use pandora_events::{BodyReport, SystemCause, SystemReport, Verdict, VerdictNote};
use pandora_i18n::keys::system as tx;
use pandora_i18n::{Arg, Catalog};

use super::values::{distance_text, host_text, orbit_text, temperature_text};
use super::words::{body_name, verdict_key, verdict_text, with_cluster_names};
use crate::format::{MISSING, fixed};
use crate::ui::UtcView;

/// Une ligne du tableau.
#[derive(Debug, Clone, PartialEq)]
pub struct SystemRow {
    pub name: String,
    pub verdict: String,
    pub host: String,
    pub distance: String,
    /// `a` et `e`.
    pub orbit: String,
    /// Tous les éléments.
    pub orbit_full: String,
    pub temperature: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SystemTable {
    /// Période couverte, pour le rapport à la demande (celui d'un événement a déjà sa date).
    pub heading: Option<String>,
    pub rows: Vec<SystemRow>,
    /// Astéroïdes et autres petits corps, en nombre par verdict.
    pub counted: Option<String>,
    pub notes: Vec<String>,
    pub footer: String,
}

/// 0 : le verdict change ; 1 : présent, mais autre chose a changé ; 2 : présent.
fn rank(row: &BodyReport) -> u8 {
    if row.verdict != Verdict::Present {
        0
    } else if row.remnant.is_some()
        || row.note == Some(VerdictNote::NowOrbitsStar)
        || row.before.is_none()
    {
        1
    } else {
        2
    }
}

fn row(body: &BodyReport, catalog: &Catalog) -> SystemRow {
    SystemRow {
        name: body_name(&body.body, catalog),
        verdict: verdict_text(body, catalog),
        host: host_text(body, catalog),
        distance: distance_text(body, catalog),
        orbit: orbit_text(body, false, catalog),
        orbit_full: orbit_text(body, true, catalog),
        temperature: temperature_text(body, catalog),
    }
}

fn counted(report: &SystemReport, catalog: &Catalog) -> Option<String> {
    // Les présents en dernier : ce qui a changé d'abord.
    let list: Vec<String> = report
        .counted
        .iter()
        .filter(|(_, n)| **n > 0)
        .map(|(verdict, n)| {
            let word = catalog.tr(verdict_key(*verdict), &[]);
            let count = fixed(f64::from(*n), 0, catalog.lang());
            catalog.tr(
                tx::COUNT,
                &[("verdict", Arg::Str(&word)), ("count", Arg::Str(&count))],
            )
        })
        .collect();
    (!list.is_empty()).then(|| catalog.tr(tx::COUNTED, &[("list", Arg::Str(&list.join(" · ")))]))
}

/// Borne de période : la seconde suffit (la colonne est une date, pas une mesure).
fn to_the_second(t_tdb_s: f64, utc_of: fn(f64) -> Option<UtcView>) -> String {
    utc_of(t_tdb_s).map_or_else(
        || MISSING.to_owned(),
        |u| {
            format!(
                "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
                u.year,
                u.month,
                u.day,
                u.hour,
                u.minute,
                u.second.floor() as u32
            )
        },
    )
}

/// Le tableau de `report`, dans la langue de `catalog`.
pub fn model(
    report: &SystemReport,
    catalog: &Catalog,
    utc_of: fn(f64) -> Option<UtcView>,
) -> SystemTable {
    let report = &with_cluster_names(report, catalog);
    let on_demand = report.cause == SystemCause::OnDemand;
    let mut bodies: Vec<&BodyReport> = report.bodies.iter().collect();
    bodies.sort_by_key(|b| rank(b));
    let date = |t| to_the_second(t, utc_of);
    let mut notes = vec![catalog.tr(tx::TEMPERATURE_NOTE, &[])];
    if report.bodies.iter().any(|b| b.remnant.is_some()) {
        notes.push(catalog.tr(tx::TEMPERATURE_SUPERNOVA, &[]));
    }
    let footer = if on_demand {
        tx::FOOTER_NOW
    } else {
        tx::FOOTER
    };
    SystemTable {
        heading: on_demand.then(|| {
            let (from, to) = (date(report.from_tdb_s), date(report.to_tdb_s));
            catalog.tr(
                tx::SPAN,
                &[("from", Arg::Str(&from)), ("to", Arg::Str(&to))],
            )
        }),
        rows: bodies.into_iter().map(|b| row(b, catalog)).collect(),
        counted: counted(report, catalog),
        notes,
        footer: catalog.tr(footer, &[]),
    }
}
