//! Modèle d'affichage du formulaire du créateur : valeurs liées et cadenas, marques, valeurs calculées, avertissements
//! avant validation (spec 005 § 6). Pur : les nombres viennent de la saisie et de la réponse de l'hôte.

use pandora_i18n::keys::{creator as tx, ui};
use pandora_i18n::{Arg, Catalog};
use pandora_model::{ObjectId, PropertyKey, keys};

use crate::creator::texts::{self, value_text};
use crate::creator::units::{PERCENT, SOLAR_LUMINOSITY_W};
use crate::creator::{Assessed, CreatorKind, DefaultMark, Linked};
use crate::events_view::DateInput;
use crate::format::{MISSING, plain_number};
use crate::panels::inspector_creator::{is_convention, luminosity};
use crate::ui::UiView;

use super::super::number::parse_number;
use super::super::refusal::Reason;
use super::super::when::WhenMode;
use super::payload;
use super::refusal::from_core;
use super::{CreatorState, PlacementChoice, SOLAR_SYSTEM, is_massive};

/// Décimales du domaine d'étoile (même écriture que le formulaire d'E1).
const DOMAIN_DECIMALS: usize = 3;

/// Une valeur liée et son cadenas.
#[derive(Debug, Clone, PartialEq)]
pub struct LinkedRow {
    pub linked: Linked,
    pub label: String,
    pub unit: String,
    pub unlocked: bool,
    /// Valeur calculée, affichée quand la valeur est verrouillée.
    pub computed: String,
    /// « calculé » ou « fixé par vous ».
    pub lock_label: String,
    /// Infobulle et nom accessible du cadenas.
    pub lock_hint: String,
    pub marks: Vec<String>,
    /// Indications discrètes (convention) : ni avertissement, ni marque « hors modèle ».
    pub quiet: Vec<String>,
}

