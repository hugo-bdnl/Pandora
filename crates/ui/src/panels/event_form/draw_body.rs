//! Dessin des formulaires « Modifier » et « Créer » (plan U3 § 2.4) : le modèle pur décide, ces fonctions dessinent.

use pandora_i18n::Catalog;
use pandora_i18n::keys::{aid as aid_tx, ui};
use pandora_model::RegionId;

use crate::ui::UiView;

use super::draw::{
    self, NAME_WIDTH, Pane, field_row, hint, object_combo, scalar_row, vector_row, when_section,
};
use super::modify::{self, LawChoice, ModifyField, ModifyState};
use super::refusal::Field;
use super::spawn::{self, SpawnState, TrajectoryChoice};
use super::spawn_aid;

/// Champs du formulaire « Modifier ».
pub fn modify(
    ui: &mut egui::Ui,
    pane: &mut Pane,
    state: &mut ModifyState,
    view: &UiView<'_>,
    catalog: &Catalog,
) {
    let model = modify::model(state, view, catalog);
    for field in &model.fields {
        let error = field.error.as_deref();
        match field.id {
            ModifyField::Mass => scalar_row(
                ui,
                pane,
                "form-mass",
                &field.label,
                field.unit,
                &mut state.mass,
                &field.readbacks[0],
                error,
                field.enabled,
            ),
            ModifyField::Radius => scalar_row(
                ui,
                pane,
                "form-radius",
                &field.label,
                field.unit,
                &mut state.radius,
                &field.readbacks[0],
                error,
                field.enabled,
            ),
            ModifyField::Position => {
                frame_choice(ui, state, &model, view);
                hint(ui, &catalog.tr(aid_tx::AU_HINT, &[]), false);
                vector_row(
                    ui,
                    pane,
                    "form-position",
                    Field::Position,
                    catalog,
                    field.unit,
                    &mut state.position,
                    &field.label,
                    &field.readbacks,
                    error,
                    field.enabled,
                );
            }
            ModifyField::Velocity => vector_row(
                ui,
                pane,
                "form-velocity",
                Field::Velocity,
                catalog,
                field.unit,
                &mut state.velocity,
                &field.label,
                &field.readbacks,
                error,
                field.enabled,
            ),
        }
    }
    if let Some(note) = &model.state_note {
        hint(ui, note, false);
    }
    radius_law(ui, state, &model);
    for text in &model.hints {
        hint(ui, text, false);
    }
    if let Some(text) = &model.out_of_domain {
        hint(ui, text, true);
    }
    when_section(ui, pane, &mut state.when, view, catalog);
}

fn frame_choice(
    ui: &mut egui::Ui,
    state: &mut ModifyState,
    model: &modify::ModifyModel,
    view: &UiView<'_>,
) {
    if model.frames.len() < 2 {
        return;
    }
    ui.horizontal(|ui| {
        ui.label(&model.frame_label);
        for (frame, label) in &model.frames {
            let selected = state.frame == *frame;
            if ui.selectable_label(selected, label).clicked() && !selected {
                state.set_frame(view, *frame);
            }
        }
    });
}

fn radius_law(ui: &mut egui::Ui, state: &mut ModifyState, model: &modify::ModifyModel) {
    if model.laws.is_empty() {
        return;
    }
    let shown = model
        .laws
        .iter()
        .find(|(law, _)| *law == state.law)
        .map(|(_, label)| label.clone())
        .unwrap_or_default();
    ui.horizontal(|ui| {
        ui.label(&model.law_label).on_hover_text(&model.law_hint);
        egui::ComboBox::from_id_salt("form-radius-law")
            .selected_text(shown)
            .show_ui(ui, |ui| {
                for (law, label) in &model.laws {
                    ui.selectable_value::<LawChoice>(&mut state.law, *law, label);
                }
            });
    });
}

