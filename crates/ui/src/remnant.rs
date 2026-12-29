//! Restes d'une supernova (EF-56 (3), EF-11) : leur nom, et ce que leur fiche dit ou tait. Une étoile à neutrons a une
//! température à deux chiffres, « estimation », et un éclat « extrapolé » (TX-14) ; un trou noir n'a ni l'un ni
//! l'autre (TX-52). La rotation de l'ancienne étoile n'est plus montrée ; les marques de l'explosion restent.

use pandora_events::{ADVANCED_PROPERTY, OFF_MODEL_PROPERTY};
use pandora_i18n::keys::{creator, supernova as tx, ui};
use pandora_i18n::{Arg, Catalog, Lang};
use pandora_model::{Object, PropertyKey, keys};

use crate::format::{DetailCtx, DisplayUnit, format_value, significant};
use crate::panels::inspector::{InspectorModel, Row};
use crate::ui::UiView;

const STAR: &str = "star";
const NEUTRON_STAR: &str = "neutron_star";
const BLACK_HOLE: &str = "black_hole";
const MILLION: f64 = 1.0e6;
const TEMPERATURE_DIGITS: usize = 2;

pub fn is_neutron_star(object: &Object) -> bool {
    object.category.0 == NEUTRON_STAR
}

pub fn is_black_hole(object: &Object) -> bool {
    object.category.0 == BLACK_HOLE
}

pub fn is_remnant(object: &Object) -> bool {
    is_neutron_star(object) || is_black_hole(object)
}

/// Étoile, ou ce qu'il en reste : le corps autour duquel on place des planètes, en unités astronomiques.
pub(crate) fn is_star_or_remnant(object: &Object) -> bool {
    object.category.0 == STAR || is_remnant(object)
}

/// « Étoile à neutrons (Soleil) » ; `None` pour tout autre objet.
pub(crate) fn name_of(object: &Object, former: &str, catalog: &Catalog) -> Option<String> {
    let key = if is_neutron_star(object) {
        tx::NAME_NEUTRON_STAR
    } else if is_black_hole(object) {
        tx::NAME_BLACK_HOLE
    } else {
        return None;
    };
    Some(catalog.tr(key, &[("name", Arg::Str(former))]))
}

/// « 1,7 million de K — estimation » : deux chiffres significatifs.
pub fn temperature_text(kelvin: f64, catalog: &Catalog) -> String {
    let lang = catalog.lang();
    if !(kelvin.is_finite() && kelvin >= MILLION) {
        let value = significant(kelvin, TEMPERATURE_DIGITS, lang);
        return catalog.tr(tx::TEMPERATURE_KELVIN, &[("value", Arg::Str(&value))]);
    }
    let millions = kelvin / MILLION;
    let value = significant(millions, TEMPERATURE_DIGITS, lang);
    // « 1,7 million » mais « 2,0 millions » : le pluriel français commence à 2.
    let shown: f64 = value
        .replace(if lang == Lang::Fr { ',' } else { '.' }, ".")
        .parse()
        .unwrap_or(millions);
    let count = shown.floor() as i64;
    catalog.tr(
        tx::TEMPERATURE_MILLIONS,
        &[("value", Arg::Str(&value)), ("count", Arg::Int(count))],
    )
}

fn has(object: &Object, key: &str) -> bool {
    object.properties.contains_key(&PropertyKey::new(key))
}

/// La masse d'un reste est celle de son GM : une masse saisie avant l'explosion est périmée.
fn mass_from_gm(object: &Object, g: f64, catalog: &Catalog) -> Option<(String, f64)> {
    let gm = object.properties.get(&PropertyKey::new(keys::GM))?;
    let kg = gm.value_si / g;
    kg.is_finite()
        .then(|| (format_value(kg, DisplayUnit::Kg, catalog.lang()), kg))
}

fn adjust(row: &mut Row, object: &Object, view: &UiView<'_>, catalog: &Catalog) {
    if row.label == catalog.tr(ui::ROW_TEMPERATURE, &[]) {
        if let Some(t) = row.value_si {
            row.value = temperature_text(t, catalog);
        }
    } else if row.label == catalog.tr(ui::ROW_LUMINOSITY, &[]) {
        row.marks = vec![catalog.tr(creator::TX14_BRIGHTNESS, &[])];
    } else if row.label == catalog.tr(ui::ROW_MASS, &[])
        && let Some((value, kg)) = mass_from_gm(object, view.g_m3_per_kg_s2, catalog)
    {
        (row.value, row.value_si) = (value, Some(kg));
    }
}

/// Ajoute à la fiche d'un reste ce qui lui est propre ; tout autre objet est rendu tel quel.
pub(crate) fn complete(
    mut model: InspectorModel,
    view: &UiView<'_>,
    object: &Object,
    ctx: &DetailCtx<'_>,
) -> InspectorModel {
    if !is_remnant(object) {
        return model;
    }
    let catalog = ctx.catalog;
    if is_black_hole(object) {
        let silent = [
            catalog.tr(ui::ROW_TEMPERATURE, &[]),
            catalog.tr(ui::ROW_LUMINOSITY, &[]),
        ];
        model.rows.retain(|r| !silent.contains(&r.label));
        model.notes.push(catalog.tr(tx::BLACK_HOLE, &[]));
    }
    for row in &mut model.rows {
        adjust(row, object, view, catalog);
    }
    if let Some(name) = model.rows.first_mut() {
        for (property, mention) in [
            (OFF_MODEL_PROPERTY, tx::OFF_MODEL),
            (ADVANCED_PROPERTY, tx::ADVANCED),
        ] {
            if has(object, property) {
                name.marks.push(catalog.tr(mention, &[]));
            }
        }
    }
    model
}