/// Une valeur toujours calculée, avec son origine.
#[derive(Debug, Clone, PartialEq)]
pub struct ComputedRow {
    /// Vide : la valeur est la phrase entière.
    pub label: String,
    pub value: String,
    pub badge: String,
    pub detail: String,
    pub marks: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct CreatorModel {
    pub rows: Vec<LinkedRow>,
    /// « Roche : … % » d'une planète.
    pub rock: Option<String>,
    pub computed: Vec<ComputedRow>,
    /// Avertissements avant validation (TX-07 à TX-10), jamais bloquants.
    pub warnings: Vec<String>,
    /// Aperçu (TX-06), date d'évaluation, domaine d'une étoile.
    pub notes: Vec<String>,
    /// Saisie refusée (TX-19).
    pub refusal: Option<String>,
    pub pending: Option<String>,
}

pub fn title(state: &CreatorState, view: &UiView<'_>, catalog: &Catalog) -> String {
    match (state.modify, state.kind) {
        (Some(id), _) => {
            let name = texts::name_of(view, catalog, id);
            catalog.tr(tx::TITLE_MODIFY, &[("name", Arg::Str(&name))])
        }
        (None, CreatorKind::Star) => catalog.tr(tx::TITLE_STAR, &[]),
        (None, CreatorKind::Planet) => catalog.tr(tx::TITLE_PLANET, &[]),
    }
}

/// Noms des corps proposés comme centre ou référence : massifs, sauf l'astre modifié. Une création choisit parmi toutes
/// les régions ; un astre modifié reste dans la sienne.
pub fn bodies(
    state: &CreatorState,
    view: &UiView<'_>,
    catalog: &Catalog,
) -> Vec<(pandora_model::ObjectId, String)> {
    let region = state
        .modify
        .and_then(|id| view.objects.get(id))
        .map(|o| o.region);
    view.objects
        .iter()
        .filter(|o| Some(o.id) != state.modify && is_massive(view, o))
        .filter(|o| region.is_none_or(|r| o.region == r))
        .map(|o| (o.id, crate::names::display_name(o, catalog)))
        .collect()
}

/// Corps proposés en paire avec le centre : les autres.
pub fn pair_bodies(
    state: &CreatorState,
    view: &UiView<'_>,
    catalog: &Catalog,
) -> Vec<(ObjectId, String)> {
    let mut out = bodies(state, view, catalog);
    let region = |id: ObjectId| view.objects.get(id).map(|o| o.region);
    let centre = state.centre.and_then(region);
    out.retain(|(id, _)| Some(*id) != state.centre && (centre.is_none() || region(*id) == centre));
    out
}

/// Valeur en vigueur d'une grandeur liée et sa marque : celle de l'évaluation, sinon celle de l'astre modifié.
fn value_now(
    state: &CreatorState,
    view: &UiView<'_>,
    linked: Linked,
    assessed: Option<&Assessed>,
) -> Option<(f64, DefaultMark)> {
    if let Some(value) = assessed.and_then(|a| a.value(linked)) {
        return Some((value.value_si, value.mark));
    }
    let quantity = view
        .objects
        .get(state.modify?)?
        .properties
        .get(&PropertyKey::new(linked.key()))?;
    let mark = if state.extrapolated.contains(linked.key()) {
        DefaultMark::Extrapolated
    } else if is_convention(&quantity.provenance) {
        DefaultMark::Convention
    } else {
        DefaultMark::Law
    };
    Some((quantity.value_si, mark))
}

fn row(
    state: &CreatorState,
    view: &UiView<'_>,
    linked: Linked,
    assessed: Option<&Assessed>,
    catalog: &Catalog,
) -> LinkedRow {
    let input = state.linked.get(&linked).cloned().unwrap_or_default();
    let (unit, factor) = state.kind.unit(linked, catalog);
    let label = super::refusal::field_label(super::refusal::CreatorField::Linked(linked), catalog);
    let value = value_now(state, view, linked, assessed);
    let computed = match value {
        Some((v, _)) if !input.unlocked => value_text(v / factor, catalog.lang()),
        _ => MISSING.to_owned(),
    };
    let convention = !input.unlocked && matches!(value, Some((_, DefaultMark::Convention)));
    let mut marks = Vec::new();
    let mut quiet = Vec::new();
    if input.unlocked {
        let key = if linked.has_law() {
            tx::TX01_OFF_MODEL
        } else {
            tx::TX20_USER_SET
        };
        marks.push(catalog.tr(key, &[]));
    } else if matches!(value, Some((_, DefaultMark::Extrapolated))) {
        marks.push(catalog.tr(tx::TX02_EXTRAPOLATED, &[]));
    } else if convention {
        quiet.push(catalog.tr(tx::TX05_CONVENTION, &[]));
    }
    if let Some(a) = assessed {
        if linked == Linked::Temperature && a.temperature_outside_photometry_table {
            marks.push(catalog.tr(tx::TX14_BRIGHTNESS, &[]));
        }
        if linked == Linked::Rotation && a.exceeds_cohesion_limit {
            marks.push(catalog.tr(tx::TX18_COHESION, &[]));
        }
    }
    let (lock_label, hint_key) = if input.unlocked {
        (tx::UNLOCKED, tx::LOCK_HINT)
    } else if convention {
        (tx::DEFAULT_VALUE, tx::DEFAULT_HINT)
    } else {
        (tx::LOCKED, tx::UNLOCK_HINT)
    };
    LinkedRow {
        linked,
        lock_label: catalog.tr(lock_label, &[]),
        lock_hint: catalog.tr(hint_key, &[("field", Arg::Str(&label))]),
        label,
        unit,
        unlocked: input.unlocked,
        computed,
        marks,
        quiet,
    }
}

fn luminosity_row(state: &CreatorState, watts: f64, catalog: &Catalog) -> ComputedRow {
    let lang = catalog.lang();
    let solar = value_text(watts / SOLAR_LUMINOSITY_W, lang);
    let value = format!(
        "{} W ({})",
        value_text(watts, lang),
        catalog.tr(tx::SOLAR_LUMINOSITIES, &[("value", Arg::Str(&solar))])
    );
    let off_model: Vec<String> = [Linked::Radius, Linked::Temperature]
        .iter()
        .filter(|l| state.linked.get(l).is_some_and(|i| i.unlocked))
        .map(|l| texts::quantity_name(l.key(), catalog).to_lowercase())
        .collect();
    let model = catalog.tr(tx::MODEL_LUMINOSITY, &[]);
    let inputs = [Linked::Radius, Linked::Temperature]
        .map(|l| texts::quantity_name(l.key(), catalog).to_lowercase())
        .join(", ");
    ComputedRow {
        label: catalog.tr(tx::LUMINOSITY, &[]),
        value,
        badge: catalog.tr(ui::BADGE_DERIVED, &[]),
        detail: catalog.tr(
            ui::DETAIL_DERIVED,
            &[("model", Arg::Str(&model)), ("inputs", Arg::Str(&inputs))],
        ),
        marks: (!off_model.is_empty())
            .then(|| texts::from_off_model(&off_model.join(", "), catalog))
            .into_iter()
            .collect(),
    }
}

fn equilibrium_row(assessed: &Assessed, view: &UiView<'_>, catalog: &Catalog) -> ComputedRow {
    let (badge, detail) = texts::equilibrium_origin(catalog);
    let inputs: Vec<_> = assessed
        .off_model_stars
        .iter()
        .map(|id| (*id, pandora_model::keys::LUMINOSITY.to_owned()))
        .collect();
    ComputedRow {
        label: String::new(),
        value: texts::equilibrium(assessed.equilibrium_temperature_k, catalog),
        badge,
        detail,
        marks: texts::from_off_model_inputs(&inputs, view, catalog)
            .into_iter()
            .collect(),
    }
}

/// La saisie crée un système isolé, ou place ou modifie un astre dans l'un d'eux (TX-12).
fn in_isolated_system(state: &CreatorState, view: &UiView<'_>) -> bool {
    if state.placement == PlacementChoice::Isolated {
        return true;
    }
    let region = match state.modify {
        Some(id) => view.objects.get(id).map_or(0, |o| o.region.0),
        None => payload::region(state, view).unwrap_or(SOLAR_SYSTEM.0),
    };
    region != SOLAR_SYSTEM.0
}

/// Avertissement que la validation suppose lu : comparé sans sa mise en forme (un débit arrondi autrement n'est pas
/// un nouvel avertissement).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Alert {
    Unstable(u8, ObjectId),
    NotEvaluated,
    Slowdown,
    Dissolution(ObjectId),
    Cohesion,
    Brightness,
    Extrapolated(Linked),
    /// TX-13.
    Neglected,
}

