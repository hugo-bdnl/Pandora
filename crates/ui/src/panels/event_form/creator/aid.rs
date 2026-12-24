//! Aide à la création d'une étoile ou d'une planète : les valeurs en vigueur (réponse de l'hôte) deviennent la rubrique
//! de [`crate::creator::aid`], et ses actions écrivent les champs de saisie, rien d'autre.

use pandora_i18n::keys::aid as tx;
use pandora_i18n::{Arg, Catalog, Lang};
use serde_json::Value;

use crate::creator::aid::draw::{self, AidAction};
use crate::creator::aid::{
    self, AidKind, AidModel, Colours, PresetValues, SliderModel, TEMPERATURE_DIGITS, data,
    sentence, slider,
};
use crate::creator::units::{EARTH_MASS_KG, EARTH_RADIUS_M, SOLAR_LUMINOSITY_W, SOLAR_RADIUS_M};
use crate::creator::{Assessed, CreatorKind, DefaultMark, Linked};
use crate::format::MISSING;

use super::super::number::parse_number;
use super::model::displayed;
use super::{CreatorState, input_text};

const CELSIUS_ZERO_K: f64 = 273.15;
const PERCENT: f64 = 100.0;

fn kind(state: &CreatorState) -> AidKind {
    match state.kind {
        CreatorKind::Star => AidKind::Star,
        CreatorKind::Planet => AidKind::Planet,
    }
}

fn percent(text: &str) -> Option<f64> {
    parse_number(text).filter(|v| (0.0..=PERCENT).contains(v))
}

/// Les champs portent-ils exactement les valeurs du préréglage ?
fn active(state: &CreatorState, values: PresetValues) -> bool {
    let is = |text: &str, wanted: f64| parse_number(text) == Some(wanted);
    match values {
        PresetValues::Star { mass_solar } => is(&state.mass, mass_solar),
        PresetValues::Planet {
            mass_earths,
            ice,
            gas,
        } => is(&state.mass, mass_earths) && is(&state.ice, ice) && is(&state.gas, gas),
        PresetValues::Small { .. } => false,
    }
}

fn slider_bounds(state: &CreatorState) -> (f64, f64) {
    match state.kind {
        CreatorKind::Star => data::STAR_SLIDER,
        CreatorKind::Planet => data::planet_slider(percent(&state.gas).unwrap_or(0.0) / PERCENT),
    }
}

fn slider_model(state: &CreatorState, catalog: &Catalog) -> SliderModel {
    let mass = parse_number(&state.mass);
    let value = mass.map_or_else(
        || MISSING.to_owned(),
        |m| crate::creator::texts::value_text(m, catalog.lang()),
    );
    let caption = match state.kind {
        CreatorKind::Star => tx::CAPTION_SOLAR,
        CreatorKind::Planet => tx::CAPTION_EARTH,
    };
    SliderModel {
        accessible: catalog.tr(tx::SLIDER_MASS, &[]),
        caption: catalog.tr(caption, &[("value", Arg::Str(&value))]),
        position: slider::position(mass.unwrap_or(0.0), slider_bounds(state)),
    }
}

fn number_of(assessed: &Assessed, field: &str) -> Option<f64> {
    assessed.payload.get(field).and_then(Value::as_f64)
}

fn set_by_user(assessed: &Assessed, field: &str) -> bool {
    assessed.payload.get(field).is_some()
}

fn colours(a: &Assessed) -> Colours {
    Colours {
        body: a.colour_linear_srgb,
        reference: a.reference_colour_linear_srgb,
    }
}

fn star(model: &mut AidModel, state: &CreatorState, a: &Assessed, catalog: &Catalog) {
    let (Some(mass_solar), Some(radius), Some(temperature), Some(watts)) = (
        number_of(a, "mass_solar"),
        a.value(Linked::Radius),
        a.value(Linked::Temperature),
        a.luminosity_w,
    ) else {
        return;
    };
    let lang = catalog.lang();
    let key = sentence::star(sentence::StarValues {
        mass_solar,
        temperature_k: temperature.value_si,
        unlocked: set_by_user(a, "radius_m") || set_by_user(a, "effective_temperature_k"),
    });
    let diameters = aid::number(radius.value_si / SOLAR_RADIUS_M, 2, lang);
    let celsius = aid::number(
        temperature.value_si - CELSIUS_ZERO_K,
        TEMPERATURE_DIGITS,
        lang,
    );
    let light = aid::number(watts / SOLAR_LUMINOSITY_W, 2, lang);
    model.sentences = vec![catalog.tr(
        key,
        &[
            ("d", Arg::Str(&diameters)),
            ("c", Arg::Str(&celsius)),
            ("l", Arg::Str(&light)),
        ],
    )];
    model.comparison = aid::compare(
        state.name.trim(),
        2.0 * radius.value_si,
        data::SUN,
        colours(a),
        catalog,
    );
}

