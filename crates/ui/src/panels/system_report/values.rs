//! Valeurs avant et après d'une ligne (EVA § 4) : hôte, distance, orbite, température, toujours avec leur unité.
//! Aucune différence d'éléments n'est calculée ; une valeur absente s'écrit « — » ou dit pourquoi.

use pandora_events::{BodyReport, BodyValues, Elements, Motion, Temperature};
use pandora_i18n::keys::system as tx;
use pandora_i18n::{Arg, Catalog};

use super::words::body_list;
use crate::format::{AU_M, DisplayUnit, MISSING, fixed, format_value};

/// Sous cette longueur (0,01 au), une distance se lit en km.
const SHORT_LENGTH_M: f64 = 0.01 * AU_M;
const DAY_S: f64 = 86_400.0;
/// Année julienne, s.
const YEAR_S: f64 = 365.25 * DAY_S;
const ECCENTRICITY_DECIMALS: usize = 4;
const MAX_DECIMALS: usize = 16;

fn length(value_m: f64, catalog: &Catalog) -> String {
    let unit = if value_m.abs() < SHORT_LENGTH_M {
        DisplayUnit::Km
    } else {
        DisplayUnit::Au
    };
    format_value(value_m, unit, catalog.lang())
}

/// Jours ou années, au choix de l'appelant : une paire avant / après garde la même unité.
fn period(value_s: f64, in_years: bool, catalog: &Catalog) -> String {
    if !value_s.is_finite() {
        return MISSING.to_owned();
    }
    let (key, value) = if in_years {
        (tx::YEARS, value_s / YEAR_S)
    } else {
        (tx::DAYS, value_s / DAY_S)
    };
    // Trois chiffres significatifs sous 1, deux décimales sous 10, une au-delà (les années gardent deux sous 100).
    let decimals = match value {
        v if v >= 10.0 => 1,
        v if v >= 1.0 || v <= 0.0 => 2,
        v => (2.0 - v.log10().floor()).min(MAX_DECIMALS as f64) as usize,
    };
    let scale = 10_f64.powi(decimals as i32);
    // Le pluriel suit la valeur affichée : « 1,99 an », « 2,00 ans ».
    let count = ((value * scale).round() / scale).floor() as i64;
    let value = fixed(value, decimals, catalog.lang());
    catalog.tr(
        key,
        &[("value", Arg::Str(&value)), ("count", Arg::Int(count))],
    )
}

/// Quatre décimales, davantage près de 1 : une ellipse ne s'écrit jamais « 1,0000 ».
fn eccentricity(value: f64, catalog: &Catalog) -> String {
    let mut decimals = ECCENTRICITY_DECIMALS;
    while value < 1.0 && decimals < MAX_DECIMALS && format!("{value:.decimals$}").starts_with('1') {
        decimals += 1;
    }
    number(value, decimals, catalog)
}

/// L'une des deux périodes dépasse une année.
fn periods_in_years(row: &BodyReport) -> bool {
    [&row.before, &row.after]
        .into_iter()
        .flatten()
        .any(|v| matches!(&v.motion, Motion::Bound(el) if el.period_s >= YEAR_S))
}

fn number(value: f64, decimals: usize, catalog: &Catalog) -> String {
    if value.is_finite() {
        fixed(value, decimals, catalog.lang())
    } else {
        MISSING.to_owned()
    }
}

fn speed(value_m_per_s: f64, catalog: &Catalog) -> String {
    format_value(value_m_per_s, DisplayUnit::KmPerS, catalog.lang())
}

/// Ce qui est commun aux deux instants d'une ligne.
#[derive(Clone, Copy)]
struct Shown {
    all: bool,
    in_years: bool,
}

/// `(symbole, valeur)` des éléments : `a` et `e` toujours, `i`, `P` et `q` à la demande. Les symboles sont les mêmes
/// dans les deux langues, comme les unités.
fn elements(el: &Elements, shown: Shown, catalog: &Catalog) -> Vec<(&'static str, String)> {
    let mut out = vec![
        ("a", length(el.semi_major_axis_m, catalog)),
        ("e", eccentricity(el.eccentricity, catalog)),
    ];
    if shown.all {
        let inclination = format_value(el.inclination_rad, DisplayUnit::Deg, catalog.lang());
        out.push(("i", inclination));
        out.push(("P", period(el.period_s, shown.in_years, catalog)));
        out.push(("q", length(el.periapsis_m, catalog)));
    }
    out
}

