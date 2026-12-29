//! Lot A5b d'E2.2a, de bout en bout sur le VRAI hôte avec les visiteurs, sans fenêtre ni GPU : recherche, fiche, « Voir
//! le passage » et suivi (CA-247, CA-248), partie d'avant les visiteurs (TX-62), visiteur créé depuis un préréglage sans
//! clavier puis annulé (CA-249 à CA-251).

#[path = "support/product.rs"]
mod product;
mod support;

use egui_winit::egui;
use pandora_app::creator_eval::with_context;
use pandora_app::creator_preview::{OrbitPreview, PreviewCentre};
use pandora_app::dispatch::CameraAction;
use pandora_app::preview_bridge::gm_of;
use pandora_app::product_camera::nav_targets;
use pandora_app::visitor_eval::evaluate_visitor_at;
use pandora_app::visitor_line::framed_rig;
use pandora_app::visitor_scene::{add_visitor_samples, remove_visitor_samples};
use pandora_content::creator::evaluate_visitor;
use pandora_coords::UniversePos;
use pandora_coords::glam::DVec3;
use pandora_data::visitors::FIRST_VISITOR_OBJECT_ID;
use pandora_i18n::{Catalog, Lang};
use pandora_model::{Fidelity, ObjectId};
use pandora_navigation::{CameraMode, CameraRig, NavInput};
use pandora_render::preview::curve::Lens;
use pandora_sim::hyperbola::{Arrival, arrival_state, read_arrival};
use pandora_ui::panels::event_form::when::WhenMode;
use pandora_ui::panels::inspector::{InspectorModel, rows};
use pandora_ui::{UiCommand, VisitorDraft, VisitorRefusal};
use pandora_world::{FrameState, World, spawn};
use product::{Product, until};
use serde_json::json;
use support::{Fixture, SUN, Scene, T0_TDB_S};

const OUMUAMUA: ObjectId = ObjectId(FIRST_VISITOR_OBJECT_ID);
const BORISOV: ObjectId = ObjectId(FIRST_VISITOR_OBJECT_ID + 1);
const ATLAS: ObjectId = ObjectId(FIRST_VISITOR_OBJECT_ID + 2);
const YEAR_S: f64 = 31_557_600.0;
const DAY_S: f64 = 86_400.0;

fn text(catalog: &Catalog, key: &str) -> String {
    catalog.tr(key, &[]).replace(['\u{2068}', '\u{2069}'], "")
}

fn passage(fx: &Fixture, id: ObjectId) -> f64 {
    let set = fx.data.visitors.as_ref().expect("visiteurs");
    set.get(id).expect("visiteur").passage_tdb_s
}

/// Tape `typed` dans le champ de recherche : clic sur le champ, puis le texte.
fn search(product: &mut Product<'_>, typed: &str) {
    product.frame();
    let area = product
        .ctx
        .memory(|m| m.area_rect(egui::Id::new("ui-search")))
        .expect("recherche");
    let at = area.min + egui::vec2(30.0, 16.0);
    let button = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    product.frame_with(vec![egui::Event::PointerMoved(at)]);
    product.frame_with(vec![button(true)]);
    product.frame_with(vec![button(false)]);
    product.frame_with(vec![egui::Event::Text(typed.to_owned())]);
    product.frame();
    assert_eq!(product.ui.search_text(), typed, "texte saisi");
}

const SIZE_1080P: [u32; 2] = [1920, 1080];

fn idle() -> NavInput {
    NavInput {
        drag_px: [0.0; 2],
        pan_px: [0.0; 2],
        scroll: 0.0,
        keys: Default::default(),
        click_px: None,
        viewport_px: SIZE_1080P,
        cancel: false,
    }
}

