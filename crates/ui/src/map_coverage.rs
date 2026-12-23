//! Cartes partielles (lot 3e d'E1.2, CA-136, D105, EF-04 (7)) : la part cartographiée d'un corps (ligne « Carte » du panneau
//! EF-10) et le libellé « non cartographié » ancré sur sa plus grande zone non cartographiée visible.
//!
//! L'hôte calcule tout (masque de la texture, géométrie visible, hystérésis) : l'interface reçoit la part et la source de chaque
//! corps à carte partielle (`MapCoverages`) et, à chaque image, les ancres des libellés à peindre (`UiView::unmapped_anchors`).
//! Le libellé est peint sans widget : il ne prend aucun clic, n'est pas un marqueur, et reste derrière les panneaux.

use std::collections::BTreeMap;

use egui::{Pos2, Rect};
use pandora_i18n::Catalog;
use pandora_i18n::keys::ui;
use pandora_model::ObjectId;

use crate::ui::UiView;

/// Part cartographiée d'un corps à carte partielle et crédit de sa carte.
#[derive(Debug, Clone, PartialEq)]
pub struct MapCoverage {
    /// Part de la surface cartographiée, dans ]0 ; 1[ (jamais écrite en dur : lue dans le masque de la texture).
    pub mapped_fraction: f64,
    /// Crédit de la carte (`assets/LICENSES.md`) ; vide si la ligne de la texture n'y est pas.
    pub source: String,
}

/// Corps à carte partielle (une carte complète, ou sans texture, n'y figure pas).
pub type MapCoverages = BTreeMap<ObjectId, MapCoverage>;

/// Part cartographiée en pourcentage, une décimale, ARRONDIE VERS LE BAS : une carte presque complète ne s'écrit jamais « 100 % ».
pub fn percent_text(fraction: f64, lang: pandora_i18n::Lang) -> String {
    let tenths = (fraction.clamp(0.0, 1.0) * 1000.0).floor() as u32;
    let text = format!("{}.{}", tenths / 10, tenths % 10);
    match lang {
        pandora_i18n::Lang::Fr => text.replace('.', ","),
        pandora_i18n::Lang::En => text,
    }
}

/// Un libellé à peindre : position en points egui et texte.
#[derive(Debug, Clone, PartialEq)]
pub struct UnmappedLabel {
    pub id: ObjectId,
    pub pos: Pos2,
    pub text: String,
}

/// Libellés de cette image : les ancres de l'hôte dont le corps est connu, dans la fenêtre `screen` (points).
pub fn labels(
    view: &UiView<'_>,
    catalog: &Catalog,
    pixels_per_point: f32,
    screen: Rect,
) -> Vec<UnmappedLabel> {
    let text = catalog.tr(ui::UNMAPPED_LABEL, &[]);
    view.unmapped_anchors
        .iter()
        .filter(|a| view.objects.get(a.id).is_some())
        .map(|a| UnmappedLabel {
            id: a.id,
            pos: Pos2::new(a.px[0], a.px[1]) / pixels_per_point,
            text: text.clone(),
        })
        .filter(|l| screen.contains(l.pos))
        .collect()
}

/// `rect` décalé pour tenir dans `screen` (un libellé d'ancre au bord de la fenêtre n'est pas coupé) ; plus grand que `screen`,
/// il reste collé au bord haut gauche.
fn keep_inside(rect: Rect, screen: Rect) -> Rect {
    let shift = |min: f32, max: f32, lo: f32, hi: f32| (lo - min).max(0.0) - (max - hi).max(0.0);
    let dx = shift(rect.min.x, rect.max.x, screen.min.x, screen.max.x);
    let dy = shift(rect.min.y, rect.max.y, screen.min.y, screen.max.y);
    rect.translate(egui::vec2(dx, dy))
}

/// Peint les libellés derrière tous les panneaux (`Order::Background`) ; un libellé dont l'ancre est sous un panneau ou une
/// fenêtre n'est pas peint. Aucune interaction : ni clic, ni survol.
pub fn show(ctx: &egui::Context, view: &UiView<'_>, catalog: &Catalog) {
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Background,
        egui::Id::new("ui-unmapped-labels"),
    ));
    for label in labels(view, catalog, ctx.pixels_per_point(), ctx.content_rect()) {
        let covered = ctx
            .layer_id_at(label.pos)
            .is_some_and(|layer| layer.order != egui::Order::Background);
        if covered {
            continue;
        }
        let galley = painter.layout_no_wrap(
            label.text,
            egui::FontId::proportional(12.0),
            egui::Color32::from_rgb(220, 220, 228),
        );
        let rect = keep_inside(
            Rect::from_center_size(label.pos, galley.size()).expand(3.0),
            ctx.content_rect(),
        );
        painter.rect_filled(rect, 3.0, egui::Color32::from_black_alpha(130));
        painter.galley(
            rect.center() - galley.size() / 2.0,
            galley,
            egui::Color32::WHITE,
        );
    }
}
