//! Nombres, unités, badges de provenance et leur détail (lot U2c, EF-44, ENF-24, ADR-0012, ADR-0016 point 4).
//!
//! Les nombres sont formatés ici, pas par Fluent : séparateurs selon la langue (U+202F et virgule en français,
//! virgule et point en anglais). Les symboles d'unité (kg, km, km/s, au) sont les mêmes dans les deux langues.

use pandora_i18n::keys::{creator as tx, ui};
use pandora_i18n::{Arg, Catalog, Lang};
use pandora_model::{
    BadgeKind, ModelId, ObjectId, Original, Provenance, SourceTable, StateVector, Unit,
};

use crate::ui::UtcView;

/// Valeur absente ou non finie.
pub(crate) const MISSING: &str = "—";
/// Unité astronomique, m (UAI 2012, résolution B2 : valeur exacte).
pub(crate) const AU_M: f64 = 149_597_870_700.0;

const GROUP_FR: &str = "\u{202f}";
const SUPERSCRIPT_DIGITS: [char; 10] = ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'];
const MASS_DIGITS: usize = 4;
const DISTANCE_DIGITS: usize = 6;

/// Unité d'affichage d'une grandeur (A-6, EF-44).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayUnit {
    Kg,
    Km,
    Au,
    KmPerS,
    /// A-26 : joule (énergies d'un rapport d'impact).
    J,
    /// A-26 : énergie en tonnes de TNT, depuis une valeur en kg de TNT.
    TntKg,
    /// A-26 : mètre sous 10 km, kilomètre au-delà.
    M,
    M3,
    JPerKg,
    KgM2PerS,
    /// Radian affiché en degrés.
    Deg,
    W,
    K,
    /// Grandeur sans unité d'affichage propre : notation scientifique.
    Plain,
}

/// Seuil de passage du mètre au kilomètre pour [`DisplayUnit::M`], m.
const KM_THRESHOLD_M: f64 = 10_000.0;
/// Chiffres significatifs d'une grandeur de rapport.
const REPORT_DIGITS: usize = 3;
/// Un kilogramme de TNT par kilogramme : la tonne vaut 1 000 kg.
const KG_PER_TONNE: f64 = 1_000.0;
const DEG_PER_RAD: f64 = 180.0 / std::f64::consts::PI;
/// Clés de rapport dont la longueur est toujours en km (distance de marée, limite de Roche).
const KM_KEYS: [&str; 2] = ["tidal-distance", "roche-fluid-limit"];
const TNT_KEY: &str = "impact-energy-tnt";

fn separators(lang: Lang) -> (&'static str, char) {
    match lang {
        Lang::En => (",", '.'),
        Lang::Fr => (GROUP_FR, ','),
    }
}

/// Regroupe par milliers la partie entière (sans signe) d'un nombre déjà formaté en `.`.
fn localize(plain: &str, lang: Lang) -> String {
    let (group, decimal) = separators(lang);
    let (int_part, frac_part) = match plain.split_once('.') {
        Some((i, f)) => (i, Some(f)),
        None => (plain, None),
    };
    let mut out = String::with_capacity(plain.len() + 4);
    for (i, digit) in int_part.chars().enumerate() {
        if i > 0 && (int_part.len() - i) % 3 == 0 {
            out.push_str(group);
        }
        out.push(digit);
    }
    if let Some(frac) = frac_part {
        out.push(decimal);
        out.push_str(frac);
    }
    out
}

fn sign_and_body(value: f64, body: String, lang: Lang) -> String {
    let sign = if value.is_sign_negative() && value != 0.0 {
        "-"
    } else {
        ""
    };
    format!("{sign}{}", localize(&body, lang))
}

/// Notation fixe à `decimals` décimales.
pub(crate) fn fixed(value: f64, decimals: usize, lang: Lang) -> String {
    sign_and_body(value, format!("{:.decimals$}", value.abs()), lang)
}

/// Signe moins en exposant ; `Ui` ajoute aux polices d'egui celle qui en a le dessin (`install_superscript_font`).
const SUPERSCRIPT_MINUS: char = '\u{207b}';