/// La caméra du produit après « Voir le passage » : en orbite autour du Soleil, qu'elle voit avec `id` hors de tout
/// panneau, la trajectoire face à elle et tracée par `id`.
fn assert_framed(product: &mut Product<'_>, id: ObjectId) {
    product.size = egui::vec2(1920.0, 1080.0);
    product.frame();
    product.frame();
    let t = product.host.present_tdb_s().0;
    let mut frame = FrameState {
        t_tdb_s: 0.0,
        objects: Vec::new(),
        test_mass_positions: Vec::new(),
        fidelity_by_region: Vec::new(),
    };
    assert!(product.host.latest_into(t, &mut frame), "image");
    let published = frame.objects.len();
    let added = add_visitor_samples(&mut frame, &product.host);
    assert!(added.contains(&id), "{added:?}");
    assert!(frame.objects.windows(2).all(|w| w[0].id < w[1].id), "triés");
    let (targets, invalid) = nav_targets(&frame, 1.0);
    assert!(invalid.is_empty(), "{invalid:?}");
    let start = CameraRig::new(pandora_coords::CameraView::looking_along(
        pandora_model::galactic::solar_system_origin(),
        DVec3::NEG_X,
        DVec3::Z,
        pandora_coords::DEFAULT_FOV_Y_RAD,
    ));
    let rig = framed_rig(&start, &product.host, &product.events.log, id, t);
    let rig = rig.update(&idle(), &targets, &[], 0.05).0;
    assert_eq!(rig.mode(), CameraMode::Orbit { target: SUN }, "orbite");
    remove_visitor_samples(&mut frame, &added);
    assert_eq!(frame.objects.len(), published, "image rendue telle quelle");

    let camera = rig.view();
    let lens = Lens::new(camera.orientation, camera.fov_y_rad, SIZE_1080P);
    let px = |at: UniversePos| {
        let seen = lens.to_view * UniversePos::delta_m(camera.position, at);
        assert!(seen.z < 0.0, "devant la caméra");
        let [x, y] = lens.to_px(seen);
        egui::pos2(x as f32, y as f32)
    };
    let at = |body: ObjectId| product.host.state_of(body, t).expect("état").0.position;
    let (sun, visitor) = (px(at(SUN)), px(at(id)));
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, product.size);
    let panels: Vec<egui::Rect> = product.ctx.memory(|m| {
        let layers = m.areas().visible_layer_ids();
        layers.iter().filter_map(|l| m.area_rect(l.id)).collect()
    });
    // La couche de fond couvre tout l'écran : elle ne cache rien.
    let panels: Vec<egui::Rect> = panels
        .into_iter()
        .filter(|p| !p.contains_rect(screen))
        .collect();
    assert!(panels.len() >= 4, "panneaux : {panels:?}");
    for (name, point) in [("Soleil", sun), ("visiteur", visitor)] {
        assert!(
            screen.shrink(20.0).contains(point),
            "{name} hors champ : {point:?}"
        );
        for panel in &panels {
            assert!(
                !panel.expand(8.0).contains(point),
                "{name} caché : {point:?} {panel:?}"
            );
        }
    }
    assert!(
        sun.distance(visitor) > 100.0,
        "séparés : {sun:?} {visitor:?}"
    );

    // La ligne : ouverte, centrée sur le Soleil, par le visiteur, et vue de face.
    let line = product.line.preview().expect("trajectoire tracée");
    assert!(!line.closed);
    assert_eq!(line.centre, PreviewCentre::Body(SUN));
    let centre = at(SUN);
    let shown: Vec<egui::Pos2> = line
        .points_from_centre_m
        .iter()
        .map(|p| centre.try_add(DVec3::from_array(*p)).expect("finie"))
        .filter(|p| (lens.to_view * UniversePos::delta_m(camera.position, *p)).z < 0.0)
        .map(px)
        .collect();
    let nearest = shown
        .iter()
        .map(|p| p.distance(visitor))
        .fold(f32::MAX, f32::min);
    assert!(
        nearest < 3.0,
        "la ligne passe par le visiteur : {nearest} px"
    );
    assert!(shown.iter().filter(|p| screen.contains(**p)).count() > 100);
    let forward = camera.orientation * DVec3::NEG_Z;
    for p in line.points_from_centre_m.iter().step_by(64) {
        let out = DVec3::from_array(*p).normalize().dot(forward).abs();
        assert!(out < 0.01, "plan de face : {out}");
    }
}

fn arrived(product: &mut Product<'_>, id: ObjectId) {
    let at = passage(product.fx, id);
    let flown = CameraAction::FrameVisitor(id);
    product.camera.clear();
    until("arrivée et suivi", || {
        product.frame();
        product.camera.contains(&flown)
    });
    let t = product.host.present_tdb_s().0;
    assert!((t - at).abs() <= DAY_S, "au jour du passage : {t} / {at}");
    assert_eq!(product.selected, Some(id));
}

#[test]
fn p4_search_borisov_read_the_sheet_and_view_the_flyby() {
    let fx = Fixture::load_with_visitors();
    let mut product = Product::paused(&fx);
    search(&mut product, "Borisov");
    product.click("2I/Borisov");
    assert_eq!(product.selected, Some(BORISOV));
    product.wait_for("JPL solution no. 54 of 2024-06-24");
    product.wait_for(&product.tr("ui-visitor-unbound"));
    product.wait_for(&product.tr("category-interstellar-visitor"));

    let view = product.tr("ui-visitor-view-flyby");
    product.click(&view);
    arrived(&mut product, BORISOV);
    assert_framed(&mut product, BORISOV);
    product.host.stop().expect("arrêt");
}

