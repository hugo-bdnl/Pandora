//! Partie du panneau propre aux astres du créateur (spec 005 § 6) : rotation, albédo, composition, inclinaison à la
//! création, température d'équilibre, marques des valeurs liées et limites du modèle. La luminosité affichée est
//! calculée depuis le rayon et la température en vigueur, comme le rendu (`pandora_model::emission`).

use pandora_i18n::keys::{creator as tx, ui};
use pandora_i18n::{Arg, Catalog};
use pandora_model::emission::EmissionModel;
use pandora_model::{BadgeKind, ModelId, Object, PropertyKey, Provenance, keys};

use crate::creator::BodyInfo;
use crate::creator::texts::{self, value_text};
use crate::creator::units::{DAY_S, DEG_RAD, HOUR_S, PERCENT};
use crate::format::{DetailCtx, badge, detail};
use crate::ui::UiView;

use super::inspector::{InspectorModel, Row};

/// Catégorie des étoiles.
const STAR_CATEGORY: &str = "star";
/// Écart relatif sous lequel la luminosité du magasin vaut celle calculée.
const LUMINOSITY_SAME: f64 = 1.0e-9;

fn quantity<'a>(object: &'a Object, key: &str) -> Option<&'a pandora_model::Quantity> {
    object.properties.get(&PropertyKey::new(key))
}

/// Provenance qui dit comment la valeur en vigueur a été obtenue (`rule` d'un `Modified`, sinon elle-même).
fn effective(p: &Provenance) -> &Provenance {
    match p {
        Provenance::Modified {
            rule: Some(rule), ..
        } => effective(rule),
        other => other,
    }
}

/// Luminosité calculée depuis le rayon et la température en vigueur ; `None` sans émission : la valeur du magasin reste.
/// La provenance rendue est celle du magasin quand les deux valeurs coïncident, sinon « dérivé » des deux entrées.
pub(crate) fn luminosity(object: &Object) -> Option<(f64, Option<Provenance>)> {
    let stored = quantity(object, keys::LUMINOSITY)?;
    let computed = EmissionModel::of(object)?.at(0.0).luminosity_w;
    let same = (computed - stored.value_si).abs() <= LUMINOSITY_SAME * computed;
    let provenance = (!same).then(|| {
        let input = |key: &str| {
            pandora_model::DerivedInput::Quantity(pandora_model::QuantityRef {
                object: object.id,
                key: PropertyKey::new(key),
            })
        };
        Provenance::Derived {
            model: ModelId("stefan-boltzmann-luminosity".to_owned()),
            inputs: vec![input(keys::RADIUS), input(keys::EFFECTIVE_TEMPERATURE)],
        }
    });
    Some((computed, provenance))
}

/// Marques d'une grandeur du magasin : TX-01 ou TX-20, TX-02, TX-14, TX-18 ; puis l'indication discrète TX-05.
fn marks_of(
    object: &Object,
    key: &str,
    info: &BodyInfo,
    ctx: &DetailCtx<'_>,
) -> (Vec<String>, Vec<String>) {
    let mut out = Vec::new();
    let mut push = |key: &str| out.push(ctx.catalog.tr(key, &[]));
    let linked_with_law = key == keys::RADIUS || key == keys::EFFECTIVE_TEMPERATURE;
    if info.user_set.contains(key) {
        push(if linked_with_law {
            tx::TX01_OFF_MODEL
        } else {
            tx::TX20_USER_SET
        });
    }
    if info.extrapolated.contains(key) {
        push(tx::TX02_EXTRAPOLATED);
    }
    if key == keys::EFFECTIVE_TEMPERATURE && info.temperature_outside_photometry_table {
        push(tx::TX14_BRIGHTNESS);
    }
    if key == keys::ROTATION_PERIOD && info.exceeds_cohesion_limit {
        push(tx::TX18_COHESION);
    }
    let quiet = quantity(object, key)
        .filter(|q| is_convention(&q.provenance))
        .map(|_| ctx.catalog.tr(tx::TX05_CONVENTION, &[]));
    (out, quiet.into_iter().collect())
}

/// Valeur issue d'une convention de Pandora, qu'aucune loi ne prédit.
pub(crate) fn is_convention(p: &Provenance) -> bool {
    matches!(effective(p), Provenance::Derived { model, .. } if model.0 == "creator-convention")
}

