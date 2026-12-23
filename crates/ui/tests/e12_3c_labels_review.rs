//! Lot 3c d'E1.2, correctifs de revue sur les libellés de marqueurs : M3 (bords de l'écran), M4 (ordre des couches), M5 (liste
//! figée, identité stable du libellé), m3 (molette). Chaque test a d'abord échoué sur le code avant correctif.

#[allow(dead_code)]
mod support;

use std::cell::RefCell;

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use pandora_i18n::Lang;
use pandora_i18n::keys::ui;
use pandora_model::{ObjectId, ObjectStore, Selection};
use pandora_ui::{MarkerAnchor, Ui, UiCommand};
use support::{Scene, catalog};

struct App {
    ui: Ui,
    commands: Vec<UiCommand>,
}

/// Ce que le test change entre deux images : marqueurs, table d'objets, sélection.
struct Shared {
    anchors: RefCell<Vec<MarkerAnchor>>,
    objects: RefCell<ObjectStore>,
    selected: RefCell<Option<ObjectId>>,
}

impl Shared {
    fn new(scene: &Scene, anchors: Vec<MarkerAnchor>) -> Self {
        Self {
            anchors: RefCell::new(anchors),
            objects: RefCell::new(scene.objects.clone()),
            selected: RefCell::new(None),
        }
    }

    /// Retire des objets de la table, comme une fusion ou un retrait par événement.
    fn remove(&self, scene: &Scene, names: &[&str]) {
        let kept: Vec<_> = self
            .objects
            .borrow()
            .iter()
            .filter(|o| !names.contains(&o.name.as_str()))
            .cloned()
            .collect();
        *self.objects.borrow_mut() = ObjectStore::empty()
            .with_objects(kept, &scene.categories)
            .expect("objets");
    }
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

fn harness<'a>(scene: &'a Scene, shared: &'a Shared) -> Harness<'a, App> {
    let app = App {
        ui: Ui::new(catalog(Lang::En)),
        commands: Vec::new(),
    };
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1920.0, 1080.0))
        .build_ui_state(
            move |ui, app: &mut App| {
                let selected = *shared.selected.borrow();
                let mut view = scene.view(
                    selected,
                    selected.and_then(|id| scene.states.get(&id)),
                    true,
                );
                let anchors = shared.anchors.borrow();
                let objects = shared.objects.borrow();
                view.marker_anchors = &anchors;
                view.objects = &objects;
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

fn click_at(h: &mut Harness<'_, App>, pos: egui::Pos2) {
    h.hover_at(pos);
    h.drag_at(pos);
    h.drop_at(pos);
    h.step();
}

fn centre_of(h: &Harness<'_, App>, label: &str) -> egui::Pos2 {
    h.get_by_label(label).rect().center()
}

// ---- M3 : un libellé qui déborde de l'écran ne chevauche pas son voisin --------------------------------------------------------

#[test]
fn m3_labels_near_the_screen_edges_are_laid_out_where_they_are_painted() {
    let scene = Scene::reference();
    // `Jupiter` ne déborde pas, `Neptune` si : sans borne, egui le ramène à gauche, sur `Jupiter`.
    let shared = Shared::new(
        &scene,
        vec![
            anchor(&scene, "Jupiter", 1830.0, 500.0),
            anchor(&scene, "Neptune", 1895.0, 505.0),
        ],
    );
    let h = harness(&scene, &shared);
    // Le libellé de `Neptune` est ramené dans la fenêtre avant la fusion : il touche alors celui de `Jupiter`, qui se groupent.
    // Jamais deux libellés peints qui se chevauchent.
    let shown: Vec<egui::Rect> = ["Jupiter", "Neptune", "Jupiter +1"]
        .iter()
        .filter_map(|n| h.query_by_label(n).map(|node| node.rect()))
        .collect();
    assert!(!shown.is_empty());
    for (i, a) in shown.iter().enumerate() {
        for b in &shown[i + 1..] {
            assert!(!a.intersects(*b), "libellés peints : {a:?} et {b:?}");
        }
    }
    assert!(h.query_by_label("Jupiter +1").is_some(), "ils se groupent");
}

#[test]
fn m3_painted_labels_stay_on_screen_and_apart_at_all_four_edges() {
    let scene = Scene::reference();
    let names = ["Mercury", "Venus", "Earth", "Mars", "Jupiter", "Saturn"];
    let mut seed = 99_u64;
    let mut lcg = move || {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (seed >> 40) as f32 / (1_u64 << 24) as f32
    };
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1920.0, 1080.0));
    for trial in 0..120 {
        let anchors: Vec<MarkerAnchor> = names
            .iter()
            .map(|name| {
                let (u, v) = (lcg() * 60.0, lcg());
                let (x, y) = match trial % 4 {
                    0 => (1860.0 + u, 60.0 + v * 960.0),
                    1 => (u, 60.0 + v * 960.0),
                    2 => (v * 1900.0, 1020.0 + u),
                    _ => (v * 1900.0, 50.0 + u),
                };
                anchor(&scene, name, x.min(1919.0), y.min(1079.0))
            })
            .collect();
        let shared = Shared::new(&scene, anchors);
        let h = harness(&scene, &shared);
        let shown: Vec<(String, egui::Rect)> = names
            .iter()
            .filter_map(|n| {
                h.query_by_label(n)
                    .map(|node| ((*n).to_owned(), node.rect()))
            })
            .collect();
        for (i, (name, rect)) in shown.iter().enumerate() {
            assert!(
                screen.contains_rect(*rect),
                "tour {trial} : {name} sort de l'écran ({rect:?})"
            );
            for (other, other_rect) in &shown[i + 1..] {
                assert!(
                    !rect.intersects(*other_rect),
                    "tour {trial} : {name} et {other} se chevauchent"
                );
            }
        }
    }
}