#[test]
fn ca248_each_real_visitor_is_found_and_reached() {
    let fx = Fixture::load_with_visitors();
    let mut product = Product::paused(&fx);
    for (typed, name, id) in [
        ("Oumuamua", "1I/‘Oumuamua", OUMUAMUA),
        ("atlas", "3I/ATLAS", ATLAS),
    ] {
        search(&mut product, typed);
        product.click(name);
        let view = product.tr("ui-visitor-view-flyby");
        product.click(&view);
        arrived(&mut product, id);
        assert_framed(&mut product, id);
    }
    product.host.stop().expect("arrêt");
}

#[test]
fn ca248_a_modified_game_asks_before_the_flyby_and_a_removed_visitor_is_not_called_absent() {
    let fx = Fixture::load_with_visitors();
    let mut product = Product::paused(&fx);
    // Partie modifiée : la Lune supprimée.
    product.route(vec![UiCommand::SubmitNow {
        kind: "remove-body".to_owned(),
        payload: json!({ "object": support::MOON.0 }),
    }]);
    until("Lune supprimée", || {
        product.host.objects().get(support::MOON).is_none()
    });
    search(&mut product, "Borisov");
    product.click("2I/Borisov");
    let view = product.tr("ui-visitor-view-flyby");
    let before = product.host.present_tdb_s().0;
    product.click(&view);
    let confirm = product.tr("ui-time-confirm-jump");
    product.wait_for(&confirm);
    assert_eq!(
        product.host.present_tdb_s().0,
        before,
        "rien avant l'accord"
    );
    assert!(
        !product
            .camera
            .iter()
            .any(|c| *c == CameraAction::FrameVisitor(BORISOV)
                && (product.host.present_tdb_s().0 - passage(&fx, BORISOV)).abs() <= DAY_S)
    );
    product.click(&confirm);
    arrived(&mut product, BORISOV);

    // Un visiteur supprimé n'est pas « absent d'une partie d'avant l'ajout » : introuvable comme tout corps supprimé.
    product.route(vec![UiCommand::SubmitNow {
        kind: "remove-body".to_owned(),
        payload: json!({ "object": BORISOV.0 }),
    }]);
    until("Borisov supprimé", || {
        product.host.objects().get(BORISOV).is_none()
    });
    product.selected = None;
    search(&mut product, "Borisov");
    product.wait_for(&product.tr("ui-search-no-result"));
    assert!(!product.shows(&product.tr("ui-visitor-absent")));
    product.host.stop().expect("arrêt");
}

#[test]
fn tx62_a_game_saved_before_visitors_still_finds_them_and_restarts_from_the_real_sky() {
    let fx = Fixture::load_with_visitors();
    let old = Fixture::load();
    let world: World = old.world(false);
    let host = spawn(world, fx.root.clone(), fx.data.clone()).expect("hôte");
    let mut product = Product::on(&fx, host);
    assert!(product.host.objects().get(BORISOV).is_none());
    search(&mut product, "Borisov");
    product.click("2I/Borisov");
    product.wait_for(&product.tr("ui-visitor-absent"));
    product.wait_for(&product.tr("ui-visitor-unbound"));
    let view = product.tr("ui-visitor-view-flyby");
    product.click(&view);
    arrived(&mut product, BORISOV);
    product.wait_for("JPL solution no. 54");
    assert!(!product.shows(&product.tr("ui-visitor-absent")));
    product.host.stop().expect("arrêt");
}

fn open_creator(product: &mut Product<'_>) {
    let events = product.tr("ui-events-button");
    product.click(&events);
    let create = product.tr("ui-visitor-create");
    product.click(&create);
}

fn created(product: &Product<'_>) -> Option<ObjectId> {
    let name = product.tr("ui-visitor-default-name");
    let objects = product.host.objects();
    objects.iter().find(|o| o.name == name).map(|o| o.id)
}

