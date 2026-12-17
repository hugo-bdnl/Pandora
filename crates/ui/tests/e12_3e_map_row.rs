//! Lot 3e d'E1.2 (CA-136, EF-04 (7), EF-10, EF-44) côté interface : la ligne « Carte » du panneau d'un corps à carte partielle
//! (part cartographiée, source, badge « dérivé »), FR et EN ; aucune ligne pour un corps à carte complète ; le libellé
//! « non cartographié » (texte FR / EN, ancres de l'hôte, sans clic, derrière les panneaux).

#[allow(dead_code)]
mod support;

use pandora_i18n::Lang;
use pandora_i18n::keys::ui;
use pandora_model::BadgeKind;
use pandora_ui::map_coverage::{labels, percent_text};
use pandora_ui::panels::inspector;
use pandora_ui::{MapCoverage, MarkerAnchor};
use support::{Scene, catalog};

const SOURCE: &str = "USGS Astrogeology Science Center; NASA/JHUAPL/SwRI/LPI";

fn scene_with_pluto_map(fraction: f64) -> (Scene, pandora_model::ObjectId) {
    let mut scene = Scene::reference();
    let pluto = scene
        .objects
        .iter()
        .find(|o| o.name == "Pluto")
        .expect("Pluton")
        .id;
    scene.map_coverages.insert(
        pluto,
        MapCoverage {
            mapped_fraction: fraction,
            source: SOURCE.to_owned(),
        },
    );
    (scene, pluto)
}

#[test]
fn e12_3e_partial_map_body_has_a_map_row_with_share_source_and_derived_badge_in_both_languages() {
    let (scene, pluto) = scene_with_pluto_map(0.7686);
    for (lang, value) in [
        (Lang::En, "76.8 % mapped"),
        (Lang::Fr, "76,8 % cartographié"),
    ] {
        let c = catalog(lang);
        let rows = inspector::rows(&scene.view_of(pluto), &c)
            .expect("panneau")
            .rows;
        let row = rows
            .iter()
            .find(|r| r.label == c.tr(ui::ROW_MAP, &[]))
            .unwrap_or_else(|| panic!("{lang:?} : pas de ligne Carte dans {rows:?}"));
        assert_eq!(row.value, value, "{lang:?}");
        assert_eq!(row.kind, BadgeKind::Derived, "{lang:?}");
        assert!(
            !row.badge.is_empty() && !row.badge.contains('⟦'),
            "{lang:?}"
        );
        assert!(row.detail.contains(SOURCE), "{lang:?} : {}", row.detail);
        assert!(!row.detail.contains('⟦'), "{lang:?} : {}", row.detail);
    }
    assert_eq!(
        catalog(Lang::Fr).tr(ui::ROW_MAP, &[]),
        "Carte",
        "libellé FR de la ligne"
    );
    assert_eq!(catalog(Lang::En).tr(ui::ROW_MAP, &[]), "Map");
}

#[test]
fn e12_3e_a_fully_mapped_body_has_no_map_row() {
    let scene = Scene::reference();
    for lang in [Lang::En, Lang::Fr] {
        let c = catalog(lang);
        for id in scene.ids() {
            let rows = inspector::rows(&scene.view_of(id), &c)
                .expect("panneau")
                .rows;
            assert!(
                rows.iter().all(|r| r.label != c.tr(ui::ROW_MAP, &[])),
                "{id:?} {lang:?}"
            );
        }
    }
}

#[test]
fn e12_3e_a_nearly_complete_map_never_reads_one_hundred_percent() {
    assert_eq!(percent_text(0.99999, Lang::En), "99.9");
    assert_eq!(percent_text(0.99999, Lang::Fr), "99,9");
    assert_eq!(percent_text(0.3399, Lang::En), "33.9");
}

#[test]
fn e12_3e_unmapped_label_text_exists_in_both_languages_and_follows_the_host_anchors() {
    let (scene, pluto) = scene_with_pluto_map(0.77);
    let anchors = [MarkerAnchor {
        id: pluto,
        px: [600.0, 400.0],
    }];
    let mut view = scene.view_of(pluto);
    view.unmapped_anchors = &anchors;
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1920.0, 1080.0));
    for (lang, text) in [(Lang::En, "unmapped"), (Lang::Fr, "non cartographié")] {
        let l = labels(&view, &catalog(lang), 2.0, screen);
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].text, text);
        assert_eq!(
            l[0].pos,
            egui::pos2(300.0, 200.0),
            "pixels physiques -> points"
        );
    }
    // Une ancre hors fenêtre, ou d'un corps inconnu, ne donne pas de libellé.
    let anchors = [
        MarkerAnchor {
            id: pluto,
            px: [5000.0, 400.0],
        },
        MarkerAnchor {
            id: pandora_model::ObjectId(999_999),
            px: [100.0, 100.0],
        },
    ];
    view.unmapped_anchors = &anchors;
    assert!(labels(&view, &catalog(Lang::En), 2.0, screen).is_empty());
}