/// La réponse à montrer : la dernière, sauf quand la saisie ne change plus rien.
pub(super) fn displayed(state: &CreatorState) -> Option<&Assessed> {
    if state.unchanged() {
        return None;
    }
    state.assessment.as_ref()?.result.as_ref().ok()
}

/// TX-13 : système créé, ou alourdi, au-delà du seuil.
fn neglected(a: &Assessed) -> bool {
    a.neglected_attraction || a.isolated.is_some_and(|i| i.neglected_above_threshold)
}

/// Avertissements que le formulaire affiche.
pub(crate) fn alerts(state: &CreatorState) -> Vec<Alert> {
    let Some(a) = displayed(state) else {
        return Vec::new();
    };
    let unstable = a
        .warnings
        .iter()
        .flat_map(|(criterion, bodies)| bodies.iter().map(|id| Alert::Unstable(*criterion, *id)));
    let extrapolated = a
        .values
        .iter()
        .filter(|v| v.mark == DefaultMark::Extrapolated)
        .filter(|v| state.linked.get(&v.linked).is_some_and(|i| !i.unlocked))
        .map(|v| Alert::Extrapolated(v.linked));
    unstable
        .chain((!a.not_evaluated.is_empty()).then_some(Alert::NotEvaluated))
        .chain(a.warns_slowdown.then_some(Alert::Slowdown))
        .chain(a.intruded_systems.iter().map(|id| Alert::Dissolution(*id)))
        .chain(a.exceeds_cohesion_limit.then_some(Alert::Cohesion))
        .chain(
            a.temperature_outside_photometry_table
                .then_some(Alert::Brightness),
        )
        .chain(extrapolated)
        .chain(neglected(a).then_some(Alert::Neglected))
        .collect()
}