// ---- M4 : les libellés passent derrière les panneaux et fenêtres ---------------------------------------------------------------

#[test]
fn m4_a_marker_under_the_inspector_is_neither_drawn_over_it_nor_clickable_through_it() {
    let scene = Scene::reference();
    let earth = id_named(&scene, "Earth");
    let shared = Shared::new(&scene, vec![anchor(&scene, "Mars", 1700.0, 200.0)]);
    *shared.selected.borrow_mut() = Some(earth);
    let mut h = harness(&scene, &shared);
    let centre = centre_of(&h, "Mars");
    let top = h.ctx.layer_id_at(centre).expect("une couche");
    assert_eq!(
        top,
        egui::LayerId::new(egui::Order::Foreground, egui::Id::new("ui-inspector")),
        "l'inspecteur est au-dessus du libellé"
    );
    h.state_mut().commands.clear();
    click_at(&mut h, centre);
    assert!(
        selected(&h.state().commands).is_empty(),
        "le clic ne traverse pas l'inspecteur"
    );
}

#[test]
fn m4_a_marker_under_the_credits_window_is_covered_by_it() {
    let scene = Scene::reference();
    let shared = Shared::new(&scene, Vec::new());
    let mut h = harness(&scene, &shared);
    h.get_by_label(&catalog(Lang::En).tr(ui::CREDITS_BUTTON, &[]))
        .click();
    h.run();
    let title = catalog(Lang::En).tr(ui::CREDITS_TITLE, &[]);
    let window = h.get_by_label(&title).rect();
    let spot = window.center() + egui::vec2(0.0, 40.0);
    *shared.anchors.borrow_mut() = vec![anchor(&scene, "Mars", spot.x - 30.0, spot.y)];
    h.run();
    let centre = centre_of(&h, "Mars");
    assert!(
        window.contains(centre),
        "le libellé est sous la fenêtre ({window:?}, {centre:?})"
    );
    let top = h.ctx.layer_id_at(centre).expect("une couche");
    assert_ne!(top.order, egui::Order::Background, "{top:?}");
    h.state_mut().commands.clear();
    click_at(&mut h, centre);
    assert!(
        selected(&h.state().commands).is_empty(),
        "le clic ne traverse pas la fenêtre"
    );
}

#[test]
fn m4_the_open_list_stays_above_the_panels() {
    let scene = Scene::reference();
    let earth = id_named(&scene, "Earth");
    // Le groupe est juste à gauche de l'inspecteur : sa liste déborde dessus.
    let shared = Shared::new(
        &scene,
        vec![
            anchor(&scene, "Jupiter", 1480.0, 120.0),
            anchor(&scene, "Io", 1482.0, 121.0),
        ],
    );
    *shared.selected.borrow_mut() = Some(earth);
    let mut h = harness(&scene, &shared);
    h.get_by_label("Jupiter +1").click();
    h.run();
    let io = centre_of(&h, "Io");
    let top = h.ctx.layer_id_at(io).expect("une couche");
    assert_eq!(
        top.order,
        egui::Order::Tooltip,
        "la liste ouverte est au-dessus de tout : {top:?}"
    );
}

// ---- M5 : liste figée, identité stable ---------------------------------------------------------------------------------------

fn jupiter_system(scene: &Scene) -> Vec<MarkerAnchor> {
    let mut anchors = vec![anchor(scene, "Jupiter", 600.0, 400.0)];
    for (i, moon) in ["Io", "Europa", "Ganymede", "Callisto"].iter().enumerate() {
        anchors.push(anchor(
            scene,
            moon,
            603.0 + 3.0 * i as f32,
            398.0 + 2.0 * i as f32,
        ));
    }
    anchors
}