/// Rectangles (points) des textes peints par `map_coverage::show` dans une fenêtre de `size` points, avec leur contenu.
fn painted_texts(
    view: &pandora_ui::UiView<'_>,
    catalog: &pandora_i18n::Catalog,
    size: egui::Vec2,
) -> Vec<(String, egui::Rect)> {
    let ctx = egui::Context::default();
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
        ..Default::default()
    };
    let mut out = Vec::new();
    for _ in 0..2 {
        let mut full = ctx.run_ui(raw.clone(), |ui| {
            pandora_ui::map_coverage::show(ui.ctx(), view, catalog);
        });
        full.textures_delta.clear();
        out = full
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => Some((
                    t.galley.text().to_owned(),
                    t.galley.rect.translate(t.pos.to_vec2()),
                )),
                _ => None,
            })
            .collect();
    }
    out
}

#[test]
fn e12_3e_unmapped_label_text_shape_is_emitted_in_both_languages() {
    let (scene, pluto) = scene_with_pluto_map(0.77);
    let anchors = [MarkerAnchor {
        id: pluto,
        px: [400.0, 300.0],
    }];
    let mut view = scene.view_of(pluto);
    view.unmapped_anchors = &anchors;
    for (lang, text) in [(Lang::En, "unmapped"), (Lang::Fr, "non cartographié")] {
        let texts = painted_texts(&view, &catalog(lang), egui::vec2(800.0, 600.0));
        let hit: Vec<_> = texts.iter().filter(|(t, _)| t == text).collect();
        assert_eq!(hit.len(), 1, "{lang:?} : {texts:?}");
        // Centré sur l'ancre (points = pixels à 1 point par pixel).
        assert!(
            (hit[0].1.center() - egui::pos2(400.0, 300.0)).length() < 2.0,
            "{:?}",
            hit[0]
        );
    }
    // Sans ancre : rien n'est peint.
    view.unmapped_anchors = &[];
    assert!(painted_texts(&view, &catalog(Lang::En), egui::vec2(800.0, 600.0)).is_empty());
}

#[test]
fn e12_3e_unmapped_label_is_pulled_inside_the_window_at_every_edge() {
    let (scene, pluto) = scene_with_pluto_map(0.77);
    let size = egui::vec2(800.0, 600.0);
    for (x, y) in [
        (2.0, 300.0),
        (798.0, 300.0),
        (400.0, 1.0),
        (400.0, 599.0),
        (0.5, 0.5),
        (799.5, 599.5),
    ] {
        let anchors = [MarkerAnchor {
            id: pluto,
            px: [x, y],
        }];
        let mut view = scene.view_of(pluto);
        view.unmapped_anchors = &anchors;
        let texts = painted_texts(&view, &catalog(Lang::Fr), size);
        assert_eq!(texts.len(), 1, "({x}, {y})");
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
        assert!(
            screen.contains_rect(texts[0].1),
            "({x}, {y}) : {:?} coupé",
            texts[0].1
        );
    }
}

#[test]
fn e12_3e_close_button_stays_visible_at_1536_by_864_for_a_partial_map_moon() {
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    let (scene, pluto) = scene_with_pluto_map(0.7686);
    let size = egui::vec2(1024.0, 576.0); // 1536 x 864 px à 150 % de mise à l'échelle
    for (lang, close) in [(Lang::En, "Close"), (Lang::Fr, "Fermer")] {
        let mut ui = pandora_ui::Ui::new(catalog(lang));
        let mut harness = Harness::builder().with_size(size).build_ui(|hui| {
            let view = scene.view_of(pluto);
            let ctx = hui.ctx().clone();
            ui.frame(&ctx, &view);
        });
        harness.run();
        let rect = harness.get_by_label(close).rect();
        eprintln!("{lang:?} : bouton {rect:?}");
        // Sous le panneau des événements du bas (190 pt réservés pour la barre du temps) : jamais hors de la zone du panneau.
        assert!(
            rect.max.y <= size.y - 190.0 + 52.0 + 8.0,
            "{lang:?} : le bouton {close} déborde du panneau : {rect:?}"
        );
    }
}
