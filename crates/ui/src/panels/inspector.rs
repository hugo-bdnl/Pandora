//! Panneau du corps sélectionné (lot U2c, EF-10, EF-44, ENF-24) : un modèle pur (`rows`), puis un dessin egui fin
//! (`show`). Cinq lignes (nom, masse, rayon, vitesse héliocentrique, distance au Soleil), chacune avec son unité,
//! son badge de provenance et le détail de son origine.

use pandora_i18n::Catalog;
use pandora_i18n::keys::ui;
use pandora_model::{
    BadgeKind, DynamicsRole, Fidelity, Object, ObjectId, Provenance, Region, SelectedState,
    Selection, StateVector, keys,
};

use crate::command::UiCommand;
use crate::format::{
    DetailCtx, DisplayUnit, MISSING, badge, detail, format_value, model_label, scientific,
    translate_if_known,
};
use crate::names::display_name;
use crate::panels::event_form::{FormRequest, request_open};
use crate::ui::UiView;

/// Marque d'un état qui n'est pas celui de la date affichée.
const APPROXIMATE_MARK: &str = "≈ ";
/// Identifiants Horizons 1 à 9 : barycentres des systèmes (Mars à Pluton dans `bodies.json`).
const BARYCENTRE_IDS: std::ops::RangeInclusive<u32> = 1..=9;
const G_DIGITS: usize = 6;
/// `L☉ᴺ`, W : luminosité solaire nominale (UAI 2015, résolution B3), pour lire une luminosité en L☉.
const SOLAR_LUMINOSITY_NOMINAL_W: f64 = 3.828e26;
const SOLAR_LUMINOSITY_SYMBOL: &str = "L☉";
const SOLAR_LUMINOSITY_DIGITS: usize = 4;

/// Une ligne du panneau : valeur, unité (dans `value`), badge et détail.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub label: String,
    pub value: String,
    /// Valeur SI sous-jacente, `None` si elle est absente.
    pub value_si: Option<f64>,
    pub kind: BadgeKind,
    pub badge: String,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct InspectorModel {
    pub object: ObjectId,
    pub title: String,
    pub close_label: String,
    pub category_label: String,
    pub category: String,
    pub region_label: String,
    pub region: String,
    pub fidelity_label: String,
    pub fidelity: String,
    /// Avertissement quand l'état n'est pas celui de la date affichée.
    pub approximate: Option<String>,
    /// Nom, masse, rayon, vitesse, distance.
    pub rows: Vec<Row>,
    /// « Modifier… » et « Supprimer… » : un objet dynamique seulement (un objet statique est refusé par le contenu).
    pub can_edit: bool,
    pub modify_label: String,
    pub remove_label: String,
    pub aim_label: String,
}

fn norm(v: [f64; 3]) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

/// Modèle du panneau de l'objet sélectionné ; `None` sans sélection d'objet connu.
pub fn rows(view: &UiView<'_>, catalog: &Catalog) -> Option<InspectorModel> {
    let Selection::Object(id) = view.selected? else {
        return None;
    };
    let object = view.objects.get(id)?;
    let name_of = |other: ObjectId| {
        view.objects
            .get(other)
            .map_or_else(|| format!("#{}", other.0), |o| display_name(o, catalog))
    };
    let ctx = DetailCtx {
        sources: view.sources,
        catalog,
        utc_of: view.utc_of,
        name_of: &name_of,
        anchor_tdb_s: None,
        g_m3_per_kg_s2: None,
    };
    let region = view.regions.iter().find(|r| r.id == object.region);
    let state = view.selected_state;
    let exact = view.selected_state_exact;
    let (speed, distance) = state_rows(object, state, exact, &ctx);
    Some(InspectorModel {
        object: id,
        title: catalog.tr(ui::INSPECTOR_TITLE, &[]),
        close_label: catalog.tr(ui::INSPECTOR_CLOSE, &[]),
        category_label: catalog.tr(ui::ROW_CATEGORY, &[]),
        category: category_text(view, object, catalog),
        region_label: catalog.tr(ui::ROW_REGION, &[]),
        region: region_text(region, catalog),
        fidelity_label: catalog.tr(ui::ROW_FIDELITY, &[]),
        fidelity: fidelity_text(region, catalog),
        approximate: (state.is_some() && !exact).then(|| catalog.tr(ui::STATE_APPROXIMATE, &[])),
        can_edit: view
            .categories
            .get(&object.category)
            .is_none_or(|c| c.dynamics_role() != DynamicsRole::Static),
        modify_label: catalog.tr(ui::INSPECTOR_MODIFY, &[]),
        remove_label: catalog.tr(ui::INSPECTOR_REMOVE, &[]),
        aim_label: catalog.tr(ui::INSPECTOR_AIM, &[]),
        rows: [
            Some(name_row(object, &ctx)),
            Some(mass_row(object, view.g_m3_per_kg_s2, &ctx)),
            Some(radius_row(object, &ctx)),
            Some(speed),
            Some(distance),
            luminosity_row(object, &ctx),
            temperature_row(object, &ctx),
        ]
        .into_iter()
        .flatten()
        .collect(),
    })
}