#[test]
fn ca251_a_visitor_is_created_from_a_preset_without_a_keyboard_then_cancelled() {
    let fx = Fixture::load_with_visitors();
    let mut product = Product::paused(&fx);
    let count = product.host.objects().iter().count();
    open_creator(&mut product);
    for name in [
        "Interstellar object · ‘Oumuamua",
        "Interstellar comet · Borisov",
        "Interstellar comet · 3I/ATLAS",
    ] {
        product.wait_for(name);
    }
    let preset = "Interstellar comet · Borisov";
    product.click(preset);
    // La phrase et le dessin suivent : 700 m, masse volumique supposée.
    product.wait_for("Body 700 m in diameter.");
    product.wait_for("(assumed)");
    product.wait_for("700 m");
    product.wait_for(&product.tr("ui-visitor-without-planets"));
    product.frame();
    product.frame();
    let draft = product.ui.visitor_draft().expect("saisie").clone();
    assert_eq!(draft.v_inf_m_per_s, 32_280.0);
    assert_eq!(draft.diameter_m, 700.0);
    assert_eq!(draft.density_kg_per_m3, 500.0);
    let view = product.host.view().expect("vue");
    let create = product.tr("ui-form-create");
    product.click(&create);
    until("visiteur créé", || {
        product.frame();
        created(&product).is_some()
    });
    let id = created(&product).expect("créé");

    // CA-249 : l'état posé est, bit pour bit, celui que l'aperçu évalue au même instant.
    until("journal", || {
        product.frame();
        !product.events.log.is_empty()
    });
    let envelope = product.events.log.iter().next().expect("événement").clone();
    assert_eq!(envelope.kind.0, "spawn-body");
    assert_eq!(envelope.payload["trajectory"]["frame"], "visitor");
    let t = envelope.epoch_tdb_s;
    let pose = with_context(&view, &fx.registries, t, |ctx| {
        evaluate_visitor(&envelope.payload_without_object(), ctx)
    })
    .expect("évaluation")
    .pose;
    let (state, _) = product.host.state_of(id, t).expect("état");
    for k in 0..3 {
        assert_eq!(
            state.local.position_m[k].to_bits(),
            pose.state.position_m[k].to_bits()
        );
        assert_eq!(
            state.local.velocity_m_per_s[k].to_bits(),
            pose.state.velocity_m_per_s[k].to_bits()
        );
    }

    // Fiche (TX-60, catégorie) et journal.
    product.selected = Some(id);
    product.frame();
    product.wait_for(&product.tr("ui-visitor-unbound"));
    product.wait_for(&product.tr("category-interstellar-visitor"));
    let events = product.tr("ui-events-button");
    product.click(&events);
    if !product.shows(&product.tr("ui-journal-cancel")) {
        let journal = product.tr("ui-events-tab-journal");
        product.click(&journal);
    }
    product.wait_for(&product.tr("ui-journal-creation-visitor"));
    let cancel = product.tr("ui-journal-cancel");
    product.click(&cancel);
    until("annulé", || {
        product.frame();
        product.host.objects().get(id).is_none()
    });
    assert_eq!(product.host.objects().iter().count(), count);
    product.host.stop().expect("arrêt");
}

/// `spawn-body` sans l'identifiant que le monde a attribué.
trait WithoutObject {
    fn payload_without_object(&self) -> serde_json::Value;
}

impl WithoutObject for pandora_events::EventEnvelope {
    fn payload_without_object(&self) -> serde_json::Value {
        let mut payload = self.payload.clone();
        payload.as_object_mut().expect("objet").remove("object");
        payload
    }
}

/// Le formulaire ouvert, champs écrits par `edit` ; les images jusqu'à la réponse du moteur.
fn typed(
    product: &mut Product<'_>,
    edit: impl FnOnce(&mut pandora_ui::panels::event_form::visitor::VisitorState),
) {
    use pandora_ui::panels::event_form::Form;
    match product.ui.event_form_mut().form_mut() {
        Some(Form::Visitor(state)) => edit(state),
        other => panic!("formulaire : {other:?}"),
    }
    for _ in 0..40 {
        product.frame();
    }
}

#[test]
fn ca249_ca250_refusals_and_expected_impact_leave_the_world_intact() {
    let fx = Fixture::load_with_visitors();
    let mut product = Product::paused(&fx);
    let count = product.host.objects().iter().count();
    open_creator(&mut product);
    let create = product.tr("ui-form-create");

    typed(&mut product, |s| s.v_inf = "0.5".to_owned());
    product.wait_for(&product.tr("event-visitor-too-slow"));
    product.click(&create);
    // Le champ corrigé, le refus de l'appui ne reste pas.
    typed(&mut product, |s| s.v_inf = "30".to_owned());
    assert!(!product.shows(&product.tr("event-visitor-too-slow")));
    // TX-61 : la distance minimale passe sous le rayon du Soleil.
    typed(&mut product, |s| s.periapsis = "0.001".to_owned());
    product.wait_for("Impact expected with Sun");
    // Position hors borne : un passage à une distance que la simulation ne porte pas.
    typed(&mut product, |s| {
        s.periapsis = "1".to_owned();
        s.v_inf = "20000".to_owned();
        s.passage = "12000-01-01 00:00:00".to_owned();
    });
    product.wait_for(&product.tr("ui-visitor-error-bounds"));
    product.click(&create);
    for _ in 0..30 {
        product.frame();
    }
    assert_eq!(product.host.objects().iter().count(), count);
    assert!(product.host.events().log.is_empty(), "rien au journal");
    product.host.stop().expect("arrêt");
}