/// Champs du formulaire « Créer ».
pub fn spawn(
    ui: &mut egui::Ui,
    pane: &mut Pane,
    state: &mut SpawnState,
    view: &UiView<'_>,
    catalog: &Catalog,
) {
    spawn_aid::show(ui, state, catalog);
    let model = spawn::model(state, view, catalog);
    if !model.kinds.is_empty() {
        field_row(ui, &model.kind_label, |ui, _| {
            for (kind, label) in &model.kinds {
                let selected = state.kind == *kind;
                if ui.selectable_label(selected, label).clicked() && !selected {
                    state.set_kind(view, catalog, *kind);
                }
            }
        });
    }
    field_row(ui, &model.name_label, |ui, _| {
        let response = ui.add(
            egui::TextEdit::singleline(&mut state.name)
                .id_salt("form-name")
                .desired_width(NAME_WIDTH),
        );
        let name = model.name_label.clone();
        ui.ctx()
            .accesskit_node_builder(response.id, |node| node.set_label(name));
    });
    if let Some(error) = &model.name_error {
        ui.colored_label(ui.visuals().error_fg_color, error);
    }
    scalar_row(
        ui,
        pane,
        "form-spawn-mass",
        &model.mass_label,
        model.mass_unit,
        &mut state.mass,
        &model.mass_readback,
        model.mass_error.as_deref(),
        true,
    );
    scalar_row(
        ui,
        pane,
        "form-spawn-radius",
        &model.radius_label,
        model.radius_unit,
        &mut state.radius,
        &model.radius_readback,
        model.radius_error.as_deref(),
        true,
    );
    for text in &model.hints {
        hint(ui, text, false);
    }
    if let Some(text) = &model.out_of_domain {
        hint(ui, text, true);
    }
    ui.separator();
    if !model.trajectories.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.label(&model.trajectory_label);
            for (choice, label) in &model.trajectories {
                if ui.radio(state.trajectory == *choice, label).clicked()
                    && state.trajectory != *choice
                {
                    state.trajectory = *choice;
                }
            }
        });
    }
    match state.trajectory {
        TrajectoryChoice::Free => {
            if let Some(text) = &model.trajectory_hint {
                hint(ui, text, false);
            }
            region_choice(ui, state, view, catalog);
            state.sync_distance_unit(view);
            state_fields(ui, pane, state, catalog);
        }
        TrajectoryChoice::Relative => {
            let label = catalog.tr(ui::FORM_REFERENCE, &[]);
            object_combo(
                ui,
                "form-reference",
                &label,
                &mut state.reference,
                view,
                catalog,
            );
            state.sync_distance_unit(view);
            state_fields(ui, pane, state, catalog);
        }
        TrajectoryChoice::Aimed => aim_fields(ui, pane, state, &model, view, catalog),
    }
    ui.separator();
    if state.trajectory == TrajectoryChoice::Aimed {
        ui.checkbox(&mut state.pause_at_impact, &model.pause_at_impact_label);
    }
    when_section(ui, pane, &mut state.when, view, catalog);
}

fn region_choice(ui: &mut egui::Ui, state: &mut SpawnState, view: &UiView<'_>, catalog: &Catalog) {
    if view.regions.len() < 2 {
        return;
    }
    let regions: Vec<(RegionId, String)> = view
        .regions
        .iter()
        .map(|r| {
            let name = crate::format::translate_if_known(catalog, &format!("ui-region-{}", r.name))
                .unwrap_or_else(|| r.name.clone());
            (r.id, name)
        })
        .collect();
    let mut region = state
        .region
        .unwrap_or_else(|| regions.first().map_or(RegionId(0), |(id, _)| *id));
    let label = catalog.tr(ui::FORM_FIDELITY_REGION, &[]);
    if draw::region_combo(ui, "form-spawn-region", &label, &mut region, &regions) {
        state.set_region(view, region, catalog.lang());
    }
}

fn state_fields(ui: &mut egui::Ui, pane: &mut Pane, state: &mut SpawnState, catalog: &Catalog) {
    let (position_label, velocity_label) = (
        catalog.tr(ui::FORM_POSITION, &[]),
        catalog.tr(ui::FORM_VELOCITY, &[]),
    );
    if state.distance_unit().0 == "au" {
        hint(ui, &catalog.tr(aid_tx::AU_HINT, &[]), false);
    }
    vector_row(
        ui,
        pane,
        "form-spawn-position",
        Field::Position,
        catalog,
        state.distance_unit().0,
        &mut state.position,
        &position_label,
        &[],
        None,
        true,
    );
    vector_row(
        ui,
        pane,
        "form-spawn-velocity",
        Field::Velocity,
        catalog,
        "km/s",
        &mut state.velocity,
        &velocity_label,
        &[],
        None,
        true,
    );
}

fn aim_fields(
    ui: &mut egui::Ui,
    pane: &mut Pane,
    state: &mut SpawnState,
    model: &spawn::SpawnModel,
    view: &UiView<'_>,
    catalog: &Catalog,
) {
    let target_label = catalog.tr(ui::FORM_AIM_TARGET, &[]);
    object_combo(
        ui,
        "form-aim-target",
        &target_label,
        &mut state.target,
        view,
        catalog,
    );
    scalar_row(
        ui,
        pane,
        "form-aim-days",
        &catalog.tr(ui::FORM_AIM_IMPACT_DAYS, &[]),
        "",
        &mut state.impact_days,
        "",
        None,
        true,
    );
    scalar_row(
        ui,
        pane,
        "form-aim-speed",
        &catalog.tr(ui::FORM_AIM_SPEED, &[]),
        "km/s",
        &mut state.speed,
        "",
        None,
        true,
    );
    vector_row(
        ui,
        pane,
        "form-aim-direction",
        Field::Direction,
        catalog,
        "",
        &mut state.direction,
        &catalog.tr(ui::FORM_AIM_DIRECTION, &[]),
        &[],
        None,
        true,
    );
    scalar_row(
        ui,
        pane,
        "form-aim-b",
        &catalog.tr(ui::FORM_AIM_IMPACT_PARAMETER, &[]),
        "°",
        &mut state.impact_angle_deg,
        "",
        None,
        true,
    );
    hint(ui, &model.aim_hint, false);
    scalar_row(
        ui,
        pane,
        "form-aim-azimuth",
        &catalog.tr(ui::FORM_AIM_AZIMUTH, &[]),
        "°",
        &mut state.azimuth_deg,
        "",
        None,
        true,
    );
}