fn row(label: String, value: String, value_si: f64, p: &Provenance, ctx: &DetailCtx<'_>) -> Row {
    Row {
        label,
        value,
        value_si: Some(value_si),
        kind: p.badge(),
        badge: ctx.catalog.tr(badge(p), &[]),
        detail: detail(p, ctx),
        marks: Vec::new(),
        quiet: Vec::new(),
    }
}

fn rotation_row(object: &Object, ctx: &DetailCtx<'_>) -> Option<Row> {
    let q = quantity(object, keys::ROTATION_PERIOD)?;
    let catalog = ctx.catalog;
    let (factor, unit) = if object.category.0 == STAR_CATEGORY {
        (DAY_S, catalog.tr(tx::UNIT_DAYS, &[]))
    } else {
        (HOUR_S, "h".to_owned())
    };
    let value = format!("{} {unit}", value_text(q.value_si / factor, catalog.lang()));
    let label = catalog.tr(tx::ROTATION, &[]);
    Some(row(label, value, q.value_si, &q.provenance, ctx))
}

fn albedo_row(object: &Object, ctx: &DetailCtx<'_>) -> Option<Row> {
    let q = quantity(object, keys::BOND_ALBEDO)?;
    let value = value_text(q.value_si, ctx.catalog.lang());
    let label = ctx.catalog.tr(tx::ALBEDO, &[]);
    Some(row(label, value, q.value_si, &q.provenance, ctx))
}

fn composition_row(object: &Object, ctx: &DetailCtx<'_>) -> Option<Row> {
    let ice = quantity(object, keys::ICE_FRACTION)?;
    let gas = quantity(object, keys::GAS_FRACTION)?;
    let text = |v: f64| value_text(v * PERCENT, ctx.catalog.lang());
    let value = ctx.catalog.tr(
        tx::COMPOSITION_ROW,
        &[
            (
                "rock",
                Arg::Str(&text((1.0 - ice.value_si - gas.value_si).max(0.0))),
            ),
            ("ice", Arg::Str(&text(ice.value_si))),
            ("gas", Arg::Str(&text(gas.value_si))),
        ],
    );
    let label = ctx.catalog.tr(tx::COMPOSITION, &[]);
    Some(row(label, value, ice.value_si, &ice.provenance, ctx))
}

fn obliquity_row(object: &Object, ctx: &DetailCtx<'_>) -> Option<Row> {
    let q = quantity(object, keys::OBLIQUITY)?;
    let value = format!("{}°", value_text(q.value_si / DEG_RAD, ctx.catalog.lang()));
    let label = ctx.catalog.tr(tx::TX17_OBLIQUITY, &[]);
    Some(row(label, value, q.value_si, &q.provenance, ctx))
}

/// TX-15, badge « dérivé », modèle et entrées.
fn equilibrium_row(view: &UiView<'_>, info: &BodyInfo, ctx: &DetailCtx<'_>) -> Option<Row> {
    let temperature = info.equilibrium_temperature_k?;
    let (badge, detail) = texts::equilibrium_origin(ctx.catalog);
    Some(Row {
        label: String::new(),
        value: texts::equilibrium(temperature, ctx.catalog),
        value_si: temperature,
        kind: BadgeKind::Derived,
        badge,
        detail,
        marks: texts::from_off_model_inputs(&info.off_model_inputs, view, ctx.catalog)
            .into_iter()
            .collect(),
        quiet: Vec::new(),
    })
}

/// TX-04 : badge « généré » d'une surface, avec sa graine et sa version (grandeur `surface`, ADR-0032 point 5).
fn surface_note(object: &Object, catalog: &Catalog) -> Option<String> {
    let Provenance::Generated { version, seed, .. } =
        effective(&quantity(object, keys::SURFACE)?.provenance)
    else {
        return None;
    };
    // En texte : une graine de 64 bits ne tient pas dans un nombre Fluent, et ne se groupe pas par milliers.
    let (seed, version) = (seed.to_string(), version.to_string());
    Some(catalog.tr(
        tx::TX04_GENERATED,
        &[("seed", Arg::Str(&seed)), ("version", Arg::Str(&version))],
    ))
}

