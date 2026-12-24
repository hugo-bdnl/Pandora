//! Dessin du formulaire du créateur : le modèle décide, ces fonctions dessinent avec les champs des formulaires d'E1
//! (nom accessible, unité, Entrée valide, Échap ferme).

use egui::{Color32, RichText};
use pandora_i18n::keys::{aid as aid_tx, creator as tx, ui};
use pandora_i18n::{Arg, Catalog};
use pandora_model::ObjectId;

use crate::creator::units::{AU_M, LIGHT_YEAR_AU};
use crate::creator::{CreatorKind, PlaneChoice};
use crate::format::{plain_number, translate_if_known};
use crate::ui::UiView;

use super::super::draw::{
    Action, COMPONENT_WIDTH, LABEL_WIDTH, NAME_WIDTH, NUMBER_WIDTH, Pane, buttons, field_row, hint,
    number_edit, shell, when_section,
};
use super::super::modify::FrameChoice;
use super::isolated::au_ceil;
use super::model::{self, ComputedRow, CreatorModel, LinkedRow};
use super::refusal::{CreatorField, field_label};
use super::{CreatorState, PlacementChoice, aid};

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
    field_row(ui, label, |ui, _| {
        number_edit(ui, pane, id, text, NUMBER_WIDTH, true, label);
        ui.weak(unit);
    });
}