#[test]
fn m5_an_open_list_survives_the_disappearance_of_a_member_and_then_of_the_main_body() {
    let scene = Scene::reference();
    let shared = Shared::new(&scene, jupiter_system(&scene));
    let mut h = harness(&scene, &shared);
    h.get_by_label("Jupiter +4").click();
    h.run();
    for name in ["Io", "Europa", "Ganymede", "Callisto"] {
        assert!(h.query_by_label(name).is_some(), "{name}");
    }
    // Europe est absorbée : elle sort de la liste, les autres restent.
    shared.remove(&scene, &["Europa"]);
    h.run();
    assert!(h.query_by_label("Europa").is_none());
    assert!(h.query_by_label("Io").is_some() && h.query_by_label("Callisto").is_some());
    // Puis Jupiter, le corps principal : la liste reste ouverte, sans lui.
    shared.remove(&scene, &["Jupiter"]);
    h.run();
    assert!(
        h.query_by_label("Io").is_some(),
        "la liste ne se ferme pas quand le principal disparaît"
    );
    assert!(h.query_by_label("Ganymede").is_some() && h.query_by_label("Callisto").is_some());
    assert!(h.query_by_label("Jupiter").is_none());
    h.get_by_label("Ganymede").click();
    h.run();
    assert_eq!(
        selected(&h.state().commands),
        vec![id_named(&scene, "Ganymede")]
    );
}

#[test]
fn m5_a_press_then_release_on_a_list_button_never_selects_another_body() {
    let scene = Scene::reference();
    let shared = Shared::new(&scene, jupiter_system(&scene));
    let mut h = harness(&scene, &shared);
    h.get_by_label("Jupiter +4").click();
    h.run();
    let pressed = centre_of(&h, "Callisto");
    h.hover_at(pressed);
    h.drag_at(pressed);
    h.step();
    // Entre l'appui et le relâchement, un corps plus haut de la liste disparaît : les boutons suivants montent d'un rang.
    shared.remove(&scene, &["Io"]);
    h.step();
    h.drop_at(pressed);
    h.step();
    h.run();
    let chosen = selected(&h.state().commands);
    assert!(
        chosen.is_empty() || chosen == vec![id_named(&scene, "Callisto")],
        "sélection d'un autre corps que celui sur lequel on a appuyé : {chosen:?}"
    );
}

#[test]
fn m5_a_press_then_release_on_a_group_label_survives_a_change_of_main_body() {
    let scene = Scene::reference();
    let shared = Shared::new(
        &scene,
        vec![
            anchor(&scene, "Jupiter", 600.0, 400.0),
            anchor(&scene, "Io", 602.0, 401.0),
            anchor(&scene, "Europa", 604.0, 402.0),
            anchor(&scene, "Ganymede", 606.0, 399.0),
        ],
    );
    let mut h = harness(&scene, &shared);
    let pressed = centre_of(&h, "Jupiter +3");
    h.hover_at(pressed);
    h.drag_at(pressed);
    h.step();
    // Entre l'appui et le relâchement, Jupiter disparaît : Ganymède devient le corps principal du groupe.
    shared.remove(&scene, &["Jupiter"]);
    h.step(); // une seule image : au-delà de 0,8 s d'appui, egui ne voit plus un clic

    assert!(
        h.query_by_label("Ganymede +2").is_some(),
        "le groupe a changé de nom"
    );
    h.drop_at(pressed);
    h.step();
    h.run();
    assert!(
        h.query_by_label("Io").is_some(),
        "le clic a ouvert la liste malgré le changement de principal"
    );
}

// ---- m3 : la molette traverse les libellés --------------------------------------------------------------------------------------

#[test]
fn m3_the_pointer_over_a_label_is_reported_so_that_the_wheel_reaches_the_navigation() {
    let scene = Scene::reference();
    let earth = id_named(&scene, "Earth");
    let shared = Shared::new(
        &scene,
        vec![
            anchor(&scene, "Mars", 1700.0, 200.0),
            anchor(&scene, "Venus", 300.0, 300.0),
        ],
    );
    let mut h = harness(&scene, &shared);
    let inspector_free =
        |h: &Harness<'_, App>, p: egui::Pos2| h.state().ui.pointer_over_marker_label(&h.ctx, p);
    let venus = centre_of(&h, "Venus");
    assert!(inspector_free(&h, venus), "sur un libellé");
    assert!(
        !inspector_free(&h, egui::pos2(900.0, 700.0)),
        "dans le vide"
    );
    // Sous l'inspecteur : le libellé est caché, la molette est celle de l'inspecteur.
    *shared.selected.borrow_mut() = Some(earth);
    h.run();
    let mars = centre_of(&h, "Mars");
    assert!(
        !inspector_free(&h, mars),
        "un libellé sous un panneau ne laisse pas passer la molette"
    );
}
