//! Mots du rapport de système : noms des astres, hôtes, cause et verdicts (TX-39, EVA § 4). Aucun littéral affiché.

use std::collections::BTreeSet;

use pandora_events::{
    BodyRef, BodyReport, BodyValues, Remnant, SystemCause, SystemReport, Verdict, VerdictNote,
};
use pandora_i18n::keys::{system as tx, ui};
use pandora_i18n::{Arg, Catalog};
use pandora_model::ObjectId;

use crate::format::{MISSING, translate_if_known};
use crate::names::{cluster_name, fragment_of, second_cluster_name};

/// Catégorie d'un amas (`content::categories::debris_cluster`).
const DEBRIS_CLUSTER: &str = "debris_cluster";

/// Nom d'un astre tel qu'il était : traduit s'il vient des données, sinon celui que l'utilisateur lui a donné.
pub(super) fn body_name(body: &BodyRef, catalog: &Catalog) -> String {
    // Le second amas porte le nom de l'astre rompu : il le dit (le premier garde le nom de l'astre au rapport, qui le
    // juge « rompu »).
    if let Some(of) = fragment_of(body.id.0) {
        return second_cluster_name(catalog, of, &body.name);
    }
    if body.horizons_id.is_some()
        && let Some(name) =
            translate_if_known(catalog, &format!("body-{}", body.name.to_lowercase()))
    {
        return name;
    }
    body.name.clone()
}

/// `report` avec le nom d'amas sur tout astre déjà rompu avant lui, en ligne comme en hôte (EF-65 (4)). Celui que ce rapport
/// juge « rompu » garde le nom de l'astre.
pub(super) fn with_cluster_names(report: &SystemReport, catalog: &Catalog) -> SystemReport {
    let clusters: BTreeSet<ObjectId> = report
        .bodies
        .iter()
        .filter(|b| b.category.0 == DEBRIS_CLUSTER && b.verdict != Verdict::Disrupted)
        .map(|b| b.body.id)
        .filter(|id| fragment_of(id.0).is_none())
        .collect();
    let named = |body: &BodyRef| {
        if !clusters.contains(&body.id) {
            return body.clone();
        }
        BodyRef {
            id: body.id,
            name: cluster_name(catalog, &body_name(body, catalog), false),
            horizons_id: None,
        }
    };
    let values = |v: &Option<BodyValues>| {
        v.as_ref().map(|v| BodyValues {
            host: v.host.iter().map(named).collect(),
            ..v.clone()
        })
    };
    let bodies = report
        .bodies
        .iter()
        .map(|b| BodyReport {
            body: named(&b.body),
            before: values(&b.before),
            after: values(&b.after),
            ..b.clone()
        })
        .collect();
    SystemReport {
        bodies,
        ..report.clone()
    }
}

/// « A », « A et B », « A, B, C » ; « — » sans astre.
pub(super) fn body_list(bodies: &[BodyRef], catalog: &Catalog) -> String {
    let names: Vec<String> = bodies.iter().map(|b| body_name(b, catalog)).collect();
    match names.as_slice() {
        [] => MISSING.to_owned(),
        [first, second] => catalog.tr(
            ui::JOURNAL_OBJECT_PAIR,
            &[("first", Arg::Str(first)), ("second", Arg::Str(second))],
        ),
        all => all.join(", "),
    }
}

/// Nom de l'événement au bandeau (TX-38). Une étoile perdue par fusion n'est jamais dite « supprimée » (EVA § 4).
pub(super) fn event_key(report: &SystemReport) -> &'static str {
    let merged = || report.bodies.iter().any(|b| b.verdict == Verdict::Absorbed);
    match report.cause {
        SystemCause::Supernova => tx::EVENT_SUPERNOVA,
        SystemCause::Disruption => tx::EVENT_DISRUPTION,
        SystemCause::StarAdded => tx::EVENT_STAR_ADDED,
        SystemCause::StarRemoved if merged() => tx::EVENT_MERGER,
        SystemCause::StarRemoved => tx::EVENT_STAR_REMOVED,
        SystemCause::OnDemand => tx::TITLE,
    }
}

pub(super) fn verdict_key(verdict: Verdict) -> &'static str {
    match verdict {
        Verdict::Absorbed => tx::ABSORBED,
        Verdict::Destroyed => tx::DESTROYED,
        Verdict::Removed => tx::REMOVED,
        Verdict::Disrupted => tx::DISRUPTED,
        Verdict::Released => tx::RELEASED,
        Verdict::Present => tx::PRESENT,
    }
}

/// Les textes composés d'EVA § 4, repris tels quels.
fn whole_key(verdict: Verdict, note: VerdictNote) -> Option<&'static str> {
    match (verdict, note) {
        (Verdict::Released, VerdictNote::ReleasedWithPlanet) => Some(tx::RELEASED_WITH_PLANET),
        (Verdict::Present, VerdictNote::NowOrbitsStar) => Some(tx::NOW_ORBITS_STAR),
        (Verdict::Present, VerdictNote::AlreadyUnbound) => Some(tx::ALREADY_UNBOUND),
        (Verdict::Present, VerdictNote::NoCompanionLeft) => Some(tx::NO_COMPANION),
        _ => None,
    }
}

fn note_key(note: VerdictNote) -> &'static str {
    match note {
        VerdictNote::ReleasedWithPlanet => tx::NOTE_WITH_PLANET,
        VerdictNote::NowOrbitsStar => tx::NOTE_NOW_ORBITS_STAR,
        VerdictNote::AlreadyUnbound => tx::NOTE_ALREADY_UNBOUND,
        VerdictNote::NoCompanionLeft => tx::NOTE_NO_COMPANION,
    }
}

/// Verdict, précision et nature du reste, une information par ligne.
pub(super) fn verdict_text(row: &BodyReport, catalog: &Catalog) -> String {
    let whole = row.note.and_then(|n| whole_key(row.verdict, n));
    let mut lines = vec![match whole {
        // Les textes à virgule passent à la ligne : la colonne reste étroite.
        Some(key) => catalog.tr(key, &[]).replace(", ", ",\n"),
        None if row.verdict == Verdict::Disrupted && row.also_released => {
            catalog.tr(tx::DISRUPTED_RELEASED, &[])
        }
        None => catalog.tr(verdict_key(row.verdict), &[]),
    }];
    if let Some(note) = row.note
        && whole.is_none()
    {
        lines.push(catalog.tr(note_key(note), &[]));
    }
    if let Some(remnant) = row.remnant {
        let key = match remnant {
            Remnant::NeutronStar => tx::NEUTRON_STAR,
            Remnant::BlackHole => tx::BLACK_HOLE,
        };
        lines.push(catalog.tr(key, &[]));
    }
    lines.join("\n")
}