/// Selection d'un objet qui n'est plus dans `ObjectStore` (EF-20 : corps supprimé) : à retirer.
pub fn selection_is_stale(view: &UiView<'_>) -> bool {
    matches!(view.selected, Some(Selection::Object(id)) if view.objects.get(id).is_none())
}

/// Ligne d'une grandeur de la table de propriétés de l'objet (ligne absente quand la propriété n'existe pas : le
/// Soleil au lancement n'a ni L ni T, ligne SUIVIS P5c). `suffix` s'ajoute au détail.
fn property_row(
    object: &Object,
    key: &str,
    label_key: &str,
    unit: DisplayUnit,
    suffix: impl Fn(f64) -> Option<String>,
    ctx: &DetailCtx<'_>,
) -> Option<Row> {
    let q = object
        .properties
        .get(&pandora_model::PropertyKey::new(key))?;
    let mut parts = suffix(q.value_si).into_iter().collect::<Vec<_>>();
    parts.push(detail(&q.provenance, ctx));
    Some(make_row(
        ctx.catalog.tr(label_key, &[]),
        format_value(q.value_si, unit, ctx.catalog.lang()),
        Some(q.value_si),
        &q.provenance,
        parts.join(" "),
        ctx,
    ))
}

/// Luminosité en W, avec sa valeur en L☉ dans le détail (EF-18).
fn luminosity_row(object: &Object, ctx: &DetailCtx<'_>) -> Option<Row> {
    let lang = ctx.catalog.lang();
    property_row(
        object,
        keys::LUMINOSITY,
        ui::ROW_LUMINOSITY,
        DisplayUnit::W,
        |w| {
            w.is_finite().then(|| {
                let solar = scientific(
                    w / SOLAR_LUMINOSITY_NOMINAL_W,
                    SOLAR_LUMINOSITY_DIGITS,
                    lang,
                );
                format!("{solar} {SOLAR_LUMINOSITY_SYMBOL}.")
            })
        },
        ctx,
    )
}

fn temperature_row(object: &Object, ctx: &DetailCtx<'_>) -> Option<Row> {
    property_row(
        object,
        keys::EFFECTIVE_TEMPERATURE,
        ui::ROW_TEMPERATURE,
        DisplayUnit::K,
        |_| None,
        ctx,
    )
}

fn category_text(view: &UiView<'_>, object: &Object, catalog: &Catalog) -> String {
    view.categories
        .get(&object.category)
        .and_then(|c| translate_if_known(catalog, &c.label().0))
        .unwrap_or_else(|| object.category.0.clone())
}

fn region_text(region: Option<&Region>, catalog: &Catalog) -> String {
    region.map_or_else(
        || MISSING.to_owned(),
        |r| {
            translate_if_known(catalog, &format!("ui-region-{}", r.name))
                .unwrap_or_else(|| r.name.clone())
        },
    )
}

fn fidelity_text(region: Option<&Region>, catalog: &Catalog) -> String {
    let Some(region) = region else {
        return MISSING.to_owned();
    };
    let key = match region.fidelity {
        Fidelity::NBody => ui::FIDELITY_NBODY,
        Fidelity::Analytic => ui::FIDELITY_ANALYTIC,
        Fidelity::Frozen => ui::FIDELITY_FROZEN,
    };
    catalog.tr(key, &[])
}

fn make_row(
    label: String,
    value: String,
    value_si: Option<f64>,
    provenance: &Provenance,
    detail_text: String,
    ctx: &DetailCtx<'_>,
) -> Row {
    Row {
        label,
        value,
        value_si,
        kind: provenance.badge(),
        badge: ctx.catalog.tr(badge(provenance), &[]),
        detail: detail_text,
    }
}