/// La fiche d'un corps du monde `world`, en `lang`.
fn sheet(fx: &Fixture, world: &World, id: ObjectId, lang: Lang) -> InspectorModel {
    let mut scene = Scene::of_world(fx, world, Some(id));
    scene.events.log = world.event_log().clone();
    let catalog = Catalog::new(lang).expect("catalogue");
    rows(&scene.view(Some(id)), &catalog).expect("fiche")
}

fn lines(model: &InspectorModel) -> String {
    model
        .visitor
        .join("\n")
        .replace(['\u{2068}', '\u{2069}'], "")
}

fn submit(world: &mut World, kind: &str, payload: serde_json::Value) {
    let t = world.time_tdb_s();
    world
        .submit(pandora_events::EventKind(kind.to_owned()), t, payload)
        .expect("événement");
    world.advance_to(t + 60.0).expect("avance");
}

#[test]
fn ca247_the_sheet_says_the_solution_and_what_it_does_not_know_in_both_languages() {
    let fx = Fixture::load_with_visitors();
    // 2038 : plus de dix ans après le passage de 1I (2017), hors de son arc.
    let t = T0_TDB_S + 12.0 * YEAR_S;
    let mut world = fx.world_at(false, t);
    for lang in [Lang::En, Lang::Fr] {
        let c = Catalog::new(lang).expect("catalogue");
        let model = sheet(&fx, &world, OUMUAMUA, lang);
        let shown = lines(&model);
        assert_eq!(model.category, text(&c, "category-interstellar-visitor"));
        assert!(model.flyby.is_some());
        assert!(
            model.rows.iter().any(|r| r.value == "—"),
            "{:?}",
            model.rows
        );
        assert!(
            model
                .rows
                .iter()
                .all(|r| r.badge.is_empty() == (r.value == "—"))
        );
        let (number, unit) = match lang {
            Lang::En => ("JPL solution no. 16 of 2018-06-26", "2.79 × 10⁻⁷ au/d²"),
            Lang::Fr => (
                "Solution JPL n° 16 du 2018-06-26",
                "2,79 × 10\u{207b}⁷ au/j²",
            ),
        };
        assert!(shown.contains(number), "{shown}");
        assert!(shown.contains(unit), "{shown}");
        assert!(shown.contains("± 3"), "{shown}");
        for key in [
            "ui-visitor-debated",
            "ui-visitor-recomputed",
            "ui-visitor-unbound",
        ] {
            assert!(shown.contains(&text(&c, key)), "{key} : {shown}");
        }
        // 200 000 km/an sur 20 ans et plus, un chiffre significatif, arrondi vers le haut.
        let delta = if lang == Lang::En {
            "5,000,000 km"
        } else {
            "5\u{202f}000\u{202f}000 km"
        };
        assert!(shown.contains(delta), "TX-64 : {shown}");
        // Borisov n'est pas « débattu ».
        let other = lines(&sheet(&fx, &world, BORISOV, lang));
        assert!(!other.contains(&text(&c, "ui-visitor-debated")), "{other}");
    }
    // À dix ans du passage ou moins (2026, 1I : 8 ans), pas de δ.
    let early = lines(&sheet(&fx, &fx.world(false), OUMUAMUA, Lang::En));
    assert!(!early.contains("000 km"), "{early}");
    // Système modifié : TX-35 à la place de TX-64.
    submit(
        &mut world,
        "remove-body",
        json!({ "object": support::MOON.0 }),
    );
    for lang in [Lang::En, Lang::Fr] {
        let c = Catalog::new(lang).expect("catalogue");
        let shown = lines(&sheet(&fx, &world, OUMUAMUA, lang));
        assert!(
            shown.contains(&text(&c, "ui-precision-modified")),
            "{shown}"
        );
        assert!(!shown.contains("000 km"), "{shown}");
    }
    // Niveau analytique : TX-67, à toute date.
    let mut analytic = fx.world(false);
    submit(
        &mut analytic,
        "set-fidelity",
        json!({ "region": 0, "level": Fidelity::Analytic }),
    );
    for lang in [Lang::En, Lang::Fr] {
        let c = Catalog::new(lang).expect("catalogue");
        let shown = lines(&sheet(&fx, &analytic, ATLAS, lang));
        let tx67 = text(&c, "event-warning-fidelity-non-gravity");
        assert!(shown.contains(&tx67), "{shown}");
        assert!(!shown.contains("km"), "pas de δ : {shown}");
    }
}

