//! Lot 3c d'E1.2, CA-133 (libellés) côté interface, sur les 26 corps réels de la scène de référence : chaque marqueur porte le
//! nom du corps (FR / EN) ; des marqueurs proches forment un libellé « Corps principal +N » ; chaque lune d'un groupe se
//! sélectionne en deux clics (le libellé, puis la liste) ; un corps seul en un clic ; les masses-tests n'ont pas de libellé.

#[allow(dead_code)]
mod support;

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use pandora_i18n::Lang;
use pandora_model::{CategoryId, Object, ObjectId, Provenance, RegionId, Selection, SourceId};
use pandora_ui::{MarkerAnchor, Ui, UiCommand};
use support::{Scene, catalog};

struct App {
    ui: Ui,
    commands: Vec<UiCommand>,
}

fn id_named(scene: &Scene, name: &str) -> ObjectId {
    scene
        .objects
        .iter()
        .find(|o| o.name == name)
        .expect(name)
        .id
}

fn anchor(scene: &Scene, name: &str, x: f32, y: f32) -> MarkerAnchor {
    MarkerAnchor {
        id: id_named(scene, name),
        px: [x, y],
    }
}

/// Jupiter et ses 4 lunes à quelques pixels les uns des autres (vue de 1 au), Uranus et ses 5 lunes ailleurs, la Terre seule.
fn crowded_sky(scene: &Scene) -> Vec<MarkerAnchor> {
    let mut anchors = vec![anchor(scene, "Jupiter", 600.0, 400.0)];
    for (i, moon) in ["Io", "Europa", "Ganymede", "Callisto"].iter().enumerate() {
        anchors.push(anchor(
            scene,
            moon,
            603.0 + 3.0 * i as f32,
            398.0 + 2.0 * i as f32,
        ));
    }
    anchors.push(anchor(scene, "Uranus", 1200.0, 700.0));
    for (i, moon) in ["Miranda", "Ariel", "Umbriel", "Titania", "Oberon"]
        .iter()
        .enumerate()
    {
        anchors.push(anchor(
            scene,
            moon,
            1203.0 + 2.0 * i as f32,
            699.0 + 3.0 * i as f32,
        ));
    }
    anchors.push(anchor(scene, "Earth", 300.0, 200.0));
    anchors
}

fn harness<'a>(scene: &'a Scene, lang: Lang, anchors: &'a [MarkerAnchor]) -> Harness<'a, App> {
    let app = App {
        ui: Ui::new(catalog(lang)),
        commands: Vec::new(),
    };
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1920.0, 1080.0))
        .build_ui_state(
            move |ui, app: &mut App| {
                let mut view = scene.view(None, None, true);
                view.marker_anchors = anchors;
                let ctx = ui.ctx().clone();
                let commands = app.ui.frame(&ctx, &view);
                app.commands.extend(commands);
            },
            app,
        );
    harness.run();
    harness
}

fn selected(commands: &[UiCommand]) -> Vec<ObjectId> {
    commands
        .iter()
        .filter_map(|c| match c {
            UiCommand::Select(Some(Selection::Object(id))) => Some(*id),
            _ => None,
        })
        .collect()
}

#[test]
fn each_marker_shows_its_name_and_close_ones_are_grouped_under_the_main_body() {
    let scene = Scene::reference();
    let anchors = crowded_sky(&scene);
    for (lang, earth, jupiter, uranus, io) in [
        (Lang::En, "Earth", "Jupiter +4", "Uranus +5", "Io"),
        (Lang::Fr, "Terre", "Jupiter +4", "Uranus +5", "Io"),
    ] {
        let h = harness(&scene, lang, &anchors);
        assert!(h.query_by_label(earth).is_some(), "{lang:?} Terre / Earth");
        assert!(h.query_by_label(jupiter).is_some(), "{lang:?} {jupiter}");
        assert!(h.query_by_label(uranus).is_some(), "{lang:?} {uranus}");
        // Les lunes d'un groupe n'ont pas de libellé propre tant que la liste est fermée.
        assert!(h.query_by_label(io).is_none(), "{lang:?} {io}");
    }
}

