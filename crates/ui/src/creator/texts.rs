//! Textes communs au formulaire et au panneau du créateur : nombres, noms des grandeurs, marques. Une seule écriture par
//! texte du § 6, pour que le formulaire et le panneau disent la même chose (CA-188).

use pandora_i18n::keys::{creator as tx, ui};
use pandora_i18n::{Arg, Catalog, Lang};
use pandora_model::{ObjectId, keys};

use crate::format::{MISSING, plain_number, scientific};
use crate::names::display_name;
use crate::ui::UiView;

use super::aid;

use super::units::{DAY_S, YEAR_S};

/// 0 °C en K (définition SI).
const CELSIUS_ZERO_K: f64 = 273.15;

/// Chiffres significatifs d'une valeur du créateur.
const VALUE_DIGITS: i32 = 4;
/// Chiffres significatifs d'un débit (TX-09, TX-21).
const RATE_DIGITS: i32 = 2;
/// Au-delà (ou sous l'inverse), notation scientifique.
const PLAIN_MAX: f64 = 1.0e6;
const PLAIN_MIN: f64 = 1.0e-3;
const HOUR_S: f64 = 3_600.0;
const MINUTE_S: f64 = 60.0;

fn decimals(value: f64, digits: i32) -> usize {
    let exponent = value.abs().log10().floor() as i32;
    usize::try_from((digits - 1 - exponent).max(0)).unwrap_or(0)
}

/// Valeur lisible à 4 chiffres significatifs.
pub fn value_text(value: f64, lang: Lang) -> String {
    if !value.is_finite() {
        return MISSING.to_owned();
    }
    if value == 0.0 {
        return "0".to_owned();
    }
    if (PLAIN_MIN..PLAIN_MAX).contains(&value.abs()) {
        plain_number(value, decimals(value, VALUE_DIGITS), lang)
    } else {
        scientific(value, VALUE_DIGITS as usize, lang)
    }
}

/// Débit d'au moins ce nombre d'années par seconde : il s'écrit en années.
const YEARS_FROM: f64 = 0.1;

/// Débit (donné en années simulées par seconde) à 2 chiffres significatifs, dans les unités du curseur de vitesse :
/// années, puis jours, heures, minutes ou secondes, la plus grande dont la valeur atteint 1.
pub fn rate_text(years_per_s: f64, catalog: &Catalog) -> String {
    if !years_per_s.is_finite() {
        return MISSING.to_owned();
    }
    let s_per_s = years_per_s * YEAR_S;
    let (key, unit_s) = if years_per_s >= YEARS_FROM {
        (ui::WARP_YEAR, YEAR_S)
    } else if s_per_s >= DAY_S {
        (ui::WARP_DAY, DAY_S)
    } else if s_per_s >= HOUR_S {
        (ui::WARP_HOUR, HOUR_S)
    } else if s_per_s >= MINUTE_S {
        (ui::WARP_MIN, MINUTE_S)
    } else {
        (ui::WARP_S, 1.0)
    };
    let value = s_per_s / unit_s;
    let lang = catalog.lang();
    let number = if value == 0.0 {
        "0".to_owned()
    } else if (PLAIN_MIN..PLAIN_MAX).contains(&value) {
        plain_number(value, decimals(value, RATE_DIGITS), lang)
    } else {
        scientific(value, RATE_DIGITS as usize, lang)
    };
    catalog.tr(key, &[("value", Arg::Str(&number))])
}

/// TX-21 : « Vitesse réelle : … » pour une vitesse tenue en s simulées par seconde.
pub fn actual_speed(s_per_s: f64, catalog: &Catalog) -> String {
    let rate = rate_text(s_per_s / YEAR_S, catalog);
    catalog.tr(tx::TX21_ACTUAL_SPEED, &[("rate", Arg::Str(&rate))])
}

/// TX-09.
pub fn slowdown(years_per_s: f64, catalog: &Catalog) -> String {
    let rate = rate_text(years_per_s, catalog);
    catalog.tr(tx::TX09_SLOWDOWN, &[("rate", Arg::Str(&rate))])
}

/// Nom d'une grandeur dans la langue courante ; la clé brute pour une grandeur inconnue.
pub fn quantity_name(key: &str, catalog: &Catalog) -> String {
    let message = match key {
        keys::RADIUS => tx::RADIUS,
        keys::EFFECTIVE_TEMPERATURE => tx::TEMPERATURE,
        keys::BOND_ALBEDO => tx::ALBEDO,
        keys::ROTATION_PERIOD => tx::ROTATION,
        keys::OBLIQUITY => tx::OBLIQUITY,
        keys::LUMINOSITY => tx::LUMINOSITY,
        _ => return key.to_owned(),
    };
    catalog.tr(message, &[])
}

/// Nom affiché d'un objet, `#id` s'il a disparu.
pub fn name_of(view: &UiView<'_>, catalog: &Catalog, id: ObjectId) -> String {
    view.objects
        .get(id)
        .map_or_else(|| format!("#{}", id.0), |o| display_name(o, catalog))
}

/// TX-03 pour des entrées hors modèle d'autres astres : « rayon de Alpha, … ».
pub fn from_off_model_inputs(
    inputs: &[(ObjectId, String)],
    view: &UiView<'_>,
    catalog: &Catalog,
) -> Option<String> {
    if inputs.is_empty() {
        return None;
    }
    let list = inputs
        .iter()
        .map(|(id, key)| {
            catalog.tr(
                tx::INPUT_OF,
                &[
                    (
                        "field",
                        Arg::Str(&quantity_name(key, catalog).to_lowercase()),
                    ),
                    ("name", Arg::Str(&name_of(view, catalog, *id))),
                ],
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    Some(from_off_model(&list, catalog))
}

/// TX-03.
pub fn from_off_model(values: &str, catalog: &Catalog) -> String {
    catalog.tr(tx::TX03_FROM_OFF_MODEL, &[("value", Arg::Str(values))])
}

/// TX-15, en K puis en °C : « — » sans étoile.
pub fn equilibrium(temperature_k: Option<f64>, catalog: &Catalog) -> String {
    let lang = catalog.lang();
    let text = temperature_k.map_or_else(|| MISSING.to_owned(), |t| plain_number(t, 0, lang));
    let celsius = temperature_k.map_or_else(
        || MISSING.to_owned(),
        |t| aid::number(t - CELSIUS_ZERO_K, aid::TEMPERATURE_DIGITS, lang),
    );
    catalog.tr(
        tx::TX15_EQUILIBRIUM,
        &[
            ("temperature", Arg::Str(&text)),
            ("celsius", Arg::Str(&celsius)),
        ],
    )
}

/// Badge « dérivé », modèle et entrées d'une température d'équilibre (CA-190).
pub fn equilibrium_origin(catalog: &Catalog) -> (String, String) {
    let model = catalog.tr(tx::MODEL_EQUILIBRIUM, &[]);
    let inputs = catalog.tr(tx::INPUTS_EQUILIBRIUM, &[]);
    let detail = catalog.tr(
        ui::DETAIL_DERIVED,
        &[("model", Arg::Str(&model)), ("inputs", Arg::Str(&inputs))],
    );
    (catalog.tr(ui::BADGE_DERIVED, &[]), detail)
}