fn name_field(ui: &mut egui::Ui, state: &mut CreatorState, catalog: &Catalog) {
    let label = catalog.tr(ui::FORM_NAME, &[]);
    field_row(ui, &label, |ui, _| {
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

/// « au » en clair là où des distances se saisissent (CA-205).
fn au_hint(ui: &mut egui::Ui, unit: &str, catalog: &Catalog) {
    if unit == "au" {
        ui.weak(catalog.tr(aid_tx::AU_HINT, &[]));
    }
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
    labelled_edit(ui, pane, "creator-ice", &ice, "%", &mut state.ice);
    labelled_edit(ui, pane, "creator-gas", &gas, "%", &mut state.gas);
    if let Some(rock) = &shown.rock {
        ui.weak(rock);
    }
}

fn linked_row(ui: &mut egui::Ui, pane: &mut Pane, state: &mut CreatorState, row: &LinkedRow) {
    let id = ("creator-linked", row.linked);
    field_row(ui, &row.label, |ui, _| {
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
            let size = egui::vec2(NUMBER_WIDTH, ui.spacing().interact_size.y);
            let left = egui::Layout::left_to_right(egui::Align::Center);
            ui.allocate_ui_with_layout(size, left, |ui| {
                ui.set_min_width(NUMBER_WIDTH);
                ui.label(RichText::new(&row.computed).strong());
            });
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
    for text in &row.quiet {
        ui.weak(text);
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
        let size = egui::vec2(LABEL_WIDTH, ui.spacing().interact_size.y);
        let left = egui::Layout::left_to_right(egui::Align::Center);
        let text = ui
            .allocate_ui_with_layout(size, left, |ui| {
                ui.set_min_width(LABEL_WIDTH);
                ui.label(catalog.tr(tx::PLANE, &[]))
            })
            .inner;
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
    if state.pair == state.centre {
        state.pair = None;
    }
    let pair = catalog.tr(tx::CENTRE_PAIR, &[]);
    let others = model::pair_bodies(state, view, catalog);
    body_combo(
        ui,
        "creator-pair",
        &pair,
        &mut state.pair,
        &others,
        Some(&none),
    );
    state.sync_distance_unit(view);
    plane_combo(ui, state, catalog);
    let distance_unit = state.distance_unit().0;
    au_hint(ui, distance_unit, catalog);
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

/// « Origine de la région » ; avec plusieurs régions, laquelle.
fn origin_label(state: &CreatorState, view: &UiView<'_>, catalog: &Catalog) -> String {
    let region = state
        .centre
        .and_then(|id| view.objects.get(id))
        .map(|o| o.region);
    view.regions
        .iter()
        .find(|r| view.regions.len() > 1 && Some(r.id) == region)
        .map_or_else(
            || catalog.tr(tx::BARYCENTRE, &[]),
            |r| {
                let name = translate_if_known(catalog, &format!("ui-region-{}", r.name))
                    .unwrap_or_else(|| r.name.clone());
                catalog.tr(
                    tx::BARYCENTRE_OF,
                    &[("name", pandora_i18n::Arg::Str(&name))],
                )
            },
        )
}

/// Distance et direction d'un système isolé (spec 005 P5). Aucun aperçu d'orbite.
fn isolated_fields(
    ui: &mut egui::Ui,
    pane: &mut Pane,
    state: &mut CreatorState,
    catalog: &Catalog,
) {
    let placed = model::displayed(state).and_then(|a| a.isolated);
    let fixed = placed.is_some_and(|p| p.distance_fixed());
    au_hint(ui, "au", catalog);
    let distance = field_label(CreatorField::Distance, catalog);
    field_row(ui, &distance, |ui, _| {
        number_edit(
            ui,
            pane,
            "creator-distance",
            &mut state.isolated.distance,
            NUMBER_WIDTH,
            !fixed,
            &distance,
        );
        ui.weak("au");
    });
    let au = |m: f64| plain_number(m / AU_M, 0, catalog.lang());
    if let Some(p) = placed {
        let text = if fixed {
            catalog.tr(
                tx::DISTANCE_FIXED,
                &[("max", Arg::Str(&au(p.maximum_distance_m)))],
            )
        } else {
            catalog.tr(
                tx::DISTANCE_MINIMUM,
                &[(
                    "min",
                    Arg::Str(&plain_number(
                        au_ceil(p.minimum_distance_m),
                        0,
                        catalog.lang(),
                    )),
                )],
            )
        };
        ui.weak(text);
    }
    let light_year = plain_number(LIGHT_YEAR_AU, 0, catalog.lang());
    ui.weak(catalog.tr(tx::LIGHT_YEAR, &[("au", Arg::Str(&light_year))]));
    for (id, field, text) in [
        (
            "creator-longitude",
            CreatorField::Longitude,
            &mut state.isolated.longitude,
        ),
        (
            "creator-latitude",
            CreatorField::Latitude,
            &mut state.isolated.latitude,
        ),
    ] {
        labelled_edit(ui, pane, id, &field_label(field, catalog), "°", text);
    }
    if let Some(value) = state.isolated.retained_longitude() {
        ui.weak(catalog.tr(tx::LONGITUDE_RETAINED, &[("value", Arg::Str(value))]));
    }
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
        let none = origin_label(state, view, catalog);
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
    au_hint(ui, unit, catalog);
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
    ui.horizontal_wrapped(|ui| {
        ui.label(catalog.tr(tx::PLACEMENT, &[]));
        let mut choices = vec![
            (PlacementChoice::Orbit, tx::PLACEMENT_ORBIT),
            (PlacementChoice::State, tx::PLACEMENT_STATE),
        ];
        if state.modify.is_some() {
            choices.insert(0, (PlacementChoice::Unchanged, tx::PLACEMENT_UNCHANGED));
        }
        if state.modify.is_none() && state.kind == CreatorKind::Star {
            choices.push((PlacementChoice::Isolated, tx::PLACEMENT_ISOLATED));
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
        PlacementChoice::Isolated => isolated_fields(ui, pane, state, catalog),
    }
}

/// Champs de saisie.
fn inputs(
    ui: &mut egui::Ui,
    pane: &mut Pane,
    state: &mut CreatorState,
    view: &UiView<'_>,
    catalog: &Catalog,
) {
    if view.paused {
        ui.weak(catalog.tr(ui::FORM_PAUSED_NOTE, &[]));
    }
    if state.modify.is_none() {
        aid::show(ui, state, catalog);
    }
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
    when_section(ui, pane, &mut state.when, view, catalog);
}

/// Refus, avertissements et notes : toujours à la même place, au-dessus des boutons.
fn messages(
    ui: &mut egui::Ui,
    state: &mut CreatorState,
    view: &UiView<'_>,
    catalog: &Catalog,
    refusal: Option<&str>,
) {
    let shown = model::model(state, view, catalog);
    // Le refus d'un appui sur « Créer » d'abord ; le refus à la saisie s'il dit autre chose.
    for text in refusal
        .into_iter()
        .chain(shown.refusal.as_deref().filter(|t| Some(*t) != refusal))
    {
        ui.colored_label(ui.visuals().error_fg_color, text);
    }
    for text in &shown.warnings {
        mark(ui, text);
    }
    if let Some(text) = &shown.pending {
        ui.weak(text);
    }
    for text in &shown.notes {
        hint(ui, text, false);
    }
    state.shown = model::alerts(state);
}

/// Fenêtre du créateur : la saisie défile, les avertissements et les boutons restent en place.
pub fn window(
    ctx: &egui::Context,
    state: &mut CreatorState,
    view: &UiView<'_>,
    catalog: &Catalog,
    refusal: Option<&str>,
    offer_pause: bool,
) -> Action {
    shell(
        ctx,
        "ui-creator-form",
        model::title(state, view, catalog),
        state,
        |ui, pane, state| inputs(ui, pane, state, view, catalog),
        |ui, state| messages(ui, state, view, catalog, refusal),
        |ui, pane, state| {
            let key = if state.modify.is_some() {
                ui::FORM_APPLY
            } else {
                ui::FORM_CREATE
            };
            let pause = offer_pause.then(|| catalog.tr(ui::FORM_PAUSE_BUTTON, &[]));
            buttons(
                ui,
                pane,
                &catalog.tr(key, &[]),
                &catalog.tr(ui::FORM_CANCEL, &[]),
                None,
                pause.as_deref(),
            );
        },
    )
}