#[test]
fn every_moon_of_a_group_is_selected_in_two_clicks() {
    let scene = Scene::reference();
    let anchors = crowded_sky(&scene);
    let cases = [
        ("Jupiter +4", vec!["Io", "Europa", "Ganymede", "Callisto"]),
        (
            "Uranus +5",
            vec!["Miranda", "Ariel", "Umbriel", "Titania", "Oberon"],
        ),
    ];
    for (group, moons) in cases {
        for moon in moons {
            let mut h = harness(&scene, Lang::En, &anchors);
            h.get_by_label(group).click(); // premier clic : la liste s'ouvre
            h.run();
            assert!(
                h.state().commands.is_empty(),
                "{group} : ouvrir ne sélectionne rien"
            );
            h.get_by_label(moon).click(); // second clic : sélection
            h.run();
            assert_eq!(
                selected(&h.state().commands),
                vec![id_named(&scene, moon)],
                "{group} -> {moon}"
            );
        }
    }
}

#[test]
fn the_group_list_names_the_moons_in_french_and_the_main_body_selects_too() {
    let scene = Scene::reference();
    let anchors = crowded_sky(&scene);
    let mut h = harness(&scene, Lang::Fr, &anchors);
    h.get_by_label("Jupiter +4").click();
    h.run();
    for name in ["Io", "Europe", "Ganymède", "Callisto"] {
        assert!(h.query_by_label(name).is_some(), "{name}");
    }
    h.get_by_label("Europe").click();
    h.run();
    assert_eq!(
        selected(&h.state().commands),
        vec![id_named(&scene, "Europa")]
    );
}

#[test]
fn a_lone_marker_is_selected_in_one_click() {
    let scene = Scene::reference();
    let anchors = crowded_sky(&scene);
    let mut h = harness(&scene, Lang::En, &anchors);
    h.get_by_label("Earth").click();
    h.run();
    assert_eq!(
        selected(&h.state().commands),
        vec![id_named(&scene, "Earth")]
    );
}

#[test]
fn a_test_mass_gets_no_label() {
    let mut scene = Scene::reference();
    // Masse-test du jeu de données ; une masse créée, elle, porte un nom (CA-208).
    let provenance = Provenance::Real {
        source: SourceId(1),
    };
    let mass = Object {
        id: ObjectId(1 << 32),
        category: CategoryId::new("test_mass"),
        name: "TM-0001".to_owned(),
        horizons_id: Some("1;".to_owned()),
        region: RegionId(0),
        provenance: provenance.clone(),
        state_provenance: provenance,
        properties: Default::default(),
    };
    scene.objects = scene
        .objects
        .with_object(mass, &scene.categories)
        .expect("masse-test");
    let anchors = [
        MarkerAnchor {
            id: ObjectId(1 << 32),
            px: [900.0, 500.0],
        },
        anchor(&scene, "Mars", 300.0, 200.0),
    ];
    let h = harness(&scene, Lang::En, &anchors);
    assert!(h.query_by_label("TM-0001").is_none());
    assert!(h.query_by_label("Mars").is_some());
}

#[test]
fn a_marker_outside_the_window_or_of_an_unknown_object_gets_no_label() {
    let scene = Scene::reference();
    let anchors = [
        anchor(&scene, "Mars", -50.0, 200.0),
        anchor(&scene, "Venus", 5000.0, 200.0),
        MarkerAnchor {
            id: ObjectId(987_654_321),
            px: [100.0, 100.0],
        },
    ];
    let h = harness(&scene, Lang::En, &anchors);
    assert!(h.query_by_label("Mars").is_none() && h.query_by_label("Venus").is_none());
}

#[test]
fn the_painted_labels_occupy_exactly_the_rectangles_of_the_layout() {
    // Le test de non-chevauchement porte sur `layout` ; celui-ci garantit que ce qui est peint a ces rectangles.
    let scene = Scene::reference();
    let anchors = crowded_sky(&scene);
    let h = harness(&scene, Lang::En, &anchors);
    let mut view = scene.view(None, None, true);
    view.marker_anchors = &anchors;
    let placed = pandora_ui::marker_labels::place(
        &h.ctx,
        &mut pandora_ui::marker_labels::LabelState::default(),
        &view,
        &catalog(Lang::En),
    );
    assert_eq!(placed.len(), 3, "Jupiter +4, Uranus +5, Terre");
    for label in &placed {
        let id = egui::Id::new(("ui-marker-label", label.slot));
        let drawn = h.ctx.memory(|m| m.area_rect(id)).expect("libellé peint");
        assert!(
            (drawn.min - label.rect.min).length() < 0.6
                && (drawn.size() - label.rect.size()).length() < 0.6,
            "{} : peint {drawn:?}, calculé {:?}",
            label.text,
            label.rect
        );
    }
}