/// Chiffres en exposant d'une valeur absolue d'exposant.
fn superscript(exponent: u32) -> String {
    let mut out = String::new();
    out.extend(
        exponent
            .to_string()
            .chars()
            .filter_map(|c| c.to_digit(10))
            .map(|d| SUPERSCRIPT_DIGITS[d as usize]),
    );
    out
}

/// Notation scientifique à `digits` chiffres significatifs : « 5,972 × 10²⁴ ». Valeur finie.
pub(crate) fn scientific(value: f64, digits: usize, lang: Lang) -> String {
    if value == 0.0 {
        return "0".to_owned();
    }
    let text = format!("{:.*e}", digits.saturating_sub(1), value.abs());
    let (mantissa, exponent) = text.split_once('e').unwrap_or((&text, "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    let mantissa = sign_and_body(value, mantissa.to_owned(), lang);
    match exponent {
        0 => mantissa,
        e if e < 0 => format!(
            "{mantissa} × 10{SUPERSCRIPT_MINUS}{}",
            superscript(e.unsigned_abs())
        ),
        e => format!("{mantissa} × 10{}", superscript(e.unsigned_abs())),
    }
}

/// Exposant décimal d'une valeur arrondie à `digits` chiffres significatifs.
fn rounded_exponent(value: f64, digits: usize) -> i32 {
    let text = format!("{:.*e}", digits.saturating_sub(1), value.abs());
    text.split_once('e')
        .and_then(|(_, e)| e.parse().ok())
        .unwrap_or(0)
}

fn unit_symbol(unit: DisplayUnit) -> &'static str {
    match unit {
        DisplayUnit::Kg => "kg",
        DisplayUnit::Km => "km",
        DisplayUnit::Au => "au",
        DisplayUnit::KmPerS => "km/s",
        DisplayUnit::J => "J",
        DisplayUnit::TntKg => "t TNT",
        DisplayUnit::M => "m",
        DisplayUnit::M3 => "m³",
        DisplayUnit::JPerKg => "J/kg",
        DisplayUnit::KgM2PerS => "kg·m²/s",
        DisplayUnit::Deg => "°",
        DisplayUnit::W => "W",
        DisplayUnit::K => "K",
        DisplayUnit::Plain => "",
    }
}

/// Affichage d'une grandeur de rapport selon son unité SI et sa clé (A-26) : une énergie en TNT est une masse en kg
/// qu'on lit en tonnes, et une distance de marée ou une limite de Roche s'écrit toujours en km.
pub fn display_unit_of(unit: Unit, key: &str) -> DisplayUnit {
    match unit {
        Unit::Kg if key == TNT_KEY => DisplayUnit::TntKg,
        Unit::Kg => DisplayUnit::Kg,
        Unit::M if KM_KEYS.contains(&key) => DisplayUnit::Km,
        Unit::M => DisplayUnit::M,
        Unit::MPerS => DisplayUnit::KmPerS,
        Unit::J => DisplayUnit::J,
        Unit::M3 => DisplayUnit::M3,
        Unit::JPerKg => DisplayUnit::JPerKg,
        Unit::KgM2PerS => DisplayUnit::KgM2PerS,
        Unit::Rad => DisplayUnit::Deg,
        Unit::W => DisplayUnit::W,
        Unit::K => DisplayUnit::K,
        _ => DisplayUnit::Plain,
    }
}

/// Valeur à `REPORT_DIGITS` chiffres significatifs en notation fixe (pas de décimale au-delà de 3 chiffres entiers).
pub(crate) fn significant(value: f64, digits: usize, lang: Lang) -> String {
    let exponent = rounded_exponent(value, digits);
    let decimals = (digits as i32 - 1 - exponent).max(0) as usize;
    // Plus de chiffres entiers que `digits` : l'arrondi porte aussi sur les unités.
    let beyond = exponent + 1 - digits as i32;
    let value = if beyond > 0 {
        let step = 10_f64.powi(beyond);
        (value / step).round() * step
    } else {
        value
    };
    fixed(value, decimals, lang)
}

fn significant_fixed(value: f64, lang: Lang) -> String {
    let exponent = rounded_exponent(value, REPORT_DIGITS);
    let decimals = (REPORT_DIGITS as i32 - 1 - exponent).max(0) as usize;
    fixed(value, decimals, lang)
}

/// Longueur en m sous 10 km, en km au-delà.
fn length_text(value_m: f64, lang: Lang) -> String {
    if value_m.abs() < KM_THRESHOLD_M {
        format!("{} m", significant_fixed(value_m, lang))
    } else {
        format!("{} km", significant_fixed(value_m / 1_000.0, lang))
    }
}

/// Rayon d'un corps : en m sous 1 km, à 3 chiffres significatifs au moins ; en km au-delà (2 décimales sous 10 km,
/// 1 ensuite). Valeur non finie ou nulle : comme `format_value` en km.
pub fn radius_text(value_m: f64, lang: Lang) -> String {
    if !(value_m.is_finite() && value_m > 0.0) {
        return format_value(value_m, DisplayUnit::Km, lang);
    }
    // Exposant de la valeur arrondie : 999,6 m s'écrit « 1,00 km ».
    let exponent = rounded_exponent(value_m, REPORT_DIGITS);
    if exponent < 3 {
        let decimals = (REPORT_DIGITS as i32 - 1 - exponent).max(0) as usize;
        format!("{} m", fixed(value_m, decimals, lang))
    } else if exponent < 4 {
        format!("{} km", fixed(value_m / 1_000.0, 2, lang))
    } else {
        format_value(value_m, DisplayUnit::Km, lang)
    }
}

/// Formate une valeur SI dans l'unité d'affichage `unit` (A-6) : masse en kg (4 chiffres significatifs, notation
/// scientifique), rayon en km (1 décimale), vitesse en km/s (3 décimales), distance en au (6 chiffres significatifs).
/// Valeur non finie : « — ».
pub fn format_value(value_si: f64, unit: DisplayUnit, lang: Lang) -> String {
    if !value_si.is_finite() {
        return MISSING.to_owned();
    }
    let number = match unit {
        DisplayUnit::M => return length_text(value_si, lang),
        DisplayUnit::Deg => return format!("{}°", fixed(value_si * DEG_PER_RAD, 1, lang)),
        DisplayUnit::K => fixed(value_si, 0, lang),
        DisplayUnit::TntKg => scientific(value_si / KG_PER_TONNE, REPORT_DIGITS, lang),
        DisplayUnit::J
        | DisplayUnit::M3
        | DisplayUnit::JPerKg
        | DisplayUnit::KgM2PerS
        | DisplayUnit::Plain => scientific(value_si, REPORT_DIGITS, lang),
        DisplayUnit::W => scientific(value_si, MASS_DIGITS, lang),
        DisplayUnit::Kg => scientific(value_si, MASS_DIGITS, lang),
        DisplayUnit::Km => fixed(value_si / 1_000.0, 1, lang),
        DisplayUnit::KmPerS => fixed(value_si / 1_000.0, 3, lang),
        DisplayUnit::Au => {
            let au = value_si / AU_M;
            let exponent = rounded_exponent(au, DISTANCE_DIGITS);
            let decimals = (DISTANCE_DIGITS as i32 - 1 - exponent).max(0) as usize;
            fixed(au, decimals, lang)
        }
    };
    match unit_symbol(unit) {
        "" => number,
        symbol => format!("{number} {symbol}"),
    }
}

/// Clé du badge de provenance (A-6, EF-44).
pub fn badge(p: &Provenance) -> &'static str {
    // Spec 005 § 6 : une valeur fixée par l'utilisateur est « hors modèle », un rayon de planète hors domaine
    // « extrapolé » ; les autres provenances spéculatives gardent leur badge.
    if let Provenance::Speculative { reason, .. } = p {
        match reason.0.as_ref() {
            ui::PROVENANCE_REASON_OFF_MODEL => return tx::BADGE_OFF_MODEL,
            ui::PROVENANCE_REASON_PLANET_RADIUS_EXTRAPOLATED => return tx::BADGE_EXTRAPOLATED,
            _ => {}
        }
    }
    match p.badge() {
        BadgeKind::Real => ui::BADGE_REAL,
        BadgeKind::Derived => ui::BADGE_DERIVED,
        BadgeKind::Generated => ui::BADGE_GENERATED,
        BadgeKind::Created => ui::BADGE_CREATED,
        BadgeKind::Modified => ui::BADGE_MODIFIED,
        BadgeKind::Estimated => ui::BADGE_ESTIMATED,
        BadgeKind::Speculative => ui::BADGE_SPECULATIVE,
    }
}