#[test]
fn ca250_an_invented_visitor_says_unbound_and_what_the_analytic_level_omits() {
    let fx = Fixture::load_with_visitors();
    let mut world = fx.world(false);
    let t = world.time_tdb_s();
    submit(
        &mut world,
        "spawn-body",
        json!({ "object": 1_u64 << 32, "kind": "asteroid", "name": "Guest", "region": 0, "mass_kg": 1.0e10, "radius_m": 100.0,
            "trajectory": { "frame": "visitor", "center": { "body": SUN.0 }, "v_inf_m_per_s": 30_000.0,
                "source_longitude_rad": 0.0, "source_latitude_rad": 0.0, "periapsis_m": 1.5e11,
                "passage_tdb_s": t + YEAR_S, "side_rad": 0.0 } }),
    );
    let guest = world
        .objects()
        .iter()
        .find(|o| o.name == "Guest")
        .expect("créé")
        .id;
    submit(
        &mut world,
        "set-fidelity",
        json!({ "region": 0, "level": Fidelity::Analytic }),
    );
    for lang in [Lang::En, Lang::Fr] {
        let c = Catalog::new(lang).expect("catalogue");
        // `Scene::view` lit le journal de la scène : celui du monde.
        let mut scene = Scene::of_world(&fx, &world, Some(guest));
        scene.events.log = world.event_log().clone();
        let model = rows(&scene.view(Some(guest)), &c).expect("fiche");
        let shown = lines(&model);
        for key in ["ui-visitor-unbound", "event-visitor-not-modelled"] {
            assert!(shown.contains(&text(&c, key)), "{key} : {shown}");
        }
        assert_eq!(model.category, text(&c, "category-interstellar-visitor"));
        assert!(model.flyby.is_none(), "pas de passage réel à voir");
    }
}

/// TX-63 : le rapport d'impact d'un visiteur réel dit que sa masse n'est pas mesurée.
#[test]
fn tx63_the_impact_report_of_a_real_visitor_says_the_mass_is_not_measured() {
    use pandora_content::impact::report::{ImpactInputs, impact_report};
    use pandora_model::{PropertyKey, StateVector};
    use pandora_ui::panels::impact_report::model;

    let fx = Fixture::load_with_visitors();
    let world = fx.world(false);
    let moon = world.objects().get(support::MOON).expect("Lune").clone();
    let visitor = world.objects().get(BORISOV).expect("Borisov").clone();
    let property = |key: &str| moon.properties[&PropertyKey::new(key)].value_si;
    let at_rest = StateVector {
        position_m: [0.0; 3],
        velocity_m_per_s: [0.0; 3],
    };
    let report = impact_report(&ImpactInputs {
        survivor: &moon,
        absorbed: &visitor,
        survivor_state: at_rest,
        absorbed_state: StateVector {
            position_m: [property("radius"), 0.0, 0.0],
            velocity_m_per_s: [-30_000.0, 0.0, 0.0],
        },
        mu_survivor_m3_per_s2: Some(property("gm")),
        mu_absorbed_m3_per_s2: None,
        r_survivor_m: property("radius"),
        r_absorbed_m: 0.0,
        third_body_energy_j: 0.0,
        event: pandora_model::EventId(7),
    });
    let scene = Scene::of_world(&fx, &world, None);
    for lang in [Lang::En, Lang::Fr] {
        let c = Catalog::new(lang).expect("catalogue");
        let shown = format!(
            "{:?}",
            model(pandora_model::EventId(7), &report, &scene.view(None), &c)
        );
        assert!(
            shown.contains(&c.tr("impact-visitor-mass-unknown", &[])),
            "{shown}"
        );
    }
}

/// Une date proche du périhélie de Borisov, écrite comme un saut confirmé l'écrit.
const BORISOV_DAY: &str = "2019-12-08 12:00:00";

/// Partie modifiée (la Lune supprimée), fiche de Borisov, « Voir le passage » : l'avertissement D57 est à l'écran.
fn flyby_awaiting_confirmation(fx: &Fixture) -> Product<'_> {
    let mut product = Product::paused(fx);
    product.route(vec![UiCommand::SubmitNow {
        kind: "remove-body".to_owned(),
        payload: json!({ "object": support::MOON.0 }),
    }]);
    until("Lune supprimée", || {
        product.host.objects().get(support::MOON).is_none()
    });
    search(&mut product, "Borisov");
    product.click("2I/Borisov");
    product.click(&product.tr("ui-visitor-view-flyby"));
    product.wait_for(&product.tr("ui-time-confirm-jump"));
    product.camera.clear();
    product
}

