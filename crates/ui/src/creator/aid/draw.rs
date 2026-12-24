//! Dessin de la rubrique « Préréglages », réutilisable par tout formulaire : il rend l'action, le formulaire l'applique.

use egui::text::{LayoutJob, TextWrapping};
use egui::{Align2, Color32, FontId, TextFormat, TextStyle, pos2, vec2};

use super::{AidModel, Comparison, SHAPE_HEIGHT, VISIBLE_MIN, shapes};

/// Teintes propres au dessin (convention) : une étoile sans couleur calculée, la Terre, un petit corps, la Lune.
const STAR_WHITE: Color32 = Color32::from_rgb(235, 235, 235);
const EARTH_BLUE: Color32 = Color32::from_rgb(74, 118, 168);
const ROCK_BROWN: Color32 = Color32::from_rgb(140, 122, 104);
const MOON_GREY: Color32 = Color32::from_rgb(170, 170, 170);
/// Séparateur entre le terme technique et le nom de l'astre d'un préréglage.
const NAME_SEPARATOR: &str = " · ";
/// Préréglages par ligne et largeur d'une colonne, points.
const COLUMNS: usize = 2;
const COLUMN_WIDTH: f32 = 220.0;
const SLIDER_WIDTH: f32 = 220.0;
/// Marge de la bande de comparaison, points.
const MARGIN: f32 = 6.0;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum AidAction {
    #[default]
    None,
    Preset(usize),
    /// Nouvelle position du curseur, de 0 à 1.
    Slide(f64),
}

/// « Terme technique · Astre » : le terme en texte normal, l'astre atténué.
fn preset_job(ui: &egui::Ui, name: &str, active: bool) -> LayoutJob {
    let font = TextStyle::Button.resolve(ui.style());
    let visuals = ui.visuals();
    let (term_color, body_color) = if active {
        (
            visuals.selection.stroke.color,
            visuals.selection.stroke.color,
        )
    } else {
        (visuals.text_color(), visuals.weak_text_color())
    };
    let (term, body) = name
        .find(NAME_SEPARATOR)
        .map_or((name, ""), |at| name.split_at(at));
    let mut job = LayoutJob::default();
    job.append(term, 0.0, TextFormat::simple(font.clone(), term_color));
    job.append(body, 0.0, TextFormat::simple(font, body_color));
    job
}

fn presets(ui: &mut egui::Ui, id: &str, model: &AidModel, action: &mut AidAction) {
    ui.strong(&model.heading);
    egui::Grid::new((id, "presets"))
        .num_columns(COLUMNS)
        .min_col_width(COLUMN_WIDTH)
        .spacing([4.0, 3.0])
        .show(ui, |ui| {
            for (index, (name, active)) in model.presets.iter().enumerate() {
                let button = egui::Button::new(preset_job(ui, name, *active)).selected(*active);
                if ui.add(button).clicked() {
                    *action = AidAction::Preset(index);
                }
                if index % COLUMNS == COLUMNS - 1 {
                    ui.end_row();
                }
            }
        });
}

fn linear(colour: Option<[f32; 3]>, fallback: Color32) -> Color32 {
    colour.map_or(fallback, |[r, g, b]| egui::Rgba::from_rgb(r, g, b).into())
}

/// Couleurs du corps et du repère rond.
fn colours(c: &Comparison) -> (Color32, Color32) {
    let (body, reference) = if c.colours.reference.is_some() {
        (STAR_WHITE, STAR_WHITE)
    } else if c.earth {
        (ROCK_BROWN, EARTH_BLUE)
    } else {
        (ROCK_BROWN, MOON_GREY)
    };
    (
        linear(c.colours.body, body),
        linear(c.colours.reference, reference),
    )
}

/// Bande noire sur toute la largeur : les deux objets posés sur la même ligne de base, chacun avec son nom et sa taille
/// dessous, puis le rapport. Une forme trop petite n'est pas dessinée.
fn comparison(ui: &mut egui::Ui, c: &Comparison) {
    let font: FontId = TextStyle::Body.resolve(ui.style());
    let line = ui.fonts_mut(|f| f.row_height(&font));
    let height = MARGIN + SHAPE_HEIGHT + 3.0 * line + 2.0 * MARGIN;
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), height), egui::Sense::hover());
    let label = [
        c.body.0.as_str(),
        c.body.1.as_str(),
        c.reference.0.as_str(),
        c.reference.1.as_str(),
        c.ratio.as_str(),
    ]
    .join(", ");
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_label(label));
    let painter = ui.painter().with_clip_rect(rect);
    painter.rect_filled(rect, 4.0, Color32::BLACK);
    let base = rect.top() + MARGIN + SHAPE_HEIGHT;
    let half = rect.width() / 2.0;
    let (body_color, disc_color) = colours(c);
    let columns = [
        (rect.left() + half / 2.0, &c.body),
        (rect.left() + half * 1.5, &c.reference),
    ];
    if c.body_px >= VISIBLE_MIN {
        let radius = c.body_px / 2.0;
        painter.circle_filled(pos2(columns[0].0, base - radius), radius, body_color);
    }
    if c.reference_px >= VISIBLE_MIN {
        let (wide, tall) = c.shape.extent();
        let size = vec2(wide as f32, tall as f32) * c.reference_px;
        let min = pos2(columns[1].0 - size.x / 2.0, base - size.y);
        shapes::draw(
            &painter,
            egui::Rect::from_min_size(min, size),
            c.shape,
            disc_color,
        );
    }
    let text = ui.visuals().strong_text_color();
    for (x, (name, size)) in columns {
        for (row, value) in [name, size].into_iter().enumerate() {
            // Un nom long est coupé par « … » : il ne recouvre pas la colonne voisine.
            let mut job = LayoutJob::simple_singleline(value.clone(), font.clone(), text);
            job.wrap = TextWrapping::truncate_at_width(half - MARGIN);
            let galley = painter.layout_job(job);
            let at = pos2(x - galley.size().x / 2.0, base + MARGIN + row as f32 * line);
            painter.galley(at, galley, text);
        }
    }
    let at = pos2(rect.center().x, base + MARGIN + 2.0 * line);
    painter.text(at, Align2::CENTER_TOP, &c.ratio, font, text);
    for hidden in &c.too_small {
        ui.label(hidden);
    }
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
