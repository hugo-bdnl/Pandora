//! Panneau du corps sélectionné (lot U2c, EF-10, EF-44, ENF-24) : un modèle pur (`rows`), puis un dessin egui fin
//! (`show`). Cinq lignes (nom, masse, rayon, vitesse héliocentrique, distance au Soleil), chacune avec son unité,
//! son badge de provenance et le détail de son origine.

use pandora_events::OFF_MODEL_PROPERTY;
use pandora_i18n::Catalog;
use pandora_i18n::keys::{events as ev, ui, visitor as visitor_tx};
use pandora_model::{
    BadgeKind, DynamicsRole, Fidelity, Object, ObjectId, Provenance, Region, SelectedState,
    Selection, StateVector, keys,
};

use crate::advance::tx29;
use crate::command::UiCommand;
use crate::creator::BodyInfo;
use crate::format::radius_text;
use crate::format::{
    DetailCtx, DisplayUnit, MISSING, badge, detail, format_value, model_label, scientific,
    translate_if_known,
};
use crate::map_coverage::{MapCoverage, percent_text};
use crate::names::{display_name, is_cluster};
use crate::panels::event_form::{FormRequest, request_open};
use crate::panels::events::journal::creation_key;
use crate::panels::inspector_creator;
use crate::panels::inspector_visitor;
use crate::panels::precision;
use crate::planet_mass::PlanetMass;
use crate::remnant;
use crate::ui::UiView;
use crate::visitor::{Flyby, request_flyby};

/// Marque d'un état qui n'est pas celui de la date affichée.
const APPROXIMATE_MARK: &str = "≈ ";
const G_DIGITS: usize = 6;
/// Chiffres de la masse effective : les lunes repliées pèsent moins de 10^-4 de la planète, 4 chiffres ne les montreraient pas.
const EFFECTIVE_DIGITS: usize = 10;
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
    /// Marques visibles sans déplier (spec 005 § 6 : « hors modèle », « choisi par vous », extrapolé...).
    pub marks: Vec<String>,
    /// Indications discrètes (convention).
    pub quiet: Vec<String>,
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
    /// « Forcer la rupture… » : posé quand l'hôte l'offre pour cet astre.
    pub disrupt_label: Option<String>,
    /// « Forcer une supernova… » : posé quand l'hôte l'offre pour cette étoile.
    pub supernova_label: Option<String>,
    /// « Détruire… » : astre cité par une supernova (PO-9).
    pub destroy_label: Option<String>,
    /// Précision annoncée après 2076 (CA-224) ; vide jusque-là.
    pub precision: Vec<String>,
    /// Lignes d'un visiteur interstellaire (TX-55 à TX-68) ; vide pour tout autre objet.
    pub visitor: Vec<String>,
    /// « Voir le passage » : un visiteur réel seulement.
    pub flyby: Option<Flyby>,
    pub flyby_label: String,
    /// Limites du modèle et de l'éclairage (TX-11, TX-16).
    pub notes: Vec<String>,
}

fn norm(v: [f64; 3]) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

/// Modèle du panneau de l'objet sélectionné ; `None` sans sélection d'objet connu.
pub fn rows(view: &UiView<'_>, catalog: &Catalog) -> Option<InspectorModel> {
    rows_with(view, catalog, None)
}

/// [`rows`], complété de ce que l'hôte sait du corps (astre créé : marques, température d'équilibre).
pub fn rows_with(
    view: &UiView<'_>,
    catalog: &Catalog,
    body: Option<&BodyInfo>,
) -> Option<InspectorModel> {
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
    let (speed, distance) = relative_to_star(region, id, speed, distance, catalog);
    let model = InspectorModel {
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
        disrupt_label: None,
        supernova_label: None,
        destroy_label: None,
        rows: [
            Some(name_row(object, &ctx)),
            Some(mass_row(
                object,
                view.g_m3_per_kg_s2,
                view.planet_masses.get(&id),
                &ctx,
            )),
            Some(radius_row(object, &ctx)),
            map_row(view.map_coverages.get(&id), &ctx),
            speed,
            distance,
            luminosity_row(object, &ctx),
            temperature_row(object, &ctx),
        ]
        .into_iter()
        .flatten()
        .collect(),
        precision: state.map_or_else(Vec::new, |s| {
            precision::lines(view, object, s.state_anchor_tdb_s, catalog)
        }),
        notes: Vec::new(),
        visitor: Vec::new(),
        flyby: None,
        flyby_label: String::new(),
    };
    if is_cluster(object) {
        return Some(without_unknown_badges(cluster_marks(
            model, object, catalog,
        )));
    }
    let model = inspector_creator::complete(model, view, object, body, &ctx);
    let model = remnant::complete(model, view, object, &ctx);
    let model = inspector_visitor::complete(model, view, object, catalog);
    Some(without_unknown_badges(model))
}