/// La date du passage arrive sans que la demande l'ait obtenue : la caméra ne bouge pas.
fn passage_does_not_take_the_camera(mut product: Product<'_>) {
    product.route(vec![UiCommand::JumpUtcConfirmed(BORISOV_DAY.to_owned())]);
    let at = passage(product.fx, BORISOV);
    until("au jour du passage", || {
        product.frame();
        (product.host.present_tdb_s().0 - at).abs() <= DAY_S
            && product.host.objects().get(BORISOV).is_some()
    });
    for _ in 0..60 {
        product.frame();
    }
    assert!(
        !product
            .camera
            .contains(&CameraAction::FrameVisitor(BORISOV)),
        "{:?}",
        product.camera
    );
    product.host.stop().expect("arrêt");
}

#[test]
fn an_ignored_d57_warning_never_takes_the_camera() {
    let fx = Fixture::load_with_visitors();
    let product = flyby_awaiting_confirmation(&fx);
    passage_does_not_take_the_camera(product);
}

#[test]
fn a_time_action_abandons_the_unconfirmed_flyby() {
    let fx = Fixture::load_with_visitors();
    let mut product = flyby_awaiting_confirmation(&fx);
    product.click("1 h/s");
    passage_does_not_take_the_camera(product);
}

#[test]
fn another_selection_abandons_the_unconfirmed_flyby() {
    let fx = Fixture::load_with_visitors();
    let mut product = flyby_awaiting_confirmation(&fx);
    product.selected = Some(SUN);
    product.frame();
    passage_does_not_take_the_camera(product);
}

#[test]
fn with_at_date_the_preview_says_which_date_it_holds_for_and_evaluates_at_the_event_when_it_can() {
    let fx = Fixture::load_with_visitors();
    let mut product = Product::paused(&fx);
    open_creator(&mut product);
    let note = product.tr("ui-creator-instant-note");
    assert!(!product.shows(&note));
    typed(&mut product, |s| {
        s.when.mode = WhenMode::Date;
        s.when.text = "2026-12-31 00:00:00".to_owned();
    });
    // Système solaire en N-corps : le centre n'est pas connu un an plus tard.
    product.wait_for(&note);
    let draft = product.ui.visitor_draft().expect("saisie").clone();
    let event = draft.event_tdb_s.expect("date de l'événement");
    let view = product.host.view().expect("vue");
    let now = product.host.present_tdb_s().0;
    let (answer, _) = evaluate_visitor_at(&draft, &view, &fx.registries, now);
    assert!(answer.result.expect("admis").at_displayed_date);

    // Hors borne à la date affichée, et non à la date de l'événement (le passage même) : pas de refus à tort.
    let fast = VisitorDraft {
        v_inf_m_per_s: 2.0e7,
        passage_tdb_s: event + 300.0 * YEAR_S,
        event_tdb_s: Some(event + 300.0 * YEAR_S),
        ..draft.clone()
    };
    let here = VisitorDraft {
        event_tdb_s: None,
        ..fast.clone()
    };
    let (refused, _) = evaluate_visitor_at(&here, &view, &fx.registries, now);
    assert_eq!(refused.result, Err(VisitorRefusal::OutOfBounds));
    let (accepted, preview) = evaluate_visitor_at(&fast, &view, &fx.registries, now);
    assert!(accepted.result.expect("pas de refus").at_displayed_date);
    assert!(preview.is_none());

    // Au niveau analytique, le centre est connu à toute date : évaluation à la date de l'événement.
    product.route(vec![UiCommand::SubmitNow {
        kind: "set-fidelity".to_owned(),
        payload: json!({ "region": 0, "level": Fidelity::Analytic }),
    }]);
    until("analytique", || {
        product
            .host
            .regions()
            .iter()
            .any(|r| r.fidelity == Fidelity::Analytic)
    });
    let view = product.host.view().expect("vue");
    let (dated, preview) = evaluate_visitor_at(&draft, &view, &fx.registries, now);
    assert!(!dated.result.expect("admis").at_displayed_date);
    let displayed = VisitorDraft {
        event_tdb_s: None,
        ..draft
    };
    let (_, shown) = evaluate_visitor_at(&displayed, &view, &fx.registries, now);
    let at = |p: Option<OrbitPreview>| {
        let p = p.expect("aperçu");
        assert!(!p.closed, "un visiteur ne revient pas : ligne ouverte");
        p.body_from_centre_m
    };
    assert_ne!(
        at(preview),
        at(shown),
        "astre dessiné à la date de l'événement"
    );
    product.host.stop().expect("arrêt");
}