fn name_row(object: &Object, ctx: &DetailCtx<'_>) -> Row {
    make_row(
        ctx.catalog.tr(ui::ROW_NAME, &[]),
        display_name(object, ctx.catalog),
        None,
        &object.provenance,
        detail(&object.provenance, ctx),
        ctx,
    )
}

/// Barycentre de système : le GM de `bodies.json` est celui du système entier (lunes comprises).
fn is_system_barycentre(object: &Object) -> bool {
    object
        .horizons_id
        .as_deref()
        .and_then(|id| id.parse::<u32>().ok())
        .is_some_and(|id| BARYCENTRE_IDS.contains(&id))
}

fn valid_g(g: f64) -> Option<f64> {
    (g.is_finite() && g > 0.0).then_some(g)
}

/// Masse : la propriété `mass`, sinon `GM / G` avec la provenance du GM.
fn mass_row(object: &Object, g: f64, ctx: &DetailCtx<'_>) -> Row {
    let lang = ctx.catalog.lang();
    let mass = object
        .properties
        .get(&pandora_model::PropertyKey::new(keys::MASS));
    let gm = object
        .properties
        .get(&pandora_model::PropertyKey::new(keys::GM));
    let (value_si, provenance, from_gm) = match (mass, gm, valid_g(g)) {
        (Some(q), _, _) => (Some(q.value_si), &q.provenance, false),
        (None, Some(q), Some(g)) => (Some(q.value_si / g), &q.provenance, true),
        _ => (None, &object.provenance, false),
    };
    let system = from_gm && is_system_barycentre(object);
    let label_key = if system {
        ui::ROW_MASS_SYSTEM
    } else {
        ui::ROW_MASS
    };
    let inner = DetailCtx {
        g_m3_per_kg_s2: valid_g(g),
        ..*ctx
    };
    let mut parts = vec![detail(provenance, &inner)];
    if from_gm {
        let g_text = scientific(g, G_DIGITS, lang);
        parts.push(ctx.catalog.tr(
            ui::DETAIL_MASS_FROM_GM,
            &[("g", pandora_i18n::Arg::Str(&g_text))],
        ));
    }
    if system {
        parts.push(ctx.catalog.tr(ui::DETAIL_SYSTEM_GM, &[]));
    }
    make_row(
        ctx.catalog.tr(label_key, &[]),
        value_si.map_or_else(
            || MISSING.to_owned(),
            |v| format_value(v, DisplayUnit::Kg, lang),
        ),
        value_si,
        provenance,
        parts.join(" "),
        ctx,
    )
}

fn radius_row(object: &Object, ctx: &DetailCtx<'_>) -> Row {
    let radius = object
        .properties
        .get(&pandora_model::PropertyKey::new(keys::RADIUS));
    let provenance = radius.map_or(&object.provenance, |q| &q.provenance);
    make_row(
        ctx.catalog.tr(ui::ROW_RADIUS, &[]),
        radius.map_or_else(
            || MISSING.to_owned(),
            |q| format_value(q.value_si, DisplayUnit::Km, ctx.catalog.lang()),
        ),
        radius.map(|q| q.value_si),
        provenance,
        detail(provenance, ctx),
        ctx,
    )
}

