//! Modèle d'affichage du formulaire du créateur : valeurs liées et cadenas, marques, valeurs calculées, avertissements
//! avant validation (spec 005 § 6). Pur : les nombres viennent de la saisie et de la réponse de l'hôte.

use pandora_i18n::keys::{creator as tx, ui};
use pandora_i18n::{Arg, Catalog};

use crate::creator::texts::{self, value_text};
use crate::creator::units::{PERCENT, SOLAR_LUMINOSITY_W};
use crate::creator::{Assessed, CreatorKind, DefaultMark, Linked};
use crate::events_view::DateInput;
use crate::format::{MISSING, plain_number};
use crate::ui::UiView;

use super::super::number::parse_number;
use super::super::refusal::Reason;
use super::super::when::WhenMode;
use super::payload;
use super::refusal::from_core;
use super::{CreatorState, is_massive};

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

/// Noms des corps proposés comme centre ou référence : massifs, sauf l'astre modifié.
pub fn bodies(
    state: &CreatorState,
    view: &UiView<'_>,
    catalog: &Catalog,
) -> Vec<(pandora_model::ObjectId, String)> {
    view.objects
        .iter()
        .filter(|o| Some(o.id) != state.modify && is_massive(view, o))
        .map(|o| (o.id, crate::names::display_name(o, catalog)))
        .collect()
}

fn row(
    state: &CreatorState,
    linked: Linked,
    assessed: Option<&Assessed>,
    catalog: &Catalog,
) -> LinkedRow {
    let input = state.linked.get(&linked).cloned().unwrap_or_default();
    let (unit, factor) = state.kind.unit(linked, catalog);
    let label = super::refusal::field_label(super::refusal::CreatorField::Linked(linked), catalog);
    let value = assessed.and_then(|a| a.value(linked));
    let computed = match value {
        Some(v) if !input.unlocked => value_text(v.value_si / factor, catalog.lang()),
        _ => MISSING.to_owned(),
    };
    let mut marks = Vec::new();
    if input.unlocked {
        let key = if linked.has_law() {
            tx::TX01_OFF_MODEL
        } else {
            tx::TX20_USER_SET
        };
        marks.push(catalog.tr(key, &[]));
    } else {
        match value.map(|v| v.mark) {
            Some(DefaultMark::Extrapolated) => marks.push(catalog.tr(tx::TX02_EXTRAPOLATED, &[])),
            Some(DefaultMark::Convention) => marks.push(catalog.tr(tx::TX05_CONVENTION, &[])),
            _ => {}
        }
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
    }
}

fn luminosity_row(state: &CreatorState, watts: f64, catalog: &Catalog) -> ComputedRow {
    let lang = catalog.lang();
    let value = format!(
        "{} W ({} L☉)",
        value_text(watts, lang),
        value_text(watts / SOLAR_LUMINOSITY_W, lang)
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

/// Avertissements avant validation, dans l'ordre : stabilité, débit, dissolution.
fn warnings(assessed: &Assessed, view: &UiView<'_>, catalog: &Catalog) -> Vec<String> {
    let mut out: Vec<String> = assessed
        .warnings
        .iter()
        .map(|(criterion, bodies)| {
            let names = bodies
                .iter()
                .map(|id| texts::name_of(view, catalog, *id))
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
    out.extend(assessed.intruded_systems.iter().map(|id| {
        let planet = texts::name_of(view, catalog, *id);
        catalog.tr(tx::TX10_DISSOLUTION, &[("planet", Arg::Str(&planet))])
    }));
    out
}

fn criterion_key(criterion: u8) -> &'static str {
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

pub fn model(state: &CreatorState, view: &UiView<'_>, catalog: &Catalog) -> CreatorModel {
    // La dernière réponse reste affichée pendant qu'une nouvelle se calcule : pas de clignotement.
    let assessed = state
        .assessment
        .as_ref()
        .and_then(|a| a.result.as_ref().ok());
    let rows = state
        .kind
        .linked()
        .iter()
        .map(|l| row(state, *l, assessed, catalog))
        .collect();
    let mut computed = Vec::new();
    let mut notes = Vec::new();
    notes.extend(star_domain(state, view, catalog));
    let mut list = Vec::new();
    if let Some(a) = assessed {
        match state.kind {
            CreatorKind::Star => {
                computed.extend(a.luminosity_w.map(|w| luminosity_row(state, w, catalog)))
            }
            CreatorKind::Planet => computed.push(equilibrium_row(a, view, catalog)),
        }
        list = warnings(a, view, catalog);
        if a.preview {
            notes.push(catalog.tr(tx::TX06_PREVIEW, &[]));
        }
    }
    if dated_elsewhere(state, view) {
        notes.push(catalog.tr(tx::INSTANT_NOTE, &[]));
    }
    CreatorModel {
        rows,
        rock: rock(state, catalog),
        computed,
        warnings: list,
        notes,
        refusal: refusal(state, view, catalog),
        pending: assessed.is_none().then(|| catalog.tr(tx::PENDING, &[])),
    }
}
