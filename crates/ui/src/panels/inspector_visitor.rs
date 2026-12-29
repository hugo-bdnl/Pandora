//! Fiche d'un visiteur interstellaire (CA-247, CA-249, CA-250) : TX-55 à TX-57, TX-60, TX-64 (ou TX-35), TX-67 et TX-68.
//! Les valeurs viennent des propriétés de l'objet ; l'incertitude, de la fonction de `data`.

use pandora_data::visitors::{FIRST_VISITOR_OBJECT_ID, position_uncertainty_m};
use pandora_events::{is_real_visitor, visitor as keys_v};
use pandora_i18n::keys::{events as ev, ui, visitor as tx};
use pandora_i18n::{Arg, Catalog};
use pandora_model::{Fidelity, Object, PropertyKey, Provenance};

use crate::format::{plain_number, scientific};
use crate::panels::inspector::InspectorModel;
use crate::panels::precision::system_modified;
use crate::ui::UiView;
use crate::visitor::{Flyby, is_invented};

/// Chiffres significatifs d'une accélération et de son incertitude.
const ACCELERATION_DIGITS: usize = 3;
/// Une date du JPL, minuit TDB, se lit la veille en UTC : une heure de marge donne son jour.
const DAY_MARGIN_S: f64 = 3_600.0;
const DAY_S: f64 = 86_400.0;
const KM_M: f64 = 1_000.0;

fn value(object: &Object, key: &str) -> Option<f64> {
    object
        .properties
        .get(&PropertyKey::new(key))
        .map(|q| q.value_si)
}

/// `AAAA-MM-JJ`.
fn day_text(t_tdb_s: f64, view: &UiView<'_>) -> Option<String> {
    let u = (view.utc_of)(t_tdb_s + DAY_MARGIN_S)?;
    Some(format!("{:04}-{:02}-{:02}", u.year, u.month, u.day))
}

fn analytic(view: &UiView<'_>, object: &Object) -> bool {
    view.regions
        .iter()
        .any(|r| r.id == object.region && r.fidelity == Fidelity::Analytic)
}

/// TX-55 : solution, date, accélération et incertitude.
fn solution_line(object: &Object, view: &UiView<'_>, catalog: &Catalog) -> Option<String> {
    let unit = catalog.tr(tx::ACCELERATION_UNIT, &[]);
    let acceleration = |key| {
        let text = scientific(value(object, key)?, ACCELERATION_DIGITS, catalog.lang());
        Some(format!("{text} {unit}"))
    };
    let (a, s) = (
        acceleration(keys_v::NONGRAV_A1)?,
        acceleration(keys_v::NONGRAV_SIGMA_A1)?,
    );
    let number = plain_number(value(object, keys_v::SOLUTION_NUMBER)?, 0, catalog.lang());
    let date = day_text(value(object, keys_v::SOLUTION_DATE)?, view)?;
    Some(catalog.tr(
        tx::SOLUTION,
        &[
            ("number", Arg::Str(&number)),
            ("date", Arg::Str(&date)),
            ("a", Arg::Str(&a)),
            ("s", Arg::Str(&s)),
        ],
    ))
}

/// Hors de l'arc observé (TX-57).
fn outside_arc(object: &Object, t_tdb_s: f64) -> bool {
    let first = value(object, keys_v::OBSERVED_FIRST);
    let last = value(object, keys_v::OBSERVED_LAST);
    first
        .zip(last)
        .is_some_and(|(first, last)| t_tdb_s < first || t_tdb_s > last + DAY_S)
}

/// Loin du passage : TX-64, ou TX-35 quand le système est modifié. `None` à dix ans du passage ou moins.
fn uncertainty_line(object: &Object, view: &UiView<'_>, catalog: &Catalog) -> Option<String> {
    let delta = position_uncertainty_m(
        view.t_tdb_s,
        value(object, keys_v::PASSAGE_TIME)?,
        value(object, keys_v::UNCERTAINTY_RATE)?,
    )?;
    if system_modified(view) {
        return Some(catalog.tr(ui::PRECISION_MODIFIED, &[]));
    }
    let km = format!("{} km", plain_number(delta / KM_M, 0, catalog.lang()));
    Some(catalog.tr(tx::ESTIMATED_POSITION, &[("delta", Arg::Str(&km))]))
}

fn real_lines(object: &Object, view: &UiView<'_>, catalog: &Catalog) -> Vec<String> {
    let mut lines: Vec<String> = solution_line(object, view, catalog).into_iter().collect();
    // 1I est le premier des données.
    if object.id.0 == FIRST_VISITOR_OBJECT_ID {
        lines.push(catalog.tr(tx::DEBATED, &[]));
    }
    if outside_arc(object, view.t_tdb_s) {
        lines.push(catalog.tr(tx::RECOMPUTED, &[]));
    }
    if analytic(view, object) {
        lines.push(catalog.tr(ev::WARNING_FIDELITY_NON_GRAVITY, &[]));
    } else {
        lines.extend(uncertainty_line(object, view, catalog));
    }
    lines
}

/// Complète la fiche si l'objet est un visiteur, réel ou inventé ; la rend inchangée sinon.
pub(crate) fn complete(
    model: InspectorModel,
    view: &UiView<'_>,
    object: &Object,
    catalog: &Catalog,
) -> InspectorModel {
    let real = is_real_visitor(object);
    if !real && !is_invented(view, object.id) {
        return model;
    }
    let mut lines = Vec::new();
    // « Non lié au Soleil » ne vaut plus, sans calcul, pour un état qu'un événement a réécrit.
    if object.region.0 == 0 && !matches!(object.state_provenance, Provenance::Modified { .. }) {
        lines.push(catalog.tr(tx::UNBOUND, &[]));
    }
    let mut flyby = None;
    if real {
        lines.extend(real_lines(object, view, catalog));
        flyby = value(object, keys_v::PASSAGE_TIME).map(|passage_tdb_s| Flyby {
            id: object.id,
            passage_tdb_s,
        });
    } else if analytic(view, object) {
        lines.push(catalog.tr(ev::VISITOR_NOT_MODELLED, &[]));
    }
    InspectorModel {
        category: catalog.tr(tx::CATEGORY, &[]),
        visitor: lines,
        flyby,
        flyby_label: catalog.tr(tx::VIEW_FLYBY, &[]),
        ..model
    }
}