/// Nom d'un astre cité : celui qui est saisi pour l'astre en cours de création, qui n'existe pas encore.
fn cited_name(
    state: &CreatorState,
    assessed: &Assessed,
    view: &UiView<'_>,
    catalog: &Catalog,
    id: ObjectId,
) -> String {
    if state.modify.is_none() && assessed.body == Some(id) {
        state.name.trim().to_owned()
    } else {
        texts::name_of(view, catalog, id)
    }
}

/// Avertissements avant validation, dans l'ordre : stabilité (une ligne par critère), débit, dissolution.
fn warnings(
    state: &CreatorState,
    assessed: &Assessed,
    view: &UiView<'_>,
    catalog: &Catalog,
) -> Vec<String> {
    let mut by_criterion: Vec<(u8, Vec<ObjectId>)> = Vec::new();
    for (criterion, bodies) in &assessed.warnings {
        let at = by_criterion
            .iter()
            .position(|(c, _)| c == criterion)
            .unwrap_or_else(|| {
                by_criterion.push((*criterion, Vec::new()));
                by_criterion.len() - 1
            });
        let listed = &mut by_criterion[at].1;
        for id in bodies {
            if !listed.contains(id) {
                listed.push(*id);
            }
        }
    }
    let mut out: Vec<String> = by_criterion
        .iter()
        .map(|(criterion, bodies)| {
            // L'astre en cours de saisie d'abord.
            let typed = |id: &&ObjectId| assessed.body == Some(**id);
            let names = bodies
                .iter()
                .filter(typed)
                .chain(bodies.iter().filter(|id| !typed(id)))
                .map(|id| cited_name(state, assessed, view, catalog, *id))
                .collect::<Vec<_>>()
                .join(", ");
            let criterion = catalog.tr(criterion_key(*criterion), &[]);
            catalog.tr(
                tx::TX07_UNSTABLE,
                &[
                    ("bodies", Arg::Str(&names)),
                    ("criterion", Arg::Str(&criterion)),
                ],
            )
        })
        .collect();
    if !assessed.not_evaluated.is_empty() {
        out.push(catalog.tr(tx::TX08_NOT_EVALUATED, &[]));
    }
    if assessed.warns_slowdown {
        out.push(texts::slowdown(assessed.years_per_s, catalog));
    }
    if neglected(assessed) {
        out.push(catalog.tr(tx::TX13_TOO_MASSIVE, &[]));
    }
    out.extend(assessed.intruded_systems.iter().map(|id| {
        let planet = texts::name_of(view, catalog, *id);
        catalog.tr(tx::TX10_DISSOLUTION, &[("planet", Arg::Str(&planet))])
    }));
    out
}

pub(crate) fn criterion_key(criterion: u8) -> &'static str {
    match criterion {
        1 => tx::CRITERION_1,
        2 => tx::CRITERION_2,
        3 => tx::CRITERION_3,
        4 => tx::CRITERION_4,
        5 => tx::CRITERION_5,
        6 => tx::CRITERION_6,
        _ => tx::CRITERION_7,
    }
}

/// L'événement est-il daté d'un autre instant que celui de l'évaluation ?
fn dated_elsewhere(state: &CreatorState, view: &UiView<'_>) -> bool {
    state.when.mode == WhenMode::Date
        && matches!((view.tdb_of_text)(state.when.text.trim()),
            DateInput::Tdb(t) if t != view.t_tdb_s)
}

fn star_domain(state: &CreatorState, view: &UiView<'_>, catalog: &Catalog) -> Option<String> {
    if state.kind != CreatorKind::Star {
        return None;
    }
    let solar = parse_number(&state.mass)?;
    let (min, max) = view.event_limits.star_domain_solar;
    (solar > 0.0 && (solar < min || solar > max)).then(|| {
        let text = |v| plain_number(v, DOMAIN_DECIMALS, catalog.lang());
        catalog.tr(
            ui::FORM_STAR_OUT_OF_DOMAIN,
            &[("min", Arg::Str(&text(min))), ("max", Arg::Str(&text(max)))],
        )
    })
}