/// Texte d'une clé, `None` si la clé n'existe pas dans la langue courante.
pub(crate) fn translate_if_known(catalog: &Catalog, key: &str) -> Option<String> {
    let text = catalog.tr(key, &[]);
    (text != format!("⟦{key}⟧")).then_some(text)
}

fn text(catalog: &Catalog, key: &str, args: &[(&str, &str)]) -> String {
    let args: Vec<(&str, Arg<'_>)> = args.iter().map(|(n, v)| (*n, Arg::Str(v))).collect();
    catalog.tr(key, &args)
}

/// Nom d'un modèle : `ui-model-<id>` si la clé existe, l'identifiant sinon.
pub(crate) fn model_label(catalog: &Catalog, model: &ModelId) -> String {
    translate_if_known(catalog, &format!("ui-model-{}", model.0)).unwrap_or_else(|| model.0.clone())
}

/// Nom d'une lune comprise dans une masse effective (`body-folded-<id Horizons>`), l'identifiant sinon.
pub(crate) fn folded_moon_name(catalog: &Catalog, horizons_id: &str) -> String {
    translate_if_known(catalog, &format!("body-folded-{horizons_id}"))
        .unwrap_or_else(|| horizons_id.to_owned())
}

/// Contexte d'écriture d'un détail de provenance.
#[derive(Clone, Copy)]
pub(crate) struct DetailCtx<'a> {
    pub sources: &'a SourceTable,
    pub catalog: &'a Catalog,
    pub utc_of: fn(f64) -> Option<UtcView>,
    /// Nom affiché d'un objet (entrée `Quantity` d'une provenance dérivée).
    pub name_of: &'a dyn Fn(ObjectId) -> String,
    /// Date TDB de l'ancre de l'état, pour les provenances d'état.
    pub anchor_tdb_s: Option<f64>,
    /// `G` : une valeur d'origine en m3/s2 (GM) est alors affichée en kg.
    pub g_m3_per_kg_s2: Option<f64>,
}

