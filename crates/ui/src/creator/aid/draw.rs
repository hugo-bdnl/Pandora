//! Dessin de la rubrique « Préréglages », réutilisable par tout formulaire : il rend l'action, le formulaire l'applique.

use egui::{Color32, RichText};

use super::{AidModel, BAR, CANVAS, Comparison, GAP, Shape, VISIBLE_MIN};

/// Teinte d'un corps sans couleur calculée, et du repère.
const BODY_COLOR: Color32 = Color32::from_rgb(120, 170, 235);
const REFERENCE_COLOR: Color32 = Color32::from_rgb(170, 170, 170);
/// Préréglages par ligne et largeur d'une colonne, points.
const COLUMNS: usize = 2;
const COLUMN_WIDTH: f32 = 220.0;
const SLIDER_WIDTH: f32 = 220.0;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum AidAction {
    #[default]
    None,
    Preset(usize),
    /// Nouvelle position du curseur, de 0 à 1.
    Slide(f64),
}

fn presets(ui: &mut egui::Ui, id: &str, model: &AidModel, action: &mut AidAction) {
    ui.strong(&model.heading);
    egui::Grid::new((id, "presets"))
        .num_columns(COLUMNS)
        .min_col_width(COLUMN_WIDTH)
        .spacing([8.0, 2.0])
        .show(ui, |ui| {
            for (index, (name, active)) in model.presets.iter().enumerate() {
                if ui.selectable_label(*active, name).clicked() {
                    *action = AidAction::Preset(index);
                }
                if index % COLUMNS == COLUMNS - 1 {
                    ui.end_row();
                }
            }
        });
}

fn body_color(colour: Option<[f32; 3]>) -> Color32 {
    let Some([r, g, b]) = colour else {
        return BODY_COLOR;
    };
    let max = r.max(g).max(b);
    if max.is_nan() || max <= 0.0 {
        return BODY_COLOR;
    }
    egui::Rgba::from_rgb(r / max, g / max, b / max).into()
}

/// Les deux formes, posées sur la même ligne de base ; une forme trop petite n'est pas dessinée.
fn shapes(painter: &egui::Painter, rect: egui::Rect, c: &Comparison) {
    let base = rect.bottom();
    let mut x = rect.left();
    let color = body_color(c.colour);
    if c.body_px >= VISIBLE_MIN {
        let radius = c.body_px / 2.0;
        painter.circle_filled(egui::pos2(x + radius, base - radius), radius, color);
    }
    x += c.body_px + GAP;
    if c.reference_px < VISIBLE_MIN {
        return;
    }
    let size = match c.shape {
        Shape::Disc => {
            let radius = c.reference_px / 2.0;
            painter.circle_filled(
                egui::pos2(x + radius, base - radius),
                radius,
                REFERENCE_COLOR,
            );
            return;
        }
        Shape::Length => egui::vec2(c.reference_px, BAR),
        Shape::Height => egui::vec2(BAR, c.reference_px),
    };
    let bar = egui::Rect::from_min_size(egui::pos2(x, base - size.y), size);
    painter.rect_filled(bar, 0.0, REFERENCE_COLOR);
}

fn comparison(ui: &mut egui::Ui, c: &Comparison) {
    ui.horizontal(|ui| {
        let (rect, _) =
            ui.allocate_exact_size(egui::vec2(CANVAS.0, CANVAS.1), egui::Sense::hover());
        shapes(ui.painter(), rect, c);
        ui.vertical(|ui| {
            for line in &c.lines {
                ui.add(egui::Label::new(RichText::new(line).small()).wrap());
            }
        });
    });
}

/// Dessine la rubrique ; `id` distingue les formulaires.
pub fn show(ui: &mut egui::Ui, id: &str, model: &AidModel) -> AidAction {
    let mut action = AidAction::None;
    presets(ui, id, model, &mut action);
    if let Some(c) = &model.comparison {
        comparison(ui, c);
    }
    for text in &model.sentences {
        ui.label(text);
    }
    if let Some(slider) = &model.slider {
        ui.horizontal(|ui| {
            let mut position = slider.position;
            ui.spacing_mut().slider_width = SLIDER_WIDTH;
            let response = ui.add(egui::Slider::new(&mut position, 0.0..=1.0).show_value(false));
            let name = slider.accessible.clone();
            ui.ctx()
                .accesskit_node_builder(response.id, |node| node.set_label(name));
            if response.changed() && position != slider.position {
                action = AidAction::Slide(position);
            }
            ui.label(&slider.caption);
        });
    }
    ui.separator();
    action
}