/// Lignes vitesse et distance : badge « dérivé » (modèle de la région appliqué depuis l'état à l'ancre) ; le détail
/// dit l'ancre, le modèle puis la provenance de l'état (réel, dérivé de l'époque E, créé, modifié).
fn state_rows(
    object: &Object,
    state: Option<&SelectedState>,
    exact: bool,
    ctx: &DetailCtx<'_>,
) -> (Row, Row) {
    let derived = Provenance::Derived {
        model: state.map_or_else(
            || pandora_model::ModelId(String::new()),
            |s| s.model.clone(),
        ),
        inputs: Vec::new(),
    };
    let anchor_ctx = DetailCtx {
        anchor_tdb_s: state.map(|s| s.state_anchor_tdb_s),
        ..*ctx
    };
    let origin = detail(
        state.map_or(&object.state_provenance, |s| &s.provenance),
        &anchor_ctx,
    );
    let how = state.map_or_else(String::new, |s| {
        let anchor = crate::format::date_text(s.state_anchor_tdb_s, ctx);
        let model = model_label(ctx.catalog, &s.model);
        ctx.catalog.tr(
            ui::DETAIL_STATE_MODEL,
            &[
                ("model", pandora_i18n::Arg::Str(&model)),
                ("anchor", pandora_i18n::Arg::Str(&anchor)),
            ],
        )
    });
    let base = if how.is_empty() {
        origin
    } else {
        format!("{how} {origin}")
    };
    let helio: Option<&StateVector> = state.and_then(|s| s.heliocentric.as_ref());
    let speed = helio.map(|h| norm(h.velocity_m_per_s));
    let distance = state.and_then(|s| s.distance_to_sun_m);
    let lang = ctx.catalog.lang();
    let shown = |value: Option<f64>, unit| {
        value.map_or_else(
            || MISSING.to_owned(),
            |v| {
                let text = format_value(v, unit, lang);
                if exact || text == MISSING {
                    text
                } else {
                    format!("{APPROXIMATE_MARK}{text}")
                }
            },
        )
    };
    let km_text = distance.map_or_else(String::new, |d| {
        format!("{} ", format_value(d, DisplayUnit::Km, lang))
    });
    let speed_row = make_row(
        ctx.catalog.tr(ui::ROW_SPEED, &[]),
        shown(speed, DisplayUnit::KmPerS),
        speed,
        &derived,
        base.clone(),
        ctx,
    );
    let distance_row = make_row(
        ctx.catalog.tr(ui::ROW_DISTANCE_SUN, &[]),
        shown(distance, DisplayUnit::Au),
        distance,
        &derived,
        format!("{km_text}{base}"),
        ctx,
    );
    (speed_row, distance_row)
}

pub(crate) fn badge_color(kind: BadgeKind) -> egui::Color32 {
    match kind {
        BadgeKind::Real => egui::Color32::from_rgb(120, 200, 140),
        BadgeKind::Derived => egui::Color32::from_rgb(130, 180, 240),
        BadgeKind::Generated => egui::Color32::from_rgb(190, 160, 240),
        BadgeKind::Created => egui::Color32::from_rgb(120, 210, 210),
        BadgeKind::Modified => egui::Color32::from_rgb(240, 190, 100),
        BadgeKind::Estimated => egui::Color32::from_rgb(220, 200, 120),
        BadgeKind::Speculative => egui::Color32::from_rgb(240, 130, 120),
    }
}

/// « Modifier… », « Supprimer… », « Viser ce corps… » : chacun dépose une demande d'ouverture du formulaire de l'objet
/// (lot U3c ; `event_form::show` la lit). Aucune commande n'est émise ici.
fn event_buttons(ui: &mut egui::Ui, model: &InspectorModel) {
    ui.horizontal_wrapped(|ui| {
        if model.can_edit {
            if ui.button(&model.modify_label).clicked() {
                request_open(ui.ctx(), FormRequest::Modify(model.object));
            }
            if ui.button(&model.remove_label).clicked() {
                request_open(ui.ctx(), FormRequest::Remove(model.object));
            }
        }
        if ui.button(&model.aim_label).clicked() {
            request_open(ui.ctx(), FormRequest::Aim(model.object));
        }
    });
}

/// Dessine le panneau ; rend `Select(None)` quand l'utilisateur clique « Fermer ».
pub fn show(ui: &mut egui::Ui, model: &InspectorModel) -> Vec<UiCommand> {
    ui.heading(&model.title);
    egui::Grid::new(("inspector-info", model.object))
        .num_columns(2)
        .show(ui, |ui| {
            for (label, value) in [
                (&model.category_label, &model.category),
                (&model.region_label, &model.region),
                (&model.fidelity_label, &model.fidelity),
            ] {
                ui.weak(label);
                ui.label(value);
                ui.end_row();
            }
        });
    if let Some(note) = &model.approximate {
        ui.weak(note);
    }
    ui.separator();
    for (index, row) in model.rows.iter().enumerate() {
        ui.horizontal_wrapped(|ui| {
            ui.weak(&row.label);
            ui.label(egui::RichText::new(&row.value).strong());
        });
        egui::CollapsingHeader::new(
            egui::RichText::new(&row.badge)
                .small()
                .color(badge_color(row.kind)),
        )
        .id_salt((model.object, index))
        .show(ui, |ui| {
            ui.label(&row.detail);
        });
    }
    ui.separator();
    event_buttons(ui, model);
    if ui.button(&model.close_label).clicked() {
        vec![UiCommand::Select(None)]
    } else {
        Vec::new()
    }
}