/// Refus affiché à la saisie : champ illisible, ou refus du noyau pour la saisie courante.
fn refusal(state: &CreatorState, view: &UiView<'_>, catalog: &Catalog) -> Option<String> {
    if state.evaluator_lost {
        return Some(catalog.tr(tx::EVALUATOR_LOST, &[]));
    }
    match payload::build(state, view) {
        Err(local) => (local.reason != Reason::NothingChanged).then(|| local.message(catalog)),
        Ok(_) => match &state.current_assessment()?.result {
            Err(core) => Some(from_core(state, view, core).message(catalog)),
            Ok(_) => None,
        },
    }
}

fn rock(state: &CreatorState, catalog: &Catalog) -> Option<String> {
    if state.kind != CreatorKind::Planet {
        return None;
    }
    let rock = match (parse_number(&state.ice), parse_number(&state.gas)) {
        (Some(ice), Some(gas)) if ice >= 0.0 && gas >= 0.0 && ice + gas <= PERCENT => {
            value_text(PERCENT - ice - gas, catalog.lang())
        }
        _ => MISSING.to_owned(),
    };
    Some(catalog.tr(tx::ROCK, &[("value", Arg::Str(&rock))]))
}

/// Valeurs calculées d'une modification où rien n'est encore changé : celles de l'astre tel qu'il est.
fn current_rows(state: &CreatorState, view: &UiView<'_>, catalog: &Catalog) -> Vec<ComputedRow> {
    let Some(object) = state.modify.and_then(|id| view.objects.get(id)) else {
        return Vec::new();
    };
    match state.kind {
        CreatorKind::Star => object
            .properties
            .get(&PropertyKey::new(keys::LUMINOSITY))
            .map(|stored| {
                let watts = luminosity(object).map_or(stored.value_si, |(watts, _)| watts);
                luminosity_row(state, watts, catalog)
            })
            .into_iter()
            .collect(),
        CreatorKind::Planet => state
            .equilibrium
            .map(|temperature| {
                let (badge, detail) = texts::equilibrium_origin(catalog);
                ComputedRow {
                    label: String::new(),
                    value: texts::equilibrium(temperature, catalog),
                    badge,
                    detail,
                    marks: Vec::new(),
                }
            })
            .into_iter()
            .collect(),
    }
}

pub fn model(state: &CreatorState, view: &UiView<'_>, catalog: &Catalog) -> CreatorModel {
    // La dernière réponse reste affichée pendant qu'une nouvelle se calcule : pas de clignotement.
    let assessed = displayed(state);
    let rows = state
        .kind
        .linked()
        .iter()
        .map(|l| row(state, view, *l, assessed, catalog))
        .collect();
    let mut computed = Vec::new();
    let mut notes = Vec::new();
    if in_isolated_system(state, view) {
        notes.push(catalog.tr(tx::TX12_ISOLATED, &[]));
    }
    notes.extend(star_domain(state, view, catalog));
    if state.unbound && state.placement == PlacementChoice::Orbit {
        notes.push(catalog.tr(tx::UNBOUND, &[]));
    }
    let mut list = Vec::new();
    if let Some(a) = assessed {
        match state.kind {
            CreatorKind::Star => {
                computed.extend(a.luminosity_w.map(|w| luminosity_row(state, w, catalog)))
            }
            CreatorKind::Planet => computed.push(equilibrium_row(a, view, catalog)),
        }
        list = warnings(state, a, view, catalog);
        if a.preview {
            notes.push(catalog.tr(tx::TX06_PREVIEW, &[]));
        }
    } else if state.unchanged() {
        computed = current_rows(state, view, catalog);
    }
    if dated_elsewhere(state, view) {
        notes.push(catalog.tr(tx::INSTANT_NOTE, &[]));
    }
    // En attente seulement pendant un vrai calcul : ni refus, ni saisie sans changement.
    let waiting = !state.evaluator_lost
        && !state.unchanged()
        && state.draft().is_some()
        && state.current_assessment().is_none();
    CreatorModel {
        rows,
        rock: rock(state, catalog),
        computed,
        warnings: list,
        notes,
        refusal: refusal(state, view, catalog),
        pending: waiting.then(|| catalog.tr(tx::PENDING, &[])),
    }
}