/// Détail de l'origine d'une valeur (A-6, ENF-24). Les entrées `Quantity` d'une provenance dérivée sont nommées par
/// leur numéro d'objet, et l'ancre d'un état dérivé est inconnue : l'inspecteur appelle [`detail`] avec ces données.
pub fn badge_detail(
    p: &Provenance,
    sources: &SourceTable,
    catalog: &Catalog,
    utc_of: fn(f64) -> Option<UtcView>,
) -> String {
    let name_of = |id: ObjectId| format!("#{}", id.0);
    detail(
        p,
        &DetailCtx {
            sources,
            catalog,
            utc_of,
            name_of: &name_of,
            anchor_tdb_s: None,
            g_m3_per_kg_s2: None,
        },
    )
}

/// Plus grande seconde écrite : jamais « 60.000000 » pour une seconde ordinaire arrondie vers le haut.
const MAX_WRITTEN_SECOND: f64 = 59.999_999;

/// Date UTC `AAAA-MM-JJ hh:mm:ss.ffffff` (microseconde), telle que le champ de saut la relit : une date tronquée à la
/// seconde pourrait précéder la date refusée et sortir de la plage ; `None` si la conversion échoue.
pub(crate) fn utc_text(t_tdb_s: f64, utc_of: fn(f64) -> Option<UtcView>) -> Option<String> {
    let u = utc_of(t_tdb_s)?;
    let second = if u.second < 60.0 {
        u.second.min(MAX_WRITTEN_SECOND)
    } else {
        u.second
    };
    Some(format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:09.6}",
        u.year, u.month, u.day, u.hour, u.minute, second
    ))
}