/// Une valeur inconnue (« — ») n'a pas de provenance : aucun badge ne la qualifie.
fn without_unknown_badges(mut model: InspectorModel) -> InspectorModel {
    for row in model.rows.iter_mut().filter(|r| r.value == MISSING) {
        row.badge = String::new();
    }
    model
}

/// Un amas de débris : TX-41, et TX-45 sur son nom s'il est « hors modèle ». Ni astre du créateur, ni température.
fn cluster_marks(mut model: InspectorModel, object: &Object, catalog: &Catalog) -> InspectorModel {
    model
        .notes
        .push(catalog.tr(ev::WARNING_DISRUPTION_DISPERSAL, &[]));
    let off_model = object
        .properties
        .contains_key(&pandora_model::PropertyKey::new(OFF_MODEL_PROPERTY));
    if off_model && let Some(name) = model.rows.first_mut() {
        name.marks
            .push(catalog.tr(ev::WARNING_DISRUPTION_OFF_MODEL, &[]));
    }
    model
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
    let row = property_row(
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
    )?;
    // La grandeur du magasin reste périmée quand le rayon change seul : la valeur affichée est calculée.
    let Some((watts, provenance)) = inspector_creator::luminosity(object) else {
        return Some(row);
    };
    let solar = scientific(
        watts / SOLAR_LUMINOSITY_NOMINAL_W,
        SOLAR_LUMINOSITY_DIGITS,
        lang,
    );
    let mut out = Row {
        value: format_value(watts, DisplayUnit::W, lang),
        value_si: Some(watts),
        ..row
    };
    if let Some(p) = provenance {
        out.kind = p.badge();
        out.badge = ctx.catalog.tr(badge(&p), &[]);
        out.detail = format!("{solar} {SOLAR_LUMINOSITY_SYMBOL}. {}", detail(&p, ctx));
    }
    Some(out)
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

/// Ligne « Carte » d'un corps à carte partielle : part cartographiée (valeur dérivée du masque de la texture, badge « dérivé »)
/// et, dans le détail, la source de la carte. Absente pour un corps à carte complète ou sans texture.
fn map_row(coverage: Option<&MapCoverage>, ctx: &DetailCtx<'_>) -> Option<Row> {
    let coverage = coverage?;
    let percent = percent_text(coverage.mapped_fraction, ctx.catalog.lang());
    let source = if coverage.source.is_empty() {
        MISSING
    } else {
        &coverage.source
    };
    let derived = Provenance::Derived {
        model: pandora_model::ModelId("map-coverage-mask".to_owned()),
        inputs: Vec::new(),
    };
    Some(make_row(
        ctx.catalog.tr(ui::ROW_MAP, &[]),
        ctx.catalog.tr(
            ui::MAP_MAPPED,
            &[("percent", pandora_i18n::Arg::Str(&percent))],
        ),
        Some(coverage.mapped_fraction),
        &derived,
        ctx.catalog.tr(
            ui::DETAIL_MAP_COVERAGE,
            &[
                ("source", pandora_i18n::Arg::Str(source)),
                ("percent", pandora_i18n::Arg::Str(&percent)),
            ],
        ),
        ctx,
    ))
}

/// Catégorie affichée. « Masse-test » est un terme interne : on écrit « Astéroïde » ou « Météore » quand l'événement de
/// création le dit, sinon « Petit corps ».
fn category_text(view: &UiView<'_>, object: &Object, catalog: &Catalog) -> String {
    let test_mass = view
        .categories
        .get(&object.category)
        .is_some_and(|c| c.dynamics_role() == DynamicsRole::TestMass);
    if test_mass {
        // Un corps du catalogue n'a pas d'événement de création : le journal n'est pas parcouru pour lui.
        let by_user = matches!(object.provenance, Provenance::Created { .. });
        let created = view.event_log.iter().filter(|_| by_user).find(|e| {
            e.payload.get("object").and_then(serde_json::Value::as_u64) == Some(object.id.0)
                && creation_key(e).is_some()
        });
        let key = match created.and_then(creation_key) {
            Some(visitor_tx::JOURNAL_CREATION) => visitor_tx::CATEGORY,
            Some(ui::JOURNAL_CREATION_ASTEROID) => ui::CATEGORY_ASTEROID,
            Some(ui::JOURNAL_CREATION_METEOR) => ui::CATEGORY_METEOR,
            _ => ui::CATEGORY_SMALL_BODY,
        };
        return catalog.tr(key, &[]);
    }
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
        marks: Vec::new(),
        quiet: Vec::new(),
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

fn valid_g(g: f64) -> Option<f64> {
    (g.is_finite() && g > 0.0).then_some(g)
}

/// Masse : la propriété `mass`, sinon `GM / G` avec la provenance du GM. Une planète intacte dont la dynamique emploie un
/// GM effectif (lunes repliées) montre la planète seule, avec sa propre source, et dit ce que la dynamique emploie. Un GM
/// modifié par un événement (EF-16) est montré tel quel : c'est la masse que la dynamique emploie désormais, avec son badge
/// « modifié », la valeur et la source d'origine.
fn mass_row(object: &Object, g: f64, planet: Option<&PlanetMass>, ctx: &DetailCtx<'_>) -> Row {
    let lang = ctx.catalog.lang();
    let mass = object
        .properties
        .get(&pandora_model::PropertyKey::new(keys::MASS));
    let gm = object
        .properties
        .get(&pandora_model::PropertyKey::new(keys::GM));
    // Planète intacte : son GM est encore celui que la table connaît, et aucun événement ne l'a écrit (un événement qui remet la
    // même valeur reste « modifié », EF-44).
    let alone = match (mass, gm, planet) {
        (None, Some(q), Some(p))
            if q.value_si == p.effective_gm_m3_per_s2
                && q.provenance.badge() != BadgeKind::Modified =>
        {
            Some(p)
        }
        _ => None,
    };
    let (value_si, provenance, from_gm) = match (mass, gm, valid_g(g)) {
        (Some(q), _, _) => (Some(q.value_si), &q.provenance, false),
        (None, Some(q), Some(g)) => match alone {
            Some(p) => (Some(p.alone.value_si / g), &p.alone.provenance, true),
            None => (Some(q.value_si / g), &q.provenance, true),
        },
        _ => (None, &object.provenance, false),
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
    if let (Some(p), Some(gm), Some(g)) = (alone, gm, valid_g(g)) {
        parts.push(effective_text(p, gm.value_si / g, ctx));
    }
    if let (None, Some(p), Some(g)) = (mass, planet, valid_g(g))
        && origin_hides_moons(provenance)
    {
        parts.push(original_effective_text(p, g, &inner));
    }
    make_row(
        ctx.catalog.tr(ui::ROW_MASS, &[]),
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

/// Après un événement : la valeur d'origine est un GM effectif dont la provenance ne détaille pas les lunes (Mars, `Real`) ;
/// celle des autres planètes (`Derived`) les cite déjà.
fn origin_hides_moons(provenance: &Provenance) -> bool {
    matches!(
        provenance.origin(),
        Some(pandora_model::Original::Quantity(q)) if q.provenance.badge() == BadgeKind::Real
    )
}

fn moon_names(planet: &PlanetMass, ctx: &DetailCtx<'_>) -> String {
    planet
        .included_moons
        .iter()
        .map(|id| crate::format::folded_moon_name(ctx.catalog, id))
        .collect::<Vec<_>>()
        .join(", ")
}

/// « La valeur d'origine comprend les lunes A, B ; planète seule : M. » puis la source de la planète seule.
fn original_effective_text(planet: &PlanetMass, g: f64, ctx: &DetailCtx<'_>) -> String {
    let lang = ctx.catalog.lang();
    let alone = format_value(planet.alone.value_si / g, DisplayUnit::Kg, lang);
    let text = ctx.catalog.tr(
        ui::DETAIL_MASS_ORIGINAL_EFFECTIVE,
        &[
            ("moons", pandora_i18n::Arg::Str(&moon_names(planet, ctx))),
            ("mass", pandora_i18n::Arg::Str(&alone)),
        ],
    );
    format!("{text} {}", detail(&planet.alone.provenance, ctx))
}

/// « La dynamique emploie la masse effective M : la planète plus les lunes A, B… » (CA-131) ; rien sans lune listée.
fn effective_text(planet: &PlanetMass, effective_kg: f64, ctx: &DetailCtx<'_>) -> String {
    let moons = moon_names(planet, ctx);
    ctx.catalog.tr(
        ui::DETAIL_MASS_EFFECTIVE,
        &[
            (
                "mass",
                pandora_i18n::Arg::Str(&format!(
                    "{} kg",
                    scientific(effective_kg, EFFECTIVE_DIGITS, ctx.catalog.lang())
                )),
            ),
            ("moons", pandora_i18n::Arg::Str(&moons)),
        ],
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
            |q| radius_text(q.value_si, ctx.catalog.lang()),
        ),
        radius.map(|q| q.value_si),
        provenance,
        detail(provenance, ctx),
        ctx,
    )
}

/// Dans un système isolé, la vitesse et la distance se rapportent à son étoile ; ni pour l'étoile elle-même ni sans
/// étoile. Le système solaire garde les lignes au Soleil.
fn relative_to_star(
    region: Option<&Region>,
    object: ObjectId,
    speed: Row,
    distance: Row,
    catalog: &Catalog,
) -> (Option<Row>, Option<Row>) {
    let Some(region) = region.filter(|r| r.id.0 != 0) else {
        return (Some(speed), Some(distance));
    };
    if region.primary.is_none_or(|star| star == object) {
        return (None, None);
    }
    let named = |row: Row, key| Row {
        label: catalog.tr(key, &[]),
        ..row
    };
    (
        Some(named(speed, ui::ROW_SPEED_STAR)),
        Some(named(distance, ui::ROW_DISTANCE_STAR)),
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
fn event_buttons(ui: &mut egui::Ui, model: &InspectorModel, catalog: &Catalog) {
    ui.horizontal_wrapped(|ui| {
        if crate::advance::locked(ui.ctx()) {
            ui.disable();
        }
        if let Some(flyby) = model.flyby
            && tx29(ui.button(&model.flyby_label), catalog).clicked()
        {
            request_flyby(ui.ctx(), flyby, false);
        }
        if model.can_edit {
            if tx29(ui.button(&model.modify_label), catalog).clicked() {
                request_open(ui.ctx(), FormRequest::Modify(model.object));
            }
            if tx29(ui.button(&model.remove_label), catalog).clicked() {
                request_open(ui.ctx(), FormRequest::Remove(model.object));
            }
        }
        if tx29(ui.button(&model.aim_label), catalog).clicked() {
            request_open(ui.ctx(), FormRequest::Aim(model.object));
        }
        if let Some(label) = &model.disrupt_label
            && tx29(ui.button(label), catalog).clicked()
        {
            request_open(ui.ctx(), FormRequest::Disrupt(model.object));
        }
        if let Some(label) = &model.supernova_label
            && tx29(ui.button(label), catalog).clicked()
        {
            request_open(ui.ctx(), FormRequest::Supernova(model.object));
        }
        if let Some(label) = &model.destroy_label
            && tx29(ui.button(label), catalog).clicked()
        {
            request_open(ui.ctx(), FormRequest::Destroy(model.object));
        }
    });
}

/// Hauteur réservée sous la zone défilante : séparateur, boutons d'événement, « Fermer » (points).
const BUTTONS_BLOCK_HEIGHT: f32 = 96.0;
/// Plus petite hauteur de la zone défilante, points.
const MIN_SCROLL_HEIGHT: f32 = 60.0;

/// Dessine le panneau dans `max_height` points au plus ; rend `Select(None)` quand l'utilisateur clique « Fermer ». Les lignes
/// défilent seules : les boutons restent sous elles, visibles quelle que soit la hauteur de la fenêtre.
pub fn show(
    ui: &mut egui::Ui,
    model: &InspectorModel,
    max_height: f32,
    catalog: &Catalog,
) -> Vec<UiCommand> {
    egui::ScrollArea::vertical()
        .max_height((max_height - BUTTONS_BLOCK_HEIGHT).max(MIN_SCROLL_HEIGHT))
        .auto_shrink([false, true])
        .show(ui, |ui| rows_ui(ui, model));
    ui.separator();
    event_buttons(ui, model, catalog);
    if ui.button(&model.close_label).clicked() {
        vec![UiCommand::Select(None)]
    } else {
        Vec::new()
    }
}

fn rows_ui(ui: &mut egui::Ui, model: &InspectorModel) {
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
    if !model.precision.is_empty() {
        ui.separator();
        for line in &model.precision {
            ui.label(line);
        }
    }
    if !model.visitor.is_empty() {
        ui.separator();
        for line in &model.visitor {
            ui.label(line);
        }
    }
    ui.separator();
    for (index, row) in model.rows.iter().enumerate() {
        ui.horizontal_wrapped(|ui| {
            ui.weak(&row.label);
            ui.label(egui::RichText::new(&row.value).strong());
        });
        for mark in &row.marks {
            ui.label(egui::RichText::new(mark).color(badge_color(BadgeKind::Modified)));
        }
        for note in &row.quiet {
            ui.weak(note);
        }
        // Une valeur inconnue n'a pas de provenance à montrer.
        if row.badge.is_empty() {
            continue;
        }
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
    if !model.notes.is_empty() {
        ui.separator();
        for note in &model.notes {
            ui.weak(note);
        }
    }
}