fn motion_text(values: Option<&BodyValues>, shown: Shown, catalog: &Catalog) -> String {
    let speed_line = |key, v| catalog.tr(key, &[("speed", Arg::Str(&speed(v, catalog)))]);
    match values.map(|v| &v.motion) {
        Some(Motion::Bound(el)) => elements(el, shown, catalog)
            .iter()
            .map(|(symbol, value)| format!("{symbol} {value}"))
            .collect::<Vec<_>>()
            .join(" · "),
        // La « référence » de `v∞` est nommée avec elle : ce n'est pas un hôte.
        Some(Motion::Unbound { v_inf_m_per_s }) => {
            match values.map(|v| v.host.as_slice()).unwrap_or_default() {
                [] => speed_line(tx::UNBOUND, *v_inf_m_per_s),
                reference => catalog.tr(
                    tx::UNBOUND_FROM,
                    &[
                        ("speed", Arg::Str(&speed(*v_inf_m_per_s, catalog))),
                        ("body", Arg::Str(&body_list(reference, catalog))),
                    ],
                ),
            }
        }
        Some(Motion::VanishedStar {
            speed_m_per_s,
            host: _,
        }) => speed_line(tx::VANISHED_STAR, *speed_m_per_s),
        Some(Motion::NotComputed) => catalog.tr(tx::ORBIT_NOT_COMPUTED, &[]),
        Some(Motion::None) | None => MISSING.to_owned(),
    }
}

/// Même hôte et deux ellipses : un élément par ligne, « avant → après ». Sinon les deux mouvements, l'un sous l'autre.
pub(super) fn orbit_text(row: &BodyReport, all: bool, catalog: &Catalog) -> String {
    let (before, after) = (row.before.as_ref(), row.after.as_ref());
    let shown = Shown {
        all,
        in_years: periods_in_years(row),
    };
    if let (Some(Motion::Bound(a)), Some(Motion::Bound(b))) =
        (before.map(|v| &v.motion), after.map(|v| &v.motion))
        && row.same_host()
    {
        return elements(a, shown, catalog)
            .iter()
            .zip(elements(b, shown, catalog))
            .map(|((symbol, was), (_, is))| {
                let value = format!("{was} → {is}");
                catalog.tr(
                    tx::ELEMENT,
                    &[("symbol", Arg::Str(symbol)), ("value", Arg::Str(&value))],
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
    }
    let (was, is) = (
        motion_text(before, shown, catalog),
        motion_text(after, shown, catalog),
    );
    if was == MISSING && is == MISSING {
        return was;
    }
    let line = |key, value: &str| catalog.tr(key, &[("value", Arg::Str(value))]);
    format!("{}\n{}", line(tx::BEFORE, &was), line(tx::AFTER, &is))
}

fn pair(row: &BodyReport, value: impl Fn(&BodyValues) -> String) -> (String, String) {
    let shown = |v: &Option<BodyValues>| v.as_ref().map_or_else(|| MISSING.to_owned(), &value);
    (shown(&row.before), shown(&row.after))
}

fn arrow((was, is): (String, String)) -> String {
    format!("{was} → {is}")
}

fn is_unbound(values: &BodyValues) -> bool {
    matches!(values.motion, Motion::Unbound { .. })
}

/// Un seul nom quand l'hôte n'a pas changé, sinon les deux. Un astre non lié ne tourne autour de rien : « — ».
pub(super) fn host_text(row: &BodyReport, catalog: &Catalog) -> String {
    let (was, is) = pair(row, |v| {
        if is_unbound(v) {
            MISSING.to_owned()
        } else {
            body_list(&v.host, catalog)
        }
    });
    let left = [&row.before, &row.after]
        .into_iter()
        .flatten()
        .any(is_unbound);
    if (row.same_host() && !left) || (was == MISSING && is == MISSING) {
        return was;
    }
    arrow((was, is))
}

pub(super) fn distance_text(row: &BodyReport, catalog: &Catalog) -> String {
    arrow(pair(row, |v| {
        v.distance_m
            .map_or_else(|| MISSING.to_owned(), |d| length(d, catalog))
    }))
}

pub(super) fn temperature_text(row: &BodyReport, catalog: &Catalog) -> String {
    arrow(pair(row, |v| match v.temperature {
        Temperature::Equilibrium(k) | Temperature::Effective(k) => {
            format_value(k, DisplayUnit::K, catalog.lang())
        }
        Temperature::NoLuminousStar => catalog.tr(tx::TEMPERATURE_NOT_COMPUTED, &[]),
        Temperature::NoAlbedo => catalog.tr(tx::TEMPERATURE_UNAVAILABLE, &[]),
        Temperature::NoEmission => catalog.tr(tx::TEMPERATURE_NO_EMISSION, &[]),
    }))
}