/// Date UTC à la seconde, suffixée « UTC » ; « — » si la conversion échoue.
pub(crate) fn shown_date(
    t_tdb_s: f64,
    utc_of: fn(f64) -> Option<UtcView>,
    catalog: &Catalog,
) -> String {
    match utc_of(t_tdb_s) {
        Some(u) => {
            let date = format!(
                "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
                u.year,
                u.month,
                u.day,
                u.hour,
                u.minute,
                u.second.floor() as u32
            );
            text(catalog, ui::TIME_SHOWN, &[("date", &date)])
        }
        None => MISSING.to_owned(),
    }
}

pub(crate) fn date_text(t_tdb_s: f64, ctx: &DetailCtx<'_>) -> String {
    shown_date(t_tdb_s, ctx.utc_of, ctx.catalog)
}

pub(crate) fn detail(p: &Provenance, ctx: &DetailCtx<'_>) -> String {
    match p {
        Provenance::Real { source } => source_text(*source, ctx),
        Provenance::Derived { model, inputs } => derived_text(model, inputs, ctx),
        Provenance::Generated {
            generator,
            version,
            seed,
        } => text(
            ctx.catalog,
            ui::DETAIL_GENERATED,
            &[
                ("generator", generator),
                ("version", &version.to_string()),
                ("seed", &seed.to_string()),
            ],
        ),
        Provenance::Created { event } => text(
            ctx.catalog,
            ui::DETAIL_CREATED,
            &[("event", &event.0.to_string())],
        ),
        Provenance::Modified { event, .. } => modified_text(p, event.0, ctx),
        Provenance::Estimated { model } => text(
            ctx.catalog,
            ui::DETAIL_ESTIMATED,
            &[("model", &model_label(ctx.catalog, model))],
        ),
        // « Hors modèle » n'emploie pas la phrase « hors domaine de validité » (spec 005 § 6).
        Provenance::Speculative { model, reason }
            if reason.0 == ui::PROVENANCE_REASON_OFF_MODEL =>
        {
            format!(
                "{} ({})",
                ctx.catalog.tr(tx::TX01_OFF_MODEL, &[]),
                model_label(ctx.catalog, model)
            )
        }
        Provenance::Speculative { model, reason }
            if reason.0 == ui::PROVENANCE_REASON_PLANET_RADIUS_EXTRAPOLATED =>
        {
            format!(
                "{} ({})",
                ctx.catalog.tr(tx::TX02_EXTRAPOLATED, &[]),
                model_label(ctx.catalog, model)
            )
        }
        Provenance::Speculative { model, reason } => {
            let reason = translate_if_known(ctx.catalog, &reason.0)
                .unwrap_or_else(|| reason.0.clone().into_owned());
            text(
                ctx.catalog,
                ui::DETAIL_SPECULATIVE,
                &[
                    ("model", &model_label(ctx.catalog, model)),
                    ("reason", &reason),
                ],
            )
        }
    }
}

fn source_text(id: pandora_model::SourceId, ctx: &DetailCtx<'_>) -> String {
    let Some(source) = ctx.sources.get(id) else {
        return MISSING.to_owned();
    };
    text(
        ctx.catalog,
        ui::DETAIL_REAL,
        &[
            ("citation", &source.citation),
            ("url", &source.url),
            ("date", &source.retrieved_utc),
            ("license", &source.licence),
        ],
    )
}

