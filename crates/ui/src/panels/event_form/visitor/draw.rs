//! Fenêtre du formulaire « Visiteur interstellaire » : les champs des autres formulaires, dans le même ordre (préréglages,
//! nom, corps, placement, date), les avertissements et les boutons en place.

use egui::RichText;
use pandora_i18n::keys::{aid as aid_tx, creator as creator_tx, events as ev, ui, visitor as tx};
use pandora_i18n::{Arg, Catalog};
use pandora_model::ObjectId;

use crate::creator::aid::visitor::PRESETS;
use crate::creator::texts;
use crate::ui::UiView;
use crate::visitor::VisitorAssessment;

use super::super::creator::model::criterion_key;
use super::super::draw::{
    Action, NAME_WIDTH, NUMBER_WIDTH, Pane, buttons, field_row, hint, number_edit,
    number_edit_text, shell, when_section,
};
use super::super::number::parse_number;
use super::{VisitorState, aid, centre_names, engine_reason};

const MARK_COLOR: egui::Color32 = egui::Color32::from_rgb(240, 190, 100);

/// « Champ, unité », et à droite l'origine de la valeur quand c'est celle d'un préréglage.
fn row(
    ui: &mut egui::Ui,
    pane: &mut Pane,
    key: &str,
    text: &mut String,
    unit: &str,
    mark: Option<&str>,
    catalog: &Catalog,
) {
    let label = catalog.tr(key, &[]);
    field_row(ui, &label, |ui, _| {
        number_edit(ui, pane, key, text, NUMBER_WIDTH, true, &label);
        ui.weak(unit);
        if let Some(mark) = mark {
            ui.weak(format!("({})", catalog.tr(mark, &[])));
        }
    });
}

fn combo(
    ui: &mut egui::Ui,
    id: &str,
    label: &str,
    choice: &mut Option<ObjectId>,
    bodies: &[(ObjectId, String)],
    none: Option<&str>,
) {
    let shown = choice
        .and_then(|c| bodies.iter().find(|(id, _)| *id == c))
        .map(|(_, name)| name.clone())
        .or_else(|| none.map(str::to_owned))
        .unwrap_or_default();
    field_row(ui, label, |ui, text| {
        egui::ComboBox::from_id_salt(id)
            .selected_text(shown)
            .show_ui(ui, |ui| {
                if let Some(none) = none {
                    ui.selectable_value(choice, None, none);
                }
                for (body, name) in bodies {
                    ui.selectable_value(choice, Some(*body), name);
                }
            })
            .response
            .labelled_by(text);
    });
}

fn body_fields(ui: &mut egui::Ui, pane: &mut Pane, state: &mut VisitorState, catalog: &Catalog) {
    // L'origine de chaque valeur, à droite du champ (§ 1.5).
    let diameter = PRESETS
        .iter()
        .find(|p| parse_number(&state.diameter) == Some(p.diameter_m))
        .map(|p| p.diameter_mark);
    let density = PRESETS
        .iter()
        .any(|p| {
            parse_number(&state.density) == Some(p.density_kg_m3)
                && parse_number(&state.diameter) == Some(p.diameter_m)
        })
        .then_some(tx::MARK_DENSITY_ASSUMED);
    row(
        ui,
        pane,
        tx::DIAMETER,
        &mut state.diameter,
        "m",
        diameter,
        catalog,
    );
    row(
        ui,
        pane,
        tx::DENSITY,
        &mut state.density,
        "kg/m³",
        density,
        catalog,
    );
}

fn path_fields(
    ui: &mut egui::Ui,
    pane: &mut Pane,
    state: &mut VisitorState,
    view: &UiView<'_>,
    catalog: &Catalog,
) {
    let bodies = centre_names(view, catalog, None);
    let centre = catalog.tr(creator_tx::CENTRE, &[]);
    combo(
        ui,
        "visitor-centre",
        &centre,
        &mut state.centre,
        &bodies,
        None,
    );
    let others = centre_names(view, catalog, state.centre);
    if !others.is_empty() {
        let pair = catalog.tr(creator_tx::CENTRE_PAIR, &[]);
        let none = catalog.tr(creator_tx::NONE, &[]);
        combo(
            ui,
            "visitor-pair",
            &pair,
            &mut state.pair,
            &others,
            Some(&none),
        );
    }
    if state
        .pair
        .is_some_and(|p| !others.iter().any(|(id, _)| *id == p))
    {
        state.pair = None;
    }
    row(
        ui,
        pane,
        tx::ARRIVAL_SPEED,
        &mut state.v_inf,
        "km/s",
        None,
        catalog,
    );
    row(
        ui,
        pane,
        tx::LONGITUDE,
        &mut state.longitude,
        "°",
        None,
        catalog,
    );
    row(
        ui,
        pane,
        tx::LATITUDE,
        &mut state.latitude,
        "°",
        None,
        catalog,
    );
    ui.weak(catalog.tr(tx::SOURCE_NOTE, &[]));
    let sun = state
        .centre
        .and_then(|id| view.objects.get(id))
        .is_some_and(|o| o.horizons_id.as_deref() == Some("10"));
    let distance = if sun && state.pair.is_none() {
        tx::DISTANCE_SUN
    } else {
        tx::DISTANCE_CENTRE
    };
    ui.weak(catalog.tr(aid_tx::AU_HINT, &[]));
    row(
        ui,
        pane,
        distance,
        &mut state.periapsis,
        "au",
        None,
        catalog,
    );
    let passage = catalog.tr(tx::PASSAGE, &[]);
    field_row(ui, &passage, |ui, _| {
        number_edit_text(ui, pane, "visitor-passage", &mut state.passage, &passage);
    });
    row(ui, pane, tx::SIDE, &mut state.side, "°", None, catalog);
    ui.weak(catalog.tr(tx::SIDE_NOTE, &[]));
}

