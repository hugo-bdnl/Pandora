//! Silhouettes vectorielles des repères terrestres, dessinées dans le rectangle que leur grandeur citée donne. Dessins de
//! Pandora, illustratifs : seule la grandeur citée est à l'échelle. Aucune image externe.

use egui::epaint::Mesh;
use egui::{Color32, Painter, Pos2, Rect, Shape as Drawn, Stroke, pos2};

use super::Shape;

const GREY: Color32 = Color32::from_rgb(170, 170, 170);
const DARK: Color32 = Color32::from_rgb(70, 70, 70);
const SNOW: Color32 = Color32::from_rgb(235, 235, 235);

/// Contour simplifié de la Corse, en fractions du rectangle (x vers l'est, y vers le sud).
const CORSICA: [(f32, f32); 20] = [
    (0.70, 0.00),
    (0.78, 0.02),
    (0.75, 0.14),
    (0.80, 0.24),
    (0.97, 0.29),
    (1.00, 0.44),
    (0.96, 0.65),
    (0.86, 0.82),
    (0.75, 1.00),
    (0.48, 0.95),
    (0.30, 0.87),
    (0.36, 0.77),
    (0.15, 0.68),
    (0.27, 0.62),
    (0.04, 0.54),
    (0.22, 0.49),
    (0.00, 0.41),
    (0.27, 0.34),
    (0.66, 0.22),
    (0.69, 0.11),
];

/// Point du rectangle aux fractions données.
fn at(rect: Rect, (x, y): (f32, f32)) -> Pos2 {
    pos2(
        rect.left() + x * rect.width(),
        rect.top() + y * rect.height(),
    )
}

fn polygon(painter: &Painter, rect: Rect, points: &[(f32, f32)], color: Color32) {
    let points = points.iter().map(|p| at(rect, *p)).collect();
    painter.add(Drawn::convex_polygon(points, color, Stroke::NONE));
}

fn block(painter: &Painter, rect: Rect, from: (f32, f32), to: (f32, f32), color: Color32) {
    painter.rect_filled(
        Rect::from_min_max(at(rect, from), at(rect, to)),
        0.0,
        color,
    );
}

fn bus(painter: &Painter, rect: Rect) {
    block(painter, rect, (0.0, 0.0), (1.0, 0.82), GREY);
    for window in 0..6 {
        let left = 0.05 + window as f32 * 0.155;
        block(painter, rect, (left, 0.12), (left + 0.11, 0.45), DARK);
    }
    let wheel = rect.height() * 0.18;
    for x in [0.18, 0.80] {
        let centre = pos2(at(rect, (x, 0.0)).x, rect.bottom() - wheel);
        painter.circle(centre, wheel, DARK, Stroke::new(1.0, GREY));
    }
}

/// Terrain vu de dessus : lignes de touche, médiane, rond central, surfaces de réparation.
fn pitch(painter: &Painter, rect: Rect) {
    let line = Stroke::new(1.0, GREY);
    let outline = |from, to| {
        let area = Rect::from_min_max(at(rect, from), at(rect, to));
        painter.rect_stroke(area, 0.0, line, egui::StrokeKind::Inside);
    };
    outline((0.0, 0.0), (1.0, 1.0));
    outline((0.0, 0.22), (0.16, 0.78));
    outline((0.84, 0.22), (1.0, 0.78));
    painter.line_segment([at(rect, (0.5, 0.0)), at(rect, (0.5, 1.0))], line);
    painter.circle_stroke(rect.center(), rect.height() * 0.16, line);
}

fn tower(painter: &Painter, rect: Rect) {
    // Deux piliers évasés, deux plateformes, le fût et la flèche.
    polygon(
        painter,
        rect,
        &[(0.0, 1.0), (0.22, 0.68), (0.40, 0.68), (0.22, 1.0)],
        GREY,
    );
    polygon(
        painter,
        rect,
        &[(0.78, 1.0), (0.60, 0.68), (0.78, 0.68), (1.0, 1.0)],
        GREY,
    );
    block(painter, rect, (0.18, 0.63), (0.82, 0.69), GREY);
    polygon(
        painter,
        rect,
        &[(0.27, 0.63), (0.39, 0.39), (0.61, 0.39), (0.73, 0.63)],
        GREY,
    );
    block(painter, rect, (0.33, 0.35), (0.67, 0.40), GREY);
    polygon(
        painter,
        rect,
        &[(0.39, 0.35), (0.48, 0.07), (0.52, 0.07), (0.61, 0.35)],
        GREY,
    );
    block(painter, rect, (0.48, 0.0), (0.52, 0.08), GREY);
}

fn mountain(painter: &Painter, rect: Rect) {
    polygon(
        painter,
        rect,
        &[(0.0, 1.0), (0.26, 0.42), (0.55, 1.0)],
        DARK,
    );
    polygon(
        painter,
        rect,
        &[(0.18, 1.0), (0.60, 0.0), (1.0, 1.0)],
        GREY,
    );
    polygon(
        painter,
        rect,
        &[(0.491, 0.26), (0.60, 0.0), (0.704, 0.26)],
        SNOW,
    );
}

/// Contour non convexe : un éventail de triangles depuis un point d'où tout le contour se voit à peu près.
fn island(painter: &Painter, rect: Rect) {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(at(rect, (0.60, 0.55)), GREY);
    for point in CORSICA {
        mesh.colored_vertex(at(rect, point), GREY);
    }
    let count = CORSICA.len() as u32;
    for i in 0..count {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % count);
    }
    painter.add(Drawn::mesh(mesh));
}

/// Dessine la silhouette dans `rect` ; `disc` est la couleur d'un repère rond (Soleil, Terre, Lune).
pub fn draw(painter: &Painter, rect: Rect, shape: Shape, disc: Color32) {
    match shape {
        Shape::Disc => {
            painter.circle_filled(rect.center(), rect.width() / 2.0, disc);
        }
        Shape::Bus => bus(painter, rect),
        Shape::Pitch => pitch(painter, rect),
        Shape::Tower => tower(painter, rect),
        Shape::Mountain => mountain(painter, rect),
        Shape::Island => island(painter, rect),
    }
}