/// Ajoute au modèle du panneau ce qui est propre au créateur et aux étoiles multiples.
pub(crate) fn complete(
    model: InspectorModel,
    view: &UiView<'_>,
    object: &Object,
    info: Option<&BodyInfo>,
    ctx: &DetailCtx<'_>,
) -> InspectorModel {
    let mut notes = Vec::new();
    // Lu par l'hôte hors du fil de rendu : parcourir le monde à chaque image coûterait trop.
    if info.is_some_and(|i| i.object == object.id && i.lit_by_two_stars) {
        notes.push(ctx.catalog.tr(tx::TX11_SECOND_STAR, &[]));
    }
    if object.region.0 != 0 {
        notes.push(ctx.catalog.tr(tx::TX12_ISOLATED, &[]));
    }
    let Some(info) = info.filter(|i| i.creator && i.object == object.id) else {
        return InspectorModel { notes, ..model };
    };
    let mut rows = model.rows;
    let radius_label = ctx.catalog.tr(ui::ROW_RADIUS, &[]);
    let temperature_label = ctx.catalog.tr(ui::ROW_TEMPERATURE, &[]);
    let luminosity_label = ctx.catalog.tr(ui::ROW_LUMINOSITY, &[]);
    let off_model: Vec<String> = [keys::RADIUS, keys::EFFECTIVE_TEMPERATURE]
        .iter()
        .filter(|k| info.user_set.contains(**k))
        .map(|k| texts::quantity_name(k, ctx.catalog).to_lowercase())
        .collect();
    for r in &mut rows {
        if r.label == radius_label {
            (r.marks, r.quiet) = marks_of(object, keys::RADIUS, info, ctx);
        } else if r.label == temperature_label {
            (r.marks, r.quiet) = marks_of(object, keys::EFFECTIVE_TEMPERATURE, info, ctx);
        } else if r.label == luminosity_label && !off_model.is_empty() {
            r.marks = vec![texts::from_off_model(&off_model.join(", "), ctx.catalog)];
        }
    }
    for (key, extra) in [
        (keys::ROTATION_PERIOD, rotation_row(object, ctx)),
        (keys::BOND_ALBEDO, albedo_row(object, ctx)),
        (keys::ICE_FRACTION, composition_row(object, ctx)),
        (keys::OBLIQUITY, obliquity_row(object, ctx)),
    ] {
        rows.extend(extra.map(|r| {
            let (marks, quiet) = marks_of(object, key, info, ctx);
            Row { marks, quiet, ..r }
        }));
    }
    rows.extend(equilibrium_row(view, info, ctx));
    let limits = if object.region.0 == 0 {
        tx::TX16_LIMITS
    } else {
        tx::TX16_LIMITS_ISOLATED
    };
    notes.insert(0, ctx.catalog.tr(limits, &[]));
    notes.extend(surface_note(object, ctx.catalog));
    InspectorModel {
        rows,
        notes,
        ..model
    }
}

#[cfg(test)]
mod tests {
    use pandora_i18n::Lang;
    use pandora_model::{CategoryId, ObjectId, Quantity, RegionId, Unit};

    use super::*;

    fn planet(provenance: Option<Provenance>) -> Object {
        let created = Provenance::Created {
            event: pandora_model::EventId(1),
        };
        let mut object = Object {
            id: ObjectId(1),
            category: CategoryId::new("planet"),
            name: "p".to_owned(),
            horizons_id: None,
            region: RegionId(0),
            provenance: created.clone(),
            state_provenance: created,
            properties: Default::default(),
        };
        if let Some(provenance) = provenance {
            let surface = Quantity {
                value_si: 210.0,
                unit: Unit::K,
                provenance,
            };
            object
                .properties
                .insert(PropertyKey::new(keys::SURFACE), surface);
        }
        object
    }

    #[test]
    fn tx04_shows_the_seed_and_the_version_of_a_generated_surface_only() {
        let catalog = Catalog::new(Lang::Fr).expect("catalogue");
        let generated = Provenance::Generated {
            generator: "pandora-surface".to_owned(),
            version: 1,
            seed: u64::MAX,
        };
        let note = surface_note(&planet(Some(generated)), &catalog).expect("TX-04");
        assert!(note.contains("18446744073709551615"), "{note}");
        assert!(note.starts_with("généré"), "{note}");
        assert_eq!(surface_note(&planet(None), &catalog), None);
    }
}