#[test]
fn the_line_follows_the_selection_and_leaves_the_creation_form_its_own() {
    let fx = Fixture::load_with_visitors();
    let mut product = Product::paused(&fx);
    assert!(product.line.preview().is_none(), "sans sélection, rien");
    product.selected = Some(SUN);
    product.frame();
    assert!(
        product.line.preview().is_none(),
        "le Soleil n'est pas un visiteur"
    );
    for id in [OUMUAMUA, BORISOV, ATLAS] {
        product.selected = Some(id);
        product.frame();
        let line = product.line.preview().expect("trajectoire");
        assert!(!line.closed);
        assert_eq!(line.body_radius_m, 0.0);
    }
    open_creator(&mut product);
    product.frame();
    assert!(
        product.line.preview().is_none(),
        "l'aperçu du formulaire a la place"
    );
    product.click(&product.tr("ui-form-cancel"));
    product.frame();
    assert!(product.line.preview().is_some());
    product.selected = None;
    product.frame();
    assert!(product.line.preview().is_none(), "désélectionné");

    // Un visiteur inventé a aussi sa ligne.
    open_creator(&mut product);
    let create = product.tr("ui-form-create");
    product.click(&create);
    until("visiteur créé", || {
        product.frame();
        created(&product).is_some()
    });
    product.selected = created(&product);
    until("journal et ligne", || {
        product.frame();
        product.line.preview().is_some()
    });
    product.host.stop().expect("arrêt");
}

/// Écart, au temps égal, entre l'hyperbole lue au passage et le moteur, à ± 6 mois ; comparé à la taille d'un pixel
/// au cadrage du passage (trois distances minimales, au moins 0,5 au, sur 540 px).
#[test]
fn the_line_read_at_the_passage_stays_within_a_pixel_of_the_engine_for_six_months() {
    const AU_M: f64 = 149_597_870_700.0;
    let fx = Fixture::load_with_visitors();
    for (name, id) in [("1I", OUMUAMUA), ("2I", BORISOV), ("3I", ATLAS)] {
        let at = passage(&fx, id);
        let month = YEAR_S / 12.0;
        let mut world = fx.world_at(false, at - 6.5 * month);
        let states: Vec<(f64, [f64; 3], [f64; 3])> = (-6..=6)
            .map(|k| {
                let t = at + f64::from(k) * month;
                world.advance_to(t).expect("avance");
                let state = world.state_at(id, t).expect("état");
                let rel = state.heliocentric.expect("héliocentrique");
                (t, rel.position_m, rel.velocity_m_per_s)
            })
            .collect();
        let gm = world
            .objects()
            .get(SUN)
            .and_then(gm_of)
            .expect("GM du Soleil");
        let (t0, r, v) = states[6];
        let (arrival, _) = read_arrival(gm, r, v).expect("non lié");
        let on_line = |since_s: f64| {
            let at = Arrival {
                since_periapsis_s: since_s,
                ..arrival
            };
            DVec3::from_array(arrival_state(gm, &at).expect("ligne").0)
        };
        let half_height = (3.0 * arrival.periapsis_m).max(0.5 * AU_M);
        // Temps égal, puis écart à la LIGNE (ce qui se voit), sur les points que le champ 16/9 contient.
        let (mut timed, mut cross, mut on_screen) = (0.0_f64, 0.0_f64, 0.0_f64);
        for (t, r, _) in &states {
            let engine = DVec3::from_array(*r);
            let since = arrival.since_periapsis_s + t - t0;
            timed = timed.max((on_line(since) - engine).length());
            let near = (-4000..=4000)
                .map(|k| {
                    let from = since + f64::from(k) * 500.0;
                    let (a, b) = (on_line(from), on_line(from + 500.0));
                    let along =
                        ((engine - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
                    (a + (b - a) * along - engine).length()
                })
                .fold(f64::MAX, f64::min);
            cross = cross.max(near);
            if engine.length() < half_height * 16.0 / 9.0 {
                on_screen = on_screen.max(near);
            }
        }
        let pixel = half_height / 540.0;
        println!(
            "{name} : q = {:.3} au ; à temps égal {:.2e} au ; à la ligne {:.2e} au ; à l'écran {:.2e} au ; pixel {:.2e} au",
            arrival.periapsis_m / AU_M,
            timed / AU_M,
            cross / AU_M,
            on_screen / AU_M,
            pixel / AU_M
        );
        assert!(on_screen < pixel, "{name} : {on_screen} m");
    }
}
