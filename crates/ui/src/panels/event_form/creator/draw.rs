//! Dessin du formulaire du créateur : le modèle décide, ces fonctions dessinent avec les champs des formulaires d'E1
//! (nom accessible, unité, Entrée valide, Échap ferme).

use egui::{Color32, RichText};
use pandora_i18n::Catalog;
use pandora_i18n::keys::{creator as tx, ui};
use pandora_model::ObjectId;

use crate::creator::{CreatorKind, PlaneChoice};
use crate::ui::UiView;

use super::super::draw::{Pane, hint, number_edit, when_section};
use super::super::modify::FrameChoice;
use super::model::{self, ComputedRow, CreatorModel, LinkedRow};
use super::refusal::{CreatorField, field_label};
use super::{CreatorState, PlacementChoice};

const NUMBER_WIDTH: f32 = 120.0;
const COMPONENT_WIDTH: f32 = 86.0;
const NAME_WIDTH: f32 = 240.0;
/// Taille du cadenas dessiné, points (les polices d'egui n'ont pas le glyphe).
const PADLOCK_SIZE: egui::Vec2 = egui::Vec2::new(12.0, 16.0);
/// Couleur des marques et avertissements, lisible sur fond sombre (celle des formulaires d'E1).
const MARK_COLOR: Color32 = Color32::from_rgb(240, 190, 100);

fn mark(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).color(MARK_COLOR));
}

fn labelled_edit(
    ui: &mut egui::Ui,
    pane: &mut Pane,
    id: &str,
    label: &str,
    unit: &str,
    text: &mut String,
) {
    ui.horizontal(|ui| {
        ui.label(label);
        number_edit(ui, pane, id, text, NUMBER_WIDTH, true, label);
        ui.weak(unit);
    });
}

fn name_field(ui: &mut egui::Ui, state: &mut CreatorState, catalog: &Catalog) {
    let label = catalog.tr(ui::FORM_NAME, &[]);
    ui.horizontal(|ui| {
        ui.label(&label);
        let response = ui.add(
            egui::TextEdit::singleline(&mut state.name)
                .id_salt("creator-name")
                .desired_width(NAME_WIDTH),
        );
        let name = label.clone();
        ui.ctx()
            .accesskit_node_builder(response.id, |node| node.set_label(name));
    });
}

fn mass_and_composition(
    ui: &mut egui::Ui,
    pane: &mut Pane,
    state: &mut CreatorState,
    shown: &CreatorModel,
    catalog: &Catalog,
) {
    let mass = field_label(CreatorField::Mass, catalog);
    let unit = state.kind.mass_unit(catalog);
    labelled_edit(ui, pane, "creator-mass", &mass, &unit, &mut state.mass);
    if state.kind != CreatorKind::Planet {
        return;
    }
    ui.label(catalog.tr(tx::COMPOSITION, &[]));
    let ice = field_label(CreatorField::Ice, catalog);
    let gas = field_label(CreatorField::Gas, catalog);
    ui.horizontal(|ui| {
        ui.label(&ice);
        number_edit(ui, pane, "creator-ice", &mut state.ice, 60.0, true, &ice);
        ui.weak("%");
        ui.label(&gas);
        number_edit(ui, pane, "creator-gas", &mut state.gas, 60.0, true, &gas);
        ui.weak("%");
    });
    if let Some(rock) = &shown.rock {
        ui.weak(rock);
    }
}

fn linked_row(ui: &mut egui::Ui, pane: &mut Pane, state: &mut CreatorState, row: &LinkedRow) {
    let id = ("creator-linked", row.linked);
    ui.horizontal(|ui| {
        ui.label(&row.label);
        if row.unlocked {
            if let Some(input) = state.linked.get_mut(&row.linked) {
                number_edit(
                    ui,
                    pane,
                    id,
                    &mut input.text,
                    NUMBER_WIDTH,
                    true,
                    &row.label,
                );
            }
        } else {
            ui.label(RichText::new(&row.computed).strong());
        }
        ui.weak(&row.unit);
        let icon = padlock(ui, row.unlocked).on_hover_text(&row.lock_hint);
        let button = ui
            .selectable_label(row.unlocked, &row.lock_label)
            .on_hover_text(&row.lock_hint);
        let name = row.lock_hint.clone();
        ui.ctx()
            .accesskit_node_builder(button.id, |node| node.set_label(name));
        if button.clicked() || icon.clicked() {
            toggle(state, row);
        }
    });
    for text in &row.marks {
        mark(ui, text);
    }
}