fn derived_text(
    model: &ModelId,
    inputs: &[pandora_model::DerivedInput],
    ctx: &DetailCtx<'_>,
) -> String {
    use pandora_model::DerivedInput;
    let mut quantities = Vec::new();
    let mut states = Vec::new();
    let mut value_sources = Vec::new();
    for input in inputs {
        match input {
            DerivedInput::Quantity(q) => quantities.push(text(
                ctx.catalog,
                ui::DETAIL_INPUT_QUANTITY,
                &[("name", &(ctx.name_of)(q.object)), ("quantity", &q.key.0)],
            )),
            DerivedInput::SourceState {
                epoch_tdb_s,
                source,
                ..
            } => {
                let anchor = ctx
                    .anchor_tdb_s
                    .map_or_else(|| MISSING.to_owned(), |a| date_text(a, ctx));
                let derived = text(
                    ctx.catalog,
                    ui::DETAIL_DERIVED_STATE,
                    &[
                        ("epoch", &date_text(*epoch_tdb_s, ctx)),
                        ("anchor", &anchor),
                    ],
                );
                states.push(format!("{derived} {}", source_text(*source, ctx)));
            }
            DerivedInput::SourceValue {
                name,
                value_si,
                unit,
                source,
            } => {
                let label = match name.as_str() {
                    "planet" => ctx.catalog.tr(ui::INPUT_PLANET_ALONE, &[]),
                    other => other
                        .strip_prefix("folded:")
                        .map_or_else(|| other.to_owned(), |id| folded_moon_name(ctx.catalog, id)),
                };
                quantities.push(text(
                    ctx.catalog,
                    ui::DETAIL_INPUT_VALUE,
                    &[
                        ("name", &label),
                        ("value", &quantity_text(*value_si, *unit, ctx)),
                    ],
                ));
                if !value_sources.contains(source) {
                    value_sources.push(*source);
                }
            }
            // Variante future (`DerivedInput` est non exhaustive) : rien de plus à dire que le modèle.
            _ => {}
        }
    }
    let mut parts = Vec::new();
    if !quantities.is_empty() || states.is_empty() {
        let list = if quantities.is_empty() {
            MISSING.to_owned()
        } else {
            quantities.join(", ")
        };
        parts.push(text(
            ctx.catalog,
            ui::DETAIL_DERIVED,
            &[
                ("model", &model_label(ctx.catalog, model)),
                ("inputs", &list),
            ],
        ));
    }
    parts.extend(states);
    parts.extend(value_sources.into_iter().map(|s| source_text(s, ctx)));
    parts.join(" ")
}

fn unit_suffix(unit: Unit) -> &'static str {
    match unit {
        Unit::M3PerS2 => " m³/s²",
        Unit::S => " s",
        Unit::K => " K",
        Unit::W => " W",
        Unit::J => " J",
        Unit::M3 => " m³",
        Unit::JPerKg => " J/kg",
        Unit::KgM2PerS => " kg m²/s",
        Unit::Rad => " rad",
        _ => "",
    }
}

fn quantity_text(value_si: f64, unit: Unit, ctx: &DetailCtx<'_>) -> String {
    let lang = ctx.catalog.lang();
    match (unit, ctx.g_m3_per_kg_s2) {
        (Unit::Kg, _) => format_value(value_si, DisplayUnit::Kg, lang),
        (Unit::M, _) => format_value(value_si, DisplayUnit::Km, lang),
        (Unit::MPerS, _) => format_value(value_si, DisplayUnit::KmPerS, lang),
        (Unit::M3PerS2, Some(g)) => format_value(value_si / g, DisplayUnit::Kg, lang),
        _ if value_si.is_finite() => {
            format!(
                "{}{}",
                scientific(value_si, MASS_DIGITS, lang),
                unit_suffix(unit)
            )
        }
        _ => MISSING.to_owned(),
    }
}