fn planet(model: &mut AidModel, state: &CreatorState, a: &Assessed, catalog: &Catalog) {
    let (Some(mass_kg), Some(radius)) = (number_of(a, "mass_kg"), a.value(Linked::Radius)) else {
        return;
    };
    let earths = mass_kg / EARTH_MASS_KG;
    let radius_earths = radius.value_si / EARTH_RADIUS_M;
    let key = sentence::planet(sentence::PlanetValues {
        mass_earths: earths,
        ice: number_of(a, "ice_fraction").unwrap_or(0.0),
        gas: number_of(a, "gas_fraction").unwrap_or(0.0),
        radius_unlocked: set_by_user(a, "radius_m"),
        radius_extrapolated: radius.mark == DefaultMark::Extrapolated,
    });
    let lang: Lang = catalog.lang();
    let diameters = aid::number(radius_earths, 2, lang);
    let gravity = aid::number(earths / (radius_earths * radius_earths), 2, lang);
    model.sentences = vec![catalog.tr(
        key,
        &[("d", Arg::Str(&diameters)), ("g", Arg::Str(&gravity))],
    )];
    model.comparison = aid::compare(
        state.name.trim(),
        2.0 * radius.value_si,
        data::EARTH,
        colours(a),
        catalog,
    );
}

fn build(state: &CreatorState, catalog: &Catalog) -> AidModel {
    let mut model = aid::presets_of(kind(state), |v| active(state, v), catalog);
    model.slider = Some(slider_model(state, catalog));
    // Saisie illisible ou refusée : ni comparaison ni phrase, plutôt qu'une phrase fausse.
    // En marche, la réponse précédente reste affichée le temps du calcul (sans clignoter) ; calcul perdu, elle ne viendra
    // plus : seule celle de la saisie courante compte.
    let outdated = state.evaluator_lost && state.current_assessment().is_none();
    let assessed = state
        .draft()
        .filter(|_| !outdated)
        .and_then(|_| displayed(state));
    if let Some(a) = assessed {
        match state.kind {
            CreatorKind::Star => star(&mut model, state, a, catalog),
            CreatorKind::Planet => planet(&mut model, state, a, catalog),
        }
    }
    model
}

/// Ce dont la rubrique dépend : la saisie affichée et la réponse de l'hôte.
fn key(state: &CreatorState, catalog: &Catalog) -> Vec<String> {
    vec![
        format!("{:?}", catalog.lang()),
        state.name.clone(),
        state.mass.clone(),
        state.ice.clone(),
        state.gas.clone(),
        state.draft().is_some().to_string(),
        state
            .draft()
            .filter(|_| state.evaluator_lost)
            .map_or_else(String::new, |d| format!("lost {}", d.revision)),
        state
            .assessment
            .as_ref()
            .map_or_else(String::new, |a| a.revision.to_string()),
    ]
}

fn localized(value: f64, lang: Lang) -> String {
    let text = input_text(value);
    if lang == Lang::Fr {
        text.replace('.', ",")
    } else {
        text
    }
}

fn apply(state: &mut CreatorState, action: AidAction, lang: Lang) {
    match action {
        AidAction::None => {}
        AidAction::Preset(index) => match kind(state).presets().get(index).map(|p| p.values) {
            Some(PresetValues::Star { mass_solar }) => state.mass = localized(mass_solar, lang),
            Some(PresetValues::Planet {
                mass_earths,
                ice,
                gas,
            }) => {
                state.mass = localized(mass_earths, lang);
                state.ice = localized(ice, lang);
                state.gas = localized(gas, lang);
            }
            Some(PresetValues::Small { .. }) | None => {}
        },
        AidAction::Slide(position) => {
            state.mass = localized(slider::value(position, slider_bounds(state)), lang);
        }
    }
}

/// Dessine la rubrique et applique l'action de l'image.
pub(super) fn show(ui: &mut egui::Ui, state: &mut CreatorState, catalog: &Catalog) {
    let key = key(state, catalog);
    let mut cache = std::mem::take(&mut state.aid);
    let action = draw::show(ui, "creator-aid", cache.get(key, || build(state, catalog)));
    state.aid = cache;
    apply(state, action, catalog.lang());
}
