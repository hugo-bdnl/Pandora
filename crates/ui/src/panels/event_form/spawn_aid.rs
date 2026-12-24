//! Aide à la création d'un astéroïde ou d'un météore (pas du tir depuis la fiche d'un corps) : masse et rayon saisis
//! deviennent la rubrique de [`crate::creator::aid`], et ses actions écrivent ces deux champs, rien d'autre.

use std::f64::consts::PI;

use pandora_i18n::keys::aid as tx;
use pandora_i18n::{Arg, Catalog, Lang};

use crate::creator::aid::draw::{self, AidAction};
use crate::creator::aid::{
    self, AidKind, AidModel, Colours, PresetValues, SliderModel, data, sentence, slider,
};
use crate::events_view::SpawnKindView;
use crate::format::MISSING;

use super::number::{mass_text, parse_number};
use super::spawn::SpawnState;
use super::spawn_input::{quantity, radius_unit};

fn kind(state: &SpawnState) -> Option<AidKind> {
    match state.kind {
        _ if state.launch => None,
        SpawnKindView::Asteroid => Some(AidKind::Asteroid),
        SpawnKindView::Meteor => Some(AidKind::Meteor),
        SpawnKindView::Planet | SpawnKindView::Star => None,
    }
}

fn positive(text: &str) -> Option<f64> {
    parse_number(text).filter(|v| *v > 0.0)
}

/// Diamètre (m) et masse volumique (kg/m³) des champs.
fn sizes(state: &SpawnState) -> Option<(f64, Option<f64>)> {
    let radius = positive(&state.radius)? * radius_unit(state.kind).1;
    // Une saisie démesurée (« 1e306 » km) déborde : ni diamètre, ni masse volumique.
    let diameter = Some(2.0 * radius).filter(|d| d.is_finite())?;
    let volume = Some(4.0 / 3.0 * PI * radius.powi(3)).filter(|v| v.is_finite());
    let density = volume.and_then(|v| positive(&state.mass).map(|m| m / v));
    Some((diameter, density.filter(|d| d.is_finite())))
}

fn bounds(kind: AidKind) -> (f64, f64) {
    match kind {
        AidKind::Meteor => data::METEOR_SLIDER,
        _ => data::ASTEROID_SLIDER,
    }
}

fn build(state: &SpawnState, kind: AidKind, catalog: &Catalog) -> AidModel {
    let lang = catalog.lang();
    let active = |values| {
        let PresetValues::Small { mass_kg, radius } = values else {
            return false;
        };
        parse_number(&state.mass) == Some(mass_kg) && parse_number(&state.radius) == Some(radius)
    };
    let mut model = aid::presets_of(kind, active, catalog);
    let sizes = sizes(state);
    let shown = sizes.map_or_else(|| MISSING.to_owned(), |(d, _)| aid::body_length(d, lang));
    model.slider = Some(SliderModel {
        accessible: catalog.tr(tx::SLIDER_DIAMETER, &[]),
        caption: catalog.tr(tx::CAPTION_DIAMETER, &[("value", Arg::Str(&shown))]),
        position: slider::position(sizes.map_or(0.0, |(d, _)| d), bounds(kind)),
    });
    let Some((diameter, density)) = sizes else {
        return model;
    };
    model.comparison = aid::compare(
        state.name.trim(),
        diameter,
        data::small_landmark(diameter),
        Colours::default(),
        catalog,
    );
    if let Some(density) = density {
        let line = sentence::small(diameter, density);
        let d = aid::body_length(diameter, lang);
        model.sentences = vec![catalog.tr(line.key, &[("d", Arg::Str(&d))])];
        if line.atmosphere_note {
            model.sentences.push(catalog.tr(tx::NO_ATMOSPHERE, &[]));
        }
    }
    model
}

fn localized(text: String, lang: Lang) -> String {
    if lang == Lang::Fr {
        text.replace('.', ",")
    } else {
        text
    }
}

/// Nouveau diamètre à masse volumique constante : la masse suit le cube.
fn slide(state: &mut SpawnState, diameter_m: f64, lang: Lang) {
    let density = match &state.slid {
        Some((mass, radius, density)) if *mass == state.mass && *radius == state.radius => {
            Some(*density)
        }
        _ => sizes(state).and_then(|(_, d)| d),
    };
    let radius_m = diameter_m / 2.0;
    state.radius = localized(quantity(radius_m, radius_unit(state.kind).1), lang);
    if let Some(density) = density {
        let mass = density * 4.0 / 3.0 * PI * radius_m.powi(3);
        state.mass = localized(mass_text(mass), lang);
        state.slid = Some((state.mass.clone(), state.radius.clone(), density));
    }
}

fn apply(state: &mut SpawnState, kind: AidKind, action: AidAction, lang: Lang) {
    match action {
        AidAction::None => {}
        AidAction::Preset(index) => {
            if let Some(PresetValues::Small { mass_kg, radius }) =
                kind.presets().get(index).map(|p| p.values)
            {
                state.mass = localized(mass_text(mass_kg), lang);
                state.radius = localized(format!("{radius}"), lang);
            }
        }
        AidAction::Slide(position) => slide(state, slider::value(position, bounds(kind)), lang),
    }
}

/// Dessine la rubrique et applique l'action de l'image ; rien pour un tir ni pour une planète ou une étoile.
pub(super) fn show(ui: &mut egui::Ui, state: &mut SpawnState, catalog: &Catalog) {
    let Some(kind) = kind(state) else {
        return;
    };
    let key = vec![
        format!("{:?}", catalog.lang()),
        state.name.clone(),
        state.mass.clone(),
        state.radius.clone(),
    ];
    let mut cache = std::mem::take(&mut state.aid);
    let model = cache.get(key, || build(state, kind, catalog));
    let action = draw::show(ui, "spawn-aid", model);
    state.aid = cache;
    apply(state, kind, action, catalog.lang());
}