/// Cadenas dessiné : corps plein, anse fermée ou ouverte. Le bouton voisin porte le nom accessible et le clavier.
fn padlock(ui: &mut egui::Ui, open: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(PADLOCK_SIZE, egui::Sense::CLICK);
    let color = if open {
        MARK_COLOR
    } else {
        ui.visuals().text_color()
    };
    let body = egui::Rect::from_min_max(egui::pos2(rect.left(), rect.center().y), rect.max);
    let painter = ui.painter();
    painter.rect_filled(body, 1.5, color);
    let (left, right) = (rect.left() + 2.5, rect.right() - 2.5);
    let top = rect.top() + 2.0;
    let right_end = if open {
        rect.center().y - 4.0
    } else {
        body.top()
    };
    painter.line(
        vec![
            egui::pos2(left, body.top()),
            egui::pos2(left, top),
            egui::pos2(right, top),
            egui::pos2(right, right_end),
        ],
        egui::Stroke::new(1.8, color),
    );
    response
}

/// Déverrouille en proposant la valeur calculée, ou reverrouille.
fn toggle(state: &mut CreatorState, row: &LinkedRow) {
    let computed = state
        .assessment
        .as_ref()
        .and_then(|a| a.result.as_ref().ok())
        .and_then(|a| a.value(row.linked));
    let factor = state.kind.unit_factor(row.linked);
    if let Some(input) = state.linked.get_mut(&row.linked) {
        input.unlocked = !input.unlocked;
        if input.unlocked
            && let Some(value) = computed
        {
            input.text = super::rounded_text(value.value_si / factor);
        }
    }
}

fn computed_row(ui: &mut egui::Ui, index: usize, row: &ComputedRow) {
    ui.horizontal_wrapped(|ui| {
        if !row.label.is_empty() {
            ui.weak(&row.label);
        }
        ui.label(RichText::new(&row.value).strong());
    });
    egui::CollapsingHeader::new(RichText::new(&row.badge).small())
        .id_salt(("creator-computed", index))
        .show(ui, |ui| {
            ui.label(&row.detail);
        });
    for text in &row.marks {
        mark(ui, text);
    }
}

/// Liste déroulante de corps ; `none` ajoute une entrée vide (pas de second corps, origine de la région).
fn body_combo(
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
    ui.horizontal(|ui| {
        let text = ui.label(label);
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
            .labelled_by(text.id);
    });
}

fn plane_name(plane: PlaneChoice, catalog: &Catalog) -> String {
    let key = match plane {
        PlaneChoice::EclipticJ2000 => tx::PLANE_ECLIPTIC,
        PlaneChoice::CenterEquator => tx::PLANE_EQUATOR,
        PlaneChoice::Icrf => tx::PLANE_ICRF,
    };
    catalog.tr(key, &[])
}

fn plane_combo(ui: &mut egui::Ui, state: &mut CreatorState, catalog: &Catalog) {
    let used = state
        .assessment
        .as_ref()
        .and_then(|a| a.result.as_ref().ok())
        .and_then(|a| a.plane);
    let default_text = |plane: Option<PlaneChoice>| {
        let name = plane.map_or_else(String::new, |p| plane_name(p, catalog));
        catalog.tr(
            tx::PLANE_DEFAULT,
            &[("plane", pandora_i18n::Arg::Str(&name))],
        )
    };
    // Sans choix, le plan par défaut : celui que l'hôte a écrit.
    let shown = state
        .plane
        .map_or_else(|| default_text(used), |p| plane_name(p, catalog));
    ui.horizontal(|ui| {
        let text = ui.label(catalog.tr(tx::PLANE, &[]));
        egui::ComboBox::from_id_salt("creator-plane")
            .selected_text(shown)
            .show_ui(ui, |ui| {
                let none = state.plane.is_none();
                if ui
                    .selectable_label(none, default_text(used.filter(|_| none)))
                    .clicked()
                {
                    state.plane = None;
                }
                for plane in [
                    PlaneChoice::EclipticJ2000,
                    PlaneChoice::CenterEquator,
                    PlaneChoice::Icrf,
                ] {
                    ui.selectable_value(&mut state.plane, Some(plane), plane_name(plane, catalog));
                }
            })
            .response
            .labelled_by(text.id);
    });
}

fn orbit_fields(
    ui: &mut egui::Ui,
    pane: &mut Pane,
    state: &mut CreatorState,
    view: &UiView<'_>,
    catalog: &Catalog,
) {
    let bodies = model::bodies(state, view, catalog);
    let none = catalog.tr(tx::NONE, &[]);
    let centre = catalog.tr(tx::CENTRE, &[]);
    body_combo(
        ui,
        "creator-centre",
        &centre,
        &mut state.centre,
        &bodies,
        None,
    );
    let pair = catalog.tr(tx::CENTRE_PAIR, &[]);
    body_combo(
        ui,
        "creator-pair",
        &pair,
        &mut state.pair,
        &bodies,
        Some(&none),
    );
    state.sync_distance_unit(view);
    plane_combo(ui, state, catalog);
    let distance_unit = state.distance_unit().0;
    let o = &mut state.orbit;
    for (id, field, unit, text) in [
        (
            "creator-a",
            CreatorField::SemiMajor,
            distance_unit,
            &mut o.semi_major,
        ),
        (
            "creator-e",
            CreatorField::Eccentricity,
            "",
            &mut o.eccentricity,
        ),
        (
            "creator-i",
            CreatorField::Inclination,
            "°",
            &mut o.inclination,
        ),
        ("creator-node", CreatorField::Node, "°", &mut o.node),
        ("creator-w", CreatorField::Periapsis, "°", &mut o.periapsis),
        ("creator-m", CreatorField::Anomaly, "°", &mut o.anomaly),
    ] {
        labelled_edit(ui, pane, id, &field_label(field, catalog), unit, text);
    }
}

