//! Préréglages, dessin à l'échelle, phrase et curseur d'un visiteur : la rubrique d'E2.1, sur le diamètre et la masse
//! volumique saisis.

use pandora_i18n::keys::aid as aid_tx;
use pandora_i18n::{Arg, Catalog};

use crate::creator::aid::draw::{self, AidAction};
use crate::creator::aid::visitor::{PRESETS, SLIDER, VisitorPreset};
use crate::creator::aid::{self, AidModel, Colours, SliderModel, data, sentence, slider};
use crate::format::MISSING;

use super::super::number::parse_number;
use super::{VisitorState, written};

/// Les champs portent-ils exactement les valeurs du préréglage ?
pub(super) fn active(state: &VisitorState, p: &VisitorPreset) -> bool {
    [
        (&state.v_inf, p.v_inf_km_s),
        (&state.longitude, p.longitude_deg),
        (&state.latitude, p.latitude_deg),
        (&state.periapsis, p.periapsis_au),
        (&state.side, p.side_deg),
        (&state.diameter, p.diameter_m),
        (&state.density, p.density_kg_m3),
    ]
    .into_iter()
    .all(|(text, wanted)| parse_number(text) == Some(wanted))
}

fn positive(text: &str) -> Option<f64> {
    parse_number(text).filter(|v| *v > 0.0)
}

pub(super) fn build(state: &VisitorState, catalog: &Catalog) -> AidModel {
    let lang = catalog.lang();
    let diameter = positive(&state.diameter);
    let shown = diameter.map_or_else(|| MISSING.to_owned(), |d| aid::body_length(d, lang));
    let mut model = AidModel {
        heading: catalog.tr(aid_tx::PRESETS, &[]),
        presets: PRESETS
            .iter()
            .map(|p| (catalog.tr(p.name_key, &[]), active(state, p)))
            .collect(),
        slider: Some(SliderModel {
            accessible: catalog.tr(aid_tx::SLIDER_DIAMETER, &[]),
            caption: catalog.tr(aid_tx::CAPTION_DIAMETER, &[("value", Arg::Str(&shown))]),
            position: slider::position(diameter.unwrap_or(0.0), SLIDER),
        }),
        ..AidModel::default()
    };
    let Some(diameter) = diameter else {
        return model;
    };
    model.comparison = aid::compare(
        state.name.trim(),
        diameter,
        data::small_landmark(diameter),
        Colours::default(),
        catalog,
    );
    if let Some(density) = positive(&state.density) {
        let line = sentence::small(diameter, density);
        let d = aid::body_length(diameter, lang);
        model.sentences = vec![catalog.tr(line.key, &[("d", Arg::Str(&d))])];
        if line.atmosphere_note {
            model.sentences.push(catalog.tr(aid_tx::NO_ATMOSPHERE, &[]));
        }
    }
    model
}

pub(super) fn show(ui: &mut egui::Ui, state: &mut VisitorState, catalog: &Catalog) {
    let key = vec![
        format!("{:?}", catalog.lang()),
        state.name.clone(),
        state.v_inf.clone(),
        state.longitude.clone(),
        state.latitude.clone(),
        state.periapsis.clone(),
        state.side.clone(),
        state.diameter.clone(),
        state.density.clone(),
    ];
    let mut cache = std::mem::take(&mut state.aid);
    let action = draw::show(ui, "visitor-aid", cache.get(key, || build(state, catalog)));
    state.aid = cache;
    match action {
        AidAction::None => {}
        AidAction::Preset(index) => {
            if let Some(preset) = PRESETS.get(index) {
                state.apply_preset(preset, catalog.lang());
            }
        }
        AidAction::Slide(position) => {
            let metres = slider::value(position, SLIDER);
            state.diameter = written((metres * 10.0).round() / 10.0, catalog.lang());
        }
    }
}