fn speed_of(state: &StateVector) -> f64 {
    let v = state.velocity_m_per_s;
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

/// Loi de recalcul (`rule`, ADR-0024) : le détail de sa provenance, sans point final (la clé en ajoute un).
fn rule_text(rule: &Provenance, ctx: &DetailCtx<'_>) -> String {
    detail(rule, ctx).trim_end_matches('.').to_owned()
}

/// Détail d'une provenance `Modified` : l'événement, la loi qui a recalculé la valeur s'il y en a une, puis la valeur
/// d'origine et sa source. Pour une fusion, les entrées de la loi désignent la valeur fusionnée elle-même : l'origine
/// vient donc toujours d'`original` (`Provenance::origin`), jamais des entrées.
fn modified_text(p: &Provenance, event: u64, ctx: &DetailCtx<'_>) -> String {
    let mut parts = vec![text(
        ctx.catalog,
        ui::DETAIL_MODIFIED,
        &[("event", &event.to_string())],
    )];
    if let Provenance::Modified {
        rule: Some(rule), ..
    } = p
    {
        parts.push(text(
            ctx.catalog,
            ui::DETAIL_MODIFIED_RULE,
            &[("rule", &rule_text(rule, ctx))],
        ));
    }
    match p.origin() {
        Some(Original::Quantity(q)) => parts.push(text(
            ctx.catalog,
            ui::DETAIL_MODIFIED_ORIGINAL,
            &[
                ("value", &quantity_text(q.value_si, q.unit, ctx)),
                ("origin", &detail(&q.provenance, ctx)),
            ],
        )),
        Some(Original::State {
            state, provenance, ..
        }) => parts.push(text(
            ctx.catalog,
            ui::DETAIL_MODIFIED_ORIGINAL,
            &[
                (
                    "value",
                    &format_value(speed_of(state), DisplayUnit::KmPerS, ctx.catalog.lang()),
                ),
                ("origin", &detail(provenance, ctx)),
            ],
        )),
        None => {}
    }
    parts.join(" ")
}

/// Nombre à au plus `max_decimals` décimales, zéros de fin retirés (« 3,2 », « 30 »), séparateurs selon la langue.
pub(crate) fn plain_number(value: f64, max_decimals: usize, lang: Lang) -> String {
    if !value.is_finite() {
        return MISSING.to_owned();
    }
    let fixed_text = format!("{:.max_decimals$}", value.abs());
    let trimmed = if fixed_text.contains('.') {
        fixed_text.trim_end_matches('0').trim_end_matches('.')
    } else {
        fixed_text.as_str()
    };
    sign_and_body(value, trimmed.to_owned(), lang)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_numbers_trim_trailing_zeros() {
        assert_eq!(plain_number(3.2, 1, Lang::En), "3.2");
        assert_eq!(plain_number(3.2, 1, Lang::Fr), "3,2");
        assert_eq!(plain_number(30.0, 1, Lang::En), "30");
        assert_eq!(plain_number(1.0, 2, Lang::En), "1");
        assert_eq!(plain_number(f64::NAN, 1, Lang::En), MISSING);
    }

    #[test]
    fn grouping_follows_the_language() {
        assert_eq!(localize("1234567.5", Lang::En), "1,234,567.5");
        assert_eq!(localize("1234567.5", Lang::Fr), "1\u{202f}234\u{202f}567,5");
        assert_eq!(localize("999", Lang::En), "999");
        assert_eq!(localize("1000", Lang::En), "1,000");
    }

    #[test]
    fn negative_values_keep_their_sign() {
        assert_eq!(fixed(-1234.5, 1, Lang::En), "-1,234.5");
        assert_eq!(superscript(11), "¹¹");
    }

    #[test]
    fn negative_exponent_is_a_true_superscript() {
        let text = scientific(3.42e-8, 3, Lang::En);
        assert_eq!(text, "3.42 × 10⁻⁸");
        assert!(!text.contains('^'));
        assert_eq!(scientific(2e-5, 1, Lang::Fr), "2 × 10⁻⁵");
        assert_eq!(scientific(2.51e15, 3, Lang::En), "2.51 × 10¹⁵");
    }

    #[test]
    fn zero_exponent_and_zero_value_are_short() {
        assert_eq!(scientific(0.0, 4, Lang::En), "0");
        assert_eq!(scientific(1.5, 3, Lang::Fr), "1,50");
        assert_eq!(format_value(0.0, DisplayUnit::Kg, Lang::En), "0 kg");
    }

    #[test]
    fn distance_keeps_six_significant_digits() {
        let au = |x: f64| format_value(x * AU_M, DisplayUnit::Au, Lang::En);
        assert_eq!(au(0.9833), "0.983300 au");
        assert_eq!(au(9.5826), "9.58260 au");
        assert_eq!(au(39.482), "39.4820 au");
        assert_eq!(au(9.999_996), "10.0000 au");
    }
}