fn vector(
    ui: &mut egui::Ui,
    pane: &mut Pane,
    id: &str,
    label: &str,
    unit: &str,
    texts: &mut [String; 3],
) {
    ui.label(label);
    ui.horizontal(|ui| {
        for (i, (text, axis)) in texts.iter_mut().zip(["x", "y", "z"]).enumerate() {
            let name = format!("{label} {axis}");
            number_edit(ui, pane, (id, i), text, COMPONENT_WIDTH, true, &name);
        }
        ui.weak(unit);
    });
}

fn state_fields(
    ui: &mut egui::Ui,
    pane: &mut Pane,
    state: &mut CreatorState,
    view: &UiView<'_>,
    catalog: &Catalog,
) {
    if state.modify.is_none() {
        let bodies = model::bodies(state, view, catalog);
        let none = catalog.tr(tx::BARYCENTRE, &[]);
        let label = catalog.tr(tx::REFERENCE, &[]);
        body_combo(
            ui,
            "creator-reference",
            &label,
            &mut state.reference,
            &bodies,
            Some(&none),
        );
        state.sync_distance_unit(view);
        plane_combo(ui, state, catalog);
    } else {
        ui.horizontal(|ui| {
            for (frame, key) in [
                (FrameChoice::Primary, ui::FORM_FRAME_PRIMARY),
                (FrameChoice::Barycentric, ui::FORM_FRAME_BARYCENTRIC),
            ] {
                let selected = state.frame == frame;
                if ui
                    .selectable_label(selected, catalog.tr(key, &[]))
                    .clicked()
                    && !selected
                {
                    state.prefill_state(view, frame);
                }
            }
        });
    }
    let position = catalog.tr(ui::FORM_POSITION, &[]);
    let unit = state.distance_unit().0;
    vector(
        ui,
        pane,
        "creator-position",
        &position,
        unit,
        &mut state.position,
    );
    let velocity = catalog.tr(ui::FORM_VELOCITY, &[]);
    vector(
        ui,
        pane,
        "creator-velocity",
        &velocity,
        "km/s",
        &mut state.velocity,
    );
}

fn placement(
    ui: &mut egui::Ui,
    pane: &mut Pane,
    state: &mut CreatorState,
    view: &UiView<'_>,
    catalog: &Catalog,
) {
    ui.horizontal(|ui| {
        ui.label(catalog.tr(tx::PLACEMENT, &[]));
        let mut choices = vec![
            (PlacementChoice::Orbit, tx::PLACEMENT_ORBIT),
            (PlacementChoice::State, tx::PLACEMENT_STATE),
        ];
        if state.modify.is_some() {
            choices.insert(0, (PlacementChoice::Unchanged, tx::PLACEMENT_UNCHANGED));
        }
        for (choice, key) in choices {
            let selected = state.placement == choice;
            if ui.radio(selected, catalog.tr(key, &[])).clicked() && !selected {
                state.set_placement(view, choice);
            }
        }
    });
    match state.placement {
        PlacementChoice::Unchanged => {}
        PlacementChoice::Orbit => orbit_fields(ui, pane, state, view, catalog),
        PlacementChoice::State => state_fields(ui, pane, state, view, catalog),
    }
}

/// Corps de la fenêtre.
pub fn body(
    ui: &mut egui::Ui,
    pane: &mut Pane,
    state: &mut CreatorState,
    view: &UiView<'_>,
    catalog: &Catalog,
) {
    let shown = model::model(state, view, catalog);
    if state.modify.is_none() {
        name_field(ui, state, catalog);
    }
    mass_and_composition(ui, pane, state, &shown, catalog);
    for row in &shown.rows {
        linked_row(ui, pane, state, row);
    }
    if !shown.computed.is_empty() {
        ui.separator();
        for (index, row) in shown.computed.iter().enumerate() {
            computed_row(ui, index, row);
        }
    }
    ui.separator();
    placement(ui, pane, state, view, catalog);
    ui.separator();
    for text in &shown.warnings {
        mark(ui, text);
    }
    for text in &shown.notes {
        hint(ui, text, false);
    }
    if let Some(text) = &shown.pending {
        ui.weak(text);
    }
    if let Some(text) = &shown.refusal {
        ui.colored_label(ui.visuals().error_fg_color, text);
    }
    when_section(ui, pane, &mut state.when, view, catalog);
}