fn inputs(
    ui: &mut egui::Ui,
    pane: &mut Pane,
    state: &mut VisitorState,
    view: &UiView<'_>,
    catalog: &Catalog,
) {
    if view.paused {
        ui.weak(catalog.tr(ui::FORM_PAUSED_NOTE, &[]));
    }
    aid::show(ui, state, catalog);
    let name = catalog.tr(ui::FORM_NAME, &[]);
    field_row(ui, &name, |ui, _| {
        let response = ui.add(
            egui::TextEdit::singleline(&mut state.name)
                .id_salt("visitor-name")
                .desired_width(NAME_WIDTH),
        );
        let label = name.clone();
        ui.ctx()
            .accesskit_node_builder(response.id, |node| node.set_label(label));
    });
    body_fields(ui, pane, state, catalog);
    ui.separator();
    path_fields(ui, pane, state, view, catalog);
    ui.separator();
    when_section(ui, pane, &mut state.when, view, catalog);
}

/// Avertissements avant validation : impact prévu (TX-61), puis ceux d'un astre créé (EF-50).
pub(crate) fn warnings(
    state: &VisitorState,
    assessment: &VisitorAssessment,
    view: &UiView<'_>,
    catalog: &Catalog,
) -> Vec<String> {
    let name = |id: ObjectId| {
        if assessment.body == Some(id) {
            state.name.trim().to_owned()
        } else {
            texts::name_of(view, catalog, id)
        }
    };
    let mut out = Vec::new();
    if let Some(body) = assessment.impact_with {
        let body = name(body);
        out.push(catalog.tr(ev::VISITOR_IMPACT_EXPECTED, &[("body", Arg::Str(&body))]));
    }
    for (criterion, bodies) in &assessment.unstable {
        let bodies = bodies.iter().map(|id| name(*id)).collect::<Vec<_>>();
        let criterion = catalog.tr(criterion_key(*criterion), &[]);
        out.push(catalog.tr(
            creator_tx::TX07_UNSTABLE,
            &[
                ("bodies", Arg::Str(&bodies.join(", "))),
                ("criterion", Arg::Str(&criterion)),
            ],
        ));
    }
    if assessment.not_evaluated {
        out.push(catalog.tr(creator_tx::TX08_NOT_EVALUATED, &[]));
    }
    if assessment.warns_slowdown {
        out.push(texts::slowdown(assessment.years_per_s, catalog));
    }
    out.extend(assessment.intruded_systems.iter().map(|id| {
        let planet = name(*id);
        catalog.tr(
            creator_tx::TX10_DISSOLUTION,
            &[("planet", Arg::Str(&planet))],
        )
    }));
    out
}

fn messages(
    ui: &mut egui::Ui,
    state: &mut VisitorState,
    view: &UiView<'_>,
    catalog: &Catalog,
    refusal: Option<&str>,
) {
    // Le refus d'un appui sur « Créer » d'abord ; puis le refus à la saisie s'il dit autre chose.
    let live = match super::parse(state, view) {
        Err(local) => Some(local.message(catalog)),
        Ok(_) => state
            .current_answer()
            .and_then(|a| a.result.as_ref().err())
            .map(|r| {
                super::super::refusal::FormRefusal::new(
                    super::super::refusal::Field::Form,
                    engine_reason(*r),
                )
                .message(catalog)
            }),
    };
    for text in refusal
        .into_iter()
        .chain(live.as_deref().filter(|t| Some(*t) != refusal))
    {
        ui.colored_label(ui.visuals().error_fg_color, text);
    }
    let shown = state
        .current_answer()
        .and_then(|a| a.result.as_ref().ok())
        .map_or_else(Vec::new, |a| warnings(state, a, view, catalog));
    for text in &shown {
        ui.label(RichText::new(text).color(MARK_COLOR));
    }
    let at_displayed_date = state
        .current_answer()
        .is_some_and(|a| a.result.as_ref().is_ok_and(|a| a.at_displayed_date));
    if at_displayed_date {
        // La phrase du formulaire d'astre, dans le même cas.
        hint(ui, &catalog.tr(creator_tx::INSTANT_NOTE, &[]), false);
    }
    hint(ui, &catalog.tr(tx::WITHOUT_PLANETS, &[]), false);
    hint(ui, &catalog.tr(creator_tx::TX06_PREVIEW, &[]), false);
    state.shown = shown;
}

pub fn window(
    ctx: &egui::Context,
    state: &mut VisitorState,
    view: &UiView<'_>,
    catalog: &Catalog,
    refusal: Option<&str>,
    offer_pause: bool,
) -> Action {
    shell(
        ctx,
        "ui-visitor-form",
        catalog.tr(tx::TITLE, &[]),
        state,
        |ui, pane, state| inputs(ui, pane, state, view, catalog),
        |ui, state| messages(ui, state, view, catalog, refusal),
        |ui, pane, _| {
            let pause = offer_pause.then(|| catalog.tr(ui::FORM_PAUSE_BUTTON, &[]));
            buttons(
                ui,
                pane,
                &catalog.tr(ui::FORM_CREATE, &[]),
                &catalog.tr(ui::FORM_CANCEL, &[]),
                None,
                pause.as_deref(),
            );
        },
    )
}
