//! E2.1, lot 3 : le créateur avec le VRAI hôte. L'interface (`pandora_ui::Ui`), l'évaluation sur son fil
//! (`CreatorHost`) et l'hôte de simulation sont branchés comme dans `ProductSource::run_ui`.
//!
//! | Test | Critère |
//! |---|---|
//! | `ca189_the_posed_state_equals_the_preview_bit_for_bit` | CA-189 |
//! | `ca189_opening_editing_and_cancelling_leaves_the_world_intact` | CA-189 |
//! | `ca174_a_refused_input_changes_nothing` | CA-174 (côté formulaire) |
//! | `ca187_188_creator_bodies_open_every_field_and_keep_their_marks_after_reload` | CA-187, CA-188 |
//! | `ca190_warnings_come_from_the_real_world` | CA-190 |
//! | `ca191_follow_earth_with_a_star_at_10_au` | CA-191 |

mod support;

use std::path::Path;
use std::time::{Duration, Instant};

use egui_winit::egui;

use pandora_app::creator_host::{CreatorHost, FrameInput};
use pandora_app::creator_preview::PreviewCentre;
use pandora_app::dispatch::{DispatchState, TimeContext, dispatch};
use pandora_app::preview_bridge::{preview_draw, preview_source};
use pandora_app::product_camera::nav_targets;
use pandora_app::product_events::EventsCache;
use pandora_app::product_file::scenario_config;
use pandora_coords::UniversePos;
use pandora_coords::glam::DVec3;
use pandora_i18n::{Catalog, Lang};
use pandora_model::{ObjectId, PropertyKey, Selection, StateVector};
use pandora_navigation::{CameraMode, CameraModeRequest, CameraRig, KeyState, NavInput};
use pandora_ui::creator::{CreatorKind, Linked};
use pandora_ui::panels::event_form::creator::model as creator_model;
use pandora_ui::panels::event_form::creator::{CreatorState, PlacementChoice};
use pandora_ui::panels::event_form::{Form, FormRequest, request_open};
use pandora_ui::panels::events::journal::{Entry, JournalIndex};
use pandora_ui::panels::inspector;
use pandora_ui::{Ui, UiCommand, UiView};
use pandora_world::{HostCommand, HostHandle, HostNotice};
use support::{EARTH, Fixture, SUN, Scene};

const TIMEOUT: Duration = Duration::from_secs(60);
const AU_M: f64 = 149_597_870_700.0;
const YEAR_S: f64 = 31_557_600.0;

/// Laisse le monde calculer en avance sur la date montrée, puis met en pause : un événement posé ensuite s'applique
/// sans reprendre le temps.
fn run_ahead_then_pause(host: &HostHandle) {
    host.send(HostCommand::Pause(false)).expect("reprise");
    until("le monde calcule en avance", || {
        !host.clock().is_paused() && host.time_tdb_s() > host.present_tdb_s().0 + 0.05
    });
    host.send(HostCommand::Pause(true)).expect("pause");
    until("pause", || host.clock().is_paused());
}

fn until(what: &str, mut condition: impl FnMut() -> bool) {
    let begun = Instant::now();
    while begun.elapsed() < TIMEOUT {
        if condition() {
            return;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    panic!("condition jamais atteinte : {what}");
}

/// Le produit sans fenêtre ni GPU.
struct Product<'a> {
    fx: &'a Fixture,
    host: HostHandle,
    ui: Ui,
    ctx: egui::Context,
    creator: CreatorHost,
    events: EventsCache,
    selected: Option<ObjectId>,
    notices: Vec<HostNotice>,
    /// Temps du fil de rendu passé dans le créateur, par image.
    render_cost: Vec<Duration>,
}

impl<'a> Product<'a> {
    fn paused(fx: &'a Fixture, with_test_masses: bool) -> Self {
        let host = fx.host(with_test_masses);
        // Comme le produit au démarrage : sans les clés de `i18n`, tout chargement de partie est refusé.
        host.set_scenario_config(scenario_config());
        run_ahead_then_pause(&host);
        let catalog = Catalog::new(Lang::En).expect("catalogue");
        Self {
            fx,
            host,
            ui: Ui::new(catalog),
            ctx: egui::Context::default(),
            creator: CreatorHost::new(std::sync::Arc::clone(&fx.registries)),
            events: fx.events_cache(),
            selected: None,
            notices: Vec::new(),
            render_cost: Vec::new(),
        }
    }

    fn scene(&self) -> Scene<'a> {
        let t = self.host.present_tdb_s().0;
        let mut scene = Scene::new(self.fx, self.host.objects(), self.host.regions(), t);
        scene.events = EventsCache::default();
        scene.events.log = self.events.log.clone();
        scene.events.statuses = self.events.statuses.clone();
        scene.events.limits = self.events.limits;
        scene.events.presets = self.events.presets.clone();
        scene.selected_state = self
            .selected
            .and_then(|id| self.host.state_of(id, t))
            .map(|(state, _)| state);
        scene.paused = self.host.clock().is_paused();
        scene
    }

    fn route(&mut self, commands: Vec<UiCommand>) {
        let time = TimeContext {
            present_tdb_s: self.host.present_tdb_s().0,
            earliest_tdb_s: self.host.earliest_tdb_s(),
        };
        for command in commands {
            let done = dispatch(&DispatchState::default(), command, Path::new("user"), &time);
            assert!(done.notices.is_empty(), "{:?}", done.notices);
            for order in done.host {
                self.host.send(order).expect("ordre");
            }
        }
    }

    /// Une image, comme `ProductSource::run_ui`.
    fn frame(&mut self) {
        let incoming = self.host.notices();
        self.events =
            std::mem::take(&mut self.events).refreshed(&self.host, &self.fx.data, &incoming);
        self.notices.extend(incoming);
        let scene = self.scene();
        let view = scene.view(self.selected);
        let input = FrameInput {
            view: self.host.view(),
            t_tdb_s: view.t_tdb_s,
            selected: self.selected.map(Selection::Object),
            log: &self.events.log,
            statuses: &self.events.statuses,
        };
        let begun = Instant::now();
        self.creator.before_ui(&mut self.ui, &input, None);
        let mut cost = begun.elapsed();
        let mut commands = Vec::new();
        let mut output = self.ctx.run_ui(egui::RawInput::default(), |ui| {
            commands = self.ui.frame(ui.ctx(), &view);
        });
        output.textures_delta.clear();
        let begun = Instant::now();
        self.creator.after_ui(&self.ui, &input);
        cost += begun.elapsed();
        self.render_cost.push(cost);
        self.route(commands);
        std::thread::sleep(Duration::from_millis(1));
    }

    fn open(&mut self, request: FormRequest) {
        request_open(&self.ctx, request);
        self.frame();
        self.frame();
    }

    fn form_set_orbit(&mut self, view: &UiView<'_>) {
        self.form().set_placement(view, PlacementChoice::Orbit);
    }

    fn form(&mut self) -> &mut CreatorState {
        match self.ui.event_form_mut().form_mut() {
            Some(Form::Creator(state)) => state,
            other => panic!("formulaire du créateur attendu : {other:?}"),
        }
    }

    fn is_open(&mut self) -> bool {
        self.ui.event_form_mut().form().is_some()
    }

    /// Des images jusqu'à la réponse à la saisie courante.
    fn settle(&mut self) {
        let begun = Instant::now();
        loop {
            self.frame();
            if self.form().draft().is_some() && self.form().current_assessment().is_some() {
                // Une image de plus : l'aperçu et le panneau lisent la même réponse.
                self.frame();
                if self.form().current_assessment().is_some() {
                    return;
                }
            }
            assert!(begun.elapsed() < TIMEOUT, "pas de réponse à la saisie");
        }
    }

    /// Valide comme le bouton, et attend que l'événement soit appliqué.
    fn submit(&mut self) {
        let events = self.host.events().log.len();
        let scene = self.scene();
        let view = scene.view(self.selected);
        let commands = self
            .ui
            .event_form_mut()
            .submit(&view)
            .unwrap_or_else(|e| panic!("refus : {e:?}"));
        drop(scene);
        self.route(commands);
        until("événement au journal", || {
            self.host.events().log.len() > events
        });
        until("événement appliqué", || {
            let view = self.host.events();
            view.log.iter().last().is_some_and(|e| {
                assert!(
                    !view.skipped.contains_key(&e.id),
                    "{:?}",
                    view.skipped.get(&e.id)
                );
                let key = pandora_events::EventKey {
                    epoch_tdb_s: e.epoch_tdb_s,
                    seq: e.seq,
                };
                view.applied.is_some_and(|applied| key <= applied)
            })
        });
        self.frame();
    }

    fn id_of(&self, name: &str) -> ObjectId {
        until("corps créé", || {
            self.host.objects().iter().any(|o| o.name == name)
        });
        self.host
            .objects()
            .iter()
            .find(|o| o.name == name)
            .map(|o| o.id)
            .expect("corps")
    }

    fn state_of(&self, id: ObjectId) -> StateVector {
        let t = self.host.present_tdb_s().0;
        let mut exact = None;
        until("état exact", || {
            exact = self.host.state_of(id, t).filter(|(_, exact)| *exact);
            exact.is_some()
        });
        exact.expect("état").0.local
    }

    /// Crée l'astre du formulaire ouvert, rempli par `fill`, nommé `name`.
    fn create(
        &mut self,
        kind: CreatorKind,
        name: &str,
        fill: impl FnOnce(&mut CreatorState),
    ) -> ObjectId {
        self.open(FormRequest::Create(kind));
        let state = self.form();
        state.name = name.to_owned();
        fill(state);
        self.settle();
        self.submit();
        self.id_of(name)
    }
}

fn bits(v: [f64; 3]) -> [u64; 3] {
    v.map(f64::to_bits)
}

fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn unlock(state: &mut CreatorState, linked: Linked, text: &str) {
    let input = state.linked.get_mut(&linked).expect("valeur liée");
    input.unlocked = true;
    text.clone_into(&mut input.text);
}

#[test]
fn ca189_the_posed_state_equals_the_preview_bit_for_bit() {
    let fx = Fixture::load();
    let mut product = Product::paused(&fx, false);
    // Orbite autour du Soleil, inclinée et excentrique.
    product.open(FormRequest::Create(CreatorKind::Planet));
    let state = product.form();
    state.name = "Beta".to_owned();
    state.centre = Some(SUN);
    state.orbit.semi_major = "1,7".to_owned();
    state.orbit.eccentricity = "0,3".to_owned();
    state.orbit.inclination = "25".to_owned();
    state.orbit.anomaly = "110".to_owned();
    product.settle();
    let first = product.creator.preview().expect("aperçu").clone();
    assert_eq!(first.centre, PreviewCentre::Body(SUN));
    assert!(first.points_from_centre_m.len() > 256, "ligne lisse");
    assert_eq!(
        first.points_from_centre_m.first(),
        first.points_from_centre_m.last(),
        "ligne fermée"
    );
    // Chaque saisie valide met l'aperçu à jour.
    product.form().orbit.semi_major = "1,9".to_owned();
    product.settle();
    let preview = product.creator.preview().expect("aperçu").clone();
    assert!(preview.revision > first.revision);
    assert_ne!(preview.body_from_centre_m, first.body_from_centre_m);
    let sun = product.state_of(SUN);
    product.submit();
    let beta = product.id_of("Beta");
    let posed = product.state_of(beta);
    assert_eq!(
        bits(add(sun.position_m, preview.body_from_centre_m)),
        bits(posed.position_m),
        "état posé = état de l'aperçu"
    );
    assert!(product.creator.preview().is_none(), "formulaire fermé");
    let radius = product.host.objects().get(beta).expect("objet").properties
        [&PropertyKey::new("radius")]
        .value_si;
    assert_eq!(preview.body_radius_m.to_bits(), radius.to_bits());

    // Position et vitesse : sans ligne, le corps de référence pour centre (l'aperçu le suit).
    product.open(FormRequest::Create(CreatorKind::Planet));
    let state = product.form();
    state.name = "Gamma".to_owned();
    state.placement = PlacementChoice::State;
    state.reference = Some(SUN);
    state.position = ["2,5".into(), "0,4".into(), "0,1".into()];
    state.velocity = ["0".into(), "19".into(), "0".into()];
    product.settle();
    let preview = product.creator.preview().expect("aperçu").clone();
    assert_eq!(preview.centre, PreviewCentre::Body(SUN));
    assert!(preview.points_from_centre_m.is_empty());
    let sun = product.state_of(SUN);
    product.submit();
    let gamma = product.id_of("Gamma");
    assert_eq!(
        bits(add(sun.position_m, preview.body_from_centre_m)),
        bits(product.state_of(gamma).position_m)
    );
}

#[test]
fn ca189_opening_editing_and_cancelling_leaves_the_world_intact() {
    let fx = Fixture::load();
    let mut product = Product::paused(&fx, false);
    let hash = product.host.state_hash();
    let count = product.host.objects().iter().count();
    product.open(FormRequest::Create(CreatorKind::Star));
    product.settle();
    product.form().mass = "3".to_owned();
    product.settle();
    assert!(product.creator.preview().is_some());
    let commands = product.ui.event_form_mut().close();
    assert!(
        commands.iter().all(|c| matches!(c, UiCommand::Pause(_))),
        "{commands:?}"
    );
    product.frame();
    assert!(product.creator.preview().is_none());
    assert_eq!(product.host.events().log.len(), 0);
    assert_eq!(product.host.objects().iter().count(), count);
    assert_eq!(product.host.state_hash(), hash);
}

#[test]
fn ca174_a_refused_input_changes_nothing() {
    let fx = Fixture::load();
    let mut product = Product::paused(&fx, false);
    let hash = product.host.state_hash();
    type Fill = fn(&mut CreatorState);
    let cases: [(CreatorKind, &str, Fill); 14] = [
        (CreatorKind::Planet, "Mass: x", |s| s.mass = "x".into()),
        (CreatorKind::Planet, "Mass: 0", |s| s.mass = "0".into()),
        (CreatorKind::Star, "Mass: -1", |s| s.mass = "-1".into()),
        (CreatorKind::Planet, "Radius: -2", |s| {
            unlock(s, Linked::Radius, "-2")
        }),
        (CreatorKind::Star, "Temperature: 0", |s| {
            unlock(s, Linked::Temperature, "0");
        }),
        (CreatorKind::Planet, "Bond albedo: 2", |s| {
            unlock(s, Linked::Albedo, "2")
        }),
        (CreatorKind::Planet, "Ice: -5", |s| s.ice = "-5".into()),
        (CreatorKind::Planet, "Gas: 60", |s| {
            s.ice = "60".into();
            s.gas = "60".into();
        }),
        (CreatorKind::Planet, "Eccentricity: 1", |s| {
            s.orbit.eccentricity = "1".into();
        }),
        (CreatorKind::Planet, "Rotation period: 0.0001", |s| {
            unlock(s, Linked::Rotation, "0.0001");
        }),
        (CreatorKind::Planet, "Axial tilt: 181", |s| {
            unlock(s, Linked::Obliquity, "181");
        }),
        (CreatorKind::Planet, "Semi-major axis: 7000", |s| {
            s.orbit.semi_major = "7000".into();
        }),
        (CreatorKind::Planet, "Semi-major axis: -1", |s| {
            s.orbit.semi_major = "-1".into();
        }),
        (CreatorKind::Planet, "Orbit inclination: 200", |s| {
            s.orbit.inclination = "200".into();
        }),
    ];
    for (kind, expected, fill) in cases {
        product.open(FormRequest::Create(kind));
        fill(product.form());
        let catalog = Catalog::new(Lang::En).expect("catalogue");
        let begun = Instant::now();
        let message = loop {
            product.frame();
            let scene = product.scene();
            let view = scene.view(None);
            let shown = pandora_ui::panels::event_form::creator::model::model(
                product_form(&mut product.ui),
                &view,
                &catalog,
            )
            .refusal;
            if let Some(message) = shown {
                break message;
            }
            assert!(begun.elapsed() < TIMEOUT, "{expected} : pas de refus");
        };
        let (field, value) = expected.split_once(": ").expect("cas");
        assert!(
            message.starts_with(&format!("{field}: {value} rejected. Expected: ")),
            "{expected} : {message}"
        );
        let scene = product.scene();
        let view = scene.view(None);
        assert!(
            product.ui.event_form_mut().submit(&view).is_err(),
            "{expected}"
        );
        drop(scene);
        assert!(product.is_open());
        let _ = product.ui.event_form_mut().close();
    }
    assert_eq!(product.host.events().log.len(), 0);
    assert_eq!(product.host.state_hash(), hash);
}

fn product_form(ui: &mut Ui) -> &CreatorState {
    match ui.event_form_mut().form() {
        Some(Form::Creator(state)) => state,
        other => panic!("formulaire du créateur attendu : {other:?}"),
    }
}

/// Le panneau de `id` tel que le produit le montre.
fn panel(product: &mut Product<'_>, id: ObjectId, lang: Lang) -> Vec<String> {
    product.selected = Some(id);
    let begun = Instant::now();
    loop {
        product.frame();
        let body = product.ui.event_form_mut().feed().body.clone();
        let ready = body.as_ref().is_some_and(|b| {
            b.object == id
                && (b.equilibrium_temperature_k.is_some()
                    || !product.host.objects().get(id).is_some_and(|o| {
                        o.properties.contains_key(&PropertyKey::new("bond_albedo"))
                    }))
        });
        if ready {
            let scene = product.scene();
            let view: UiView<'_> = scene.view(Some(id));
            let catalog = Catalog::new(lang).expect("catalogue").with_lang(lang);
            let model = inspector::rows_with(&view, &catalog, body.as_ref()).expect("panneau");
            let mut out = model.notes;
            for r in model.rows {
                out.extend([r.label, r.value, r.badge, r.detail]);
                out.extend(r.marks);
                out.extend(r.quiet);
            }
            return out;
        }
        assert!(begun.elapsed() < TIMEOUT, "panneau sans données");
    }
}

fn has(texts: &[String], wanted: &str) -> bool {
    texts.iter().any(|t| t == wanted)
}

const TX01: &str = "off-model — Value set by you, off-model";
const TX20: &str = "set by you";

#[test]
fn ca187_188_creator_bodies_open_every_field_and_keep_their_marks_after_reload() {
    let fx = Fixture::load();
    let mut product = Product::paused(&fx, false);
    let star = product.create(CreatorKind::Star, "Alpha", |s| {
        unlock(s, Linked::Temperature, "7000");
    });
    let planet = product.create(CreatorKind::Planet, "Beta", |s| {
        unlock(s, Linked::Radius, "2");
        unlock(s, Linked::Albedo, "0,4");
        s.orbit.semi_major = "3".into();
        s.ice = "50".into();
    });

    // CA-187 : un corps réel n'a que les quatre paramètres d'EF-16 ; un astre créé, tout.
    let _ = panel(&mut product, EARTH, Lang::En);
    product.open(FormRequest::Modify(EARTH));
    assert!(matches!(
        product.ui.event_form_mut().form(),
        Some(Form::Modify(_))
    ));
    let _ = product.ui.event_form_mut().close();

    let shown = panel(&mut product, planet, Lang::En);
    assert!(has(&shown, TX01) && has(&shown, TX20), "{shown:?}");
    assert!(has(&shown, "off-model"), "badge");
    let star_panel = panel(&mut product, star, Lang::En);
    assert!(
        has(&star_panel, TX01) && !has(&star_panel, TX20),
        "{star_panel:?}"
    );
    assert!(has(
        &star_panel,
        "Computed from an off-model value: temperature"
    ));
    // La température d'équilibre de la planète lit cette étoile hors modèle (TX-03).
    let shown = panel(&mut product, planet, Lang::En);
    assert!(
        has(
            &shown,
            "Computed from an off-model value: temperature of Alpha"
        ),
        "{shown:?}"
    );

    // Enregistrement puis rechargement : mêmes marques.
    let path =
        std::env::temp_dir().join(format!("pandora-e21-3-{}.pandora-save", std::process::id()));
    let _ = std::fs::remove_file(&path);
    product
        .host
        .send(HostCommand::SaveGame {
            path: path.clone(),
            view: None,
        })
        .expect("enregistrer");
    until("partie enregistrée", || {
        product.frame();
        product
            .notices
            .iter()
            .any(|n| matches!(n, HostNotice::GameSaved(_)))
    });
    let before = panel(&mut product, planet, Lang::En);
    product.selected = None;
    product
        .host
        .send(HostCommand::LoadGame(path.clone()))
        .expect("charger");
    until("partie chargée", || {
        product.frame();
        product
            .notices
            .iter()
            .any(|n| matches!(n, HostNotice::GameLoaded(_)))
    });
    let _ = std::fs::remove_file(&path);
    // Partie chargée en pause, sans reprise : la modification suivante s'applique tout de suite.
    let after = panel(&mut product, planet, Lang::En);
    for mark in [TX01, TX20] {
        assert_eq!(
            before.iter().filter(|t| *t == mark).count(),
            after.iter().filter(|t| *t == mark).count(),
            "{mark}"
        );
    }

    // Modification : tous les champs, prérempli ; reverrouiller retire la marque.
    product.open(FormRequest::Modify(planet));
    let state = product.form();
    assert_eq!(state.modify, Some(planet));
    assert_eq!(state.linked.len(), 4);
    assert!(state.linked[&Linked::Radius].unlocked && state.linked[&Linked::Albedo].unlocked);
    assert!(!state.linked[&Linked::Obliquity].unlocked);
    assert_eq!((state.ice.as_str(), state.mass.as_str()), ("50", "1"));
    for linked in [Linked::Radius, Linked::Albedo] {
        state.linked.get_mut(&linked).expect("liée").unlocked = false;
    }
    unlock(state, Linked::Obliquity, "30");
    product.settle();
    product.submit();
    let shown = panel(&mut product, planet, Lang::En);
    assert!(!has(&shown, TX01), "{shown:?}");
    assert_eq!(
        shown.iter().filter(|t| *t == TX20).count(),
        1,
        "inclinaison seule"
    );

    // L'orbite par ses éléments : préremplie avec l'orbite actuelle autour du centre déclaré.
    product.open(FormRequest::Modify(planet));
    let scene = product.scene();
    let view = scene.view(Some(planet));
    match product.ui.event_form_mut().form_mut() {
        Some(Form::Creator(state)) => state.set_placement(&view, PlacementChoice::Orbit),
        other => panic!("{other:?}"),
    }
    drop(scene);
    let begun = Instant::now();
    while product.form().orbit.semi_major == "1" {
        product.frame();
        assert!(begun.elapsed() < TIMEOUT, "orbite actuelle jamais reçue");
    }
    let a: f64 = product.form().orbit.semi_major.parse().expect("nombre");
    assert!((a - 3.0).abs() < 0.01, "a = {a} au");

    // Étoile : masse envoyée en `gm` seul.
    let _ = product.ui.event_form_mut().close();
    let _ = panel(&mut product, star, Lang::En);
    product.open(FormRequest::Modify(star));
    product.form().mass = "1,5".into();
    product.settle();
    let payload = product.form().draft().expect("saisie").payload.clone();
    let keys: Vec<_> = payload["properties"]
        .as_array()
        .expect("grandeurs")
        .iter()
        .map(|p| p["key"].as_str().unwrap_or_default().to_owned())
        .collect();
    assert_eq!(keys, ["gm"]);
    product.submit();
    let gm = product.host.objects().get(star).expect("étoile").properties[&PropertyKey::new("gm")]
        .value_si;
    assert_eq!(gm.to_bits(), (1.5 * 1.327_124_4e20_f64).to_bits());
}

#[test]
fn ca190_warnings_come_from_the_real_world() {
    let fx = Fixture::load();
    let mut product = Product::paused(&fx, false);
    let catalog = Catalog::new(Lang::En).expect("catalogue");
    let texts = |product: &mut Product<'_>| {
        product.settle();
        let scene = product.scene();
        let view = scene.view(None);
        let m = pandora_ui::panels::event_form::creator::model::model(
            product_form(&mut product.ui),
            &view,
            &catalog,
        );
        (m.warnings, m.computed)
    };
    // Une étoile à 2 au : la Terre est citée (CA-178 (a)), et la validation reste possible.
    product.open(FormRequest::Create(CreatorKind::Star));
    product.form().orbit.semi_major = "2".into();
    let (warnings, computed) = texts(&mut product);
    assert!(
        warnings
            .iter()
            .any(|w| w.starts_with("Orbit probably unstable: ") && w.contains("Earth")),
        "{warnings:?}"
    );
    assert!(
        computed.iter().any(|c| c.value.contains(" W (")),
        "{computed:?}"
    );
    let _ = product.ui.event_form_mut().close();
    // Une lune de la Terre : ralentissement annoncé, distances en km.
    product.open(FormRequest::Create(CreatorKind::Planet));
    let state = product.form();
    state.mass = "0,0001".into();
    state.centre = Some(EARTH);
    product.frame();
    assert_eq!(product.form().distance_unit().0, "km");
    assert_eq!(product.form().orbit.semi_major, "400000");
    let (warnings, computed) = texts(&mut product);
    assert!(
        warnings
            .iter()
            .any(|w| w.starts_with("Slower simulation: about ")),
        "{warnings:?}"
    );
    let t = computed
        .iter()
        .find(|c| c.value.starts_with("Equilibrium temperature"))
        .expect("température d'équilibre");
    assert_eq!(t.badge, "Derived");
    assert!(!t.value.contains('—'), "{}", t.value);
    let _ = product.ui.event_form_mut().close();
    // Un astre massif contre Jupiter : son système de lunes sera dissous.
    let jupiter = product
        .host
        .objects()
        .iter()
        .find(|o| o.name == "Jupiter")
        .expect("Jupiter")
        .id;
    product.open(FormRequest::Create(CreatorKind::Planet));
    let state = product.form();
    state.mass = "300".into();
    state.placement = PlacementChoice::State;
    state.reference = Some(jupiter);
    product.frame();
    let state = product.form();
    state.position = ["15000000".into(), "0".into(), "0".into()];
    state.velocity = ["0".into(), "0".into(), "0".into()];
    let (warnings, _) = texts(&mut product);
    assert!(
        warnings
            .iter()
            .any(|w| w.starts_with("The moon system of Jupiter")),
        "{warnings:?}"
    );
}

#[test]
fn ca191_follow_earth_with_a_star_at_10_au() {
    let fx = Fixture::load();
    let mut product = Product::paused(&fx, false);
    let star = product.create(CreatorKind::Star, "Alpha", |s| {
        s.orbit.semi_major = "10".into();
    });
    let event = product
        .host
        .events()
        .log
        .iter()
        .last()
        .cloned()
        .expect("événement");
    // 1 an/s, caméra qui suit la Terre.
    let host = &product.host;
    let mut frame = fx.frame_of(&fx.world(false), support::T0_TDB_S);
    host.send(HostCommand::SetWarp(YEAR_S)).expect("vitesse");
    host.send(HostCommand::Pause(false)).expect("reprise");
    let mut rig = CameraRig::new(initial_view(&fx));
    // Deux demandes à la suite se remplaceraient : le vol d'abord, le suivi une fois arrivé.
    rig = rig.fly_to(EARTH);
    let mut distances = Vec::new();
    let mut following_since: Option<Instant> = None;
    let mut last = Instant::now();
    let begun = Instant::now();
    // Au moins 12 s de suivi, et plus si la machine chargée n'a pas encore donné assez d'images.
    while following_since.is_none_or(|since| since.elapsed() < Duration::from_secs(12))
        || distances.len() <= 60
    {
        assert!(begun.elapsed() < TIMEOUT, "suivi de la Terre non atteint");
        let (t, clamped) = host.present_tdb_s();
        host.request_frame(t, clamped);
        std::thread::sleep(Duration::from_millis(16));
        if !host.latest_into(t, &mut frame) {
            continue;
        }
        let (targets, _) = nav_targets(&frame, 1.0);
        let dt = last.elapsed().as_secs_f64();
        last = Instant::now();
        let (next, out) = rig.update(&neutral_input(), &targets, &[], dt);
        rig = next;
        if out.arrived == Some(EARTH) {
            rig = rig.with_mode(CameraModeRequest::Follow);
            following_since = Some(Instant::now());
            continue;
        }
        if following_since.is_some() {
            assert_eq!(rig.mode(), CameraMode::Follow { target: EARTH });
            let earth = targets.iter().find(|o| o.id == EARTH).expect("Terre");
            distances.push(UniversePos::delta_m(earth.position, rig.view().position).length());
        }
    }
    assert!(distances.len() > 60, "{} images suivies", distances.len());
    let first = distances[0];
    let worst = distances
        .iter()
        .map(|d| (d / first - 1.0).abs())
        .fold(0.0, f64::max);
    eprintln!(
        "CA-191 : {} images, distance caméra-Terre {first:.0} m, écart maximal {:.4} %",
        distances.len(),
        100.0 * worst
    );
    assert!(worst <= 0.01, "écart {worst}");

    host.send(HostCommand::Pause(true)).expect("pause");
    until("pause", || host.clock().is_paused());
    let t = host.present_tdb_s().0;
    until("monde à la date présentée ou après", || {
        host.time_tdb_s() >= t
    });
    // Distance au Soleil du panneau, égale à celle calculée depuis l'état.
    let (earth, sun) = (product.state_of(EARTH), product.state_of(SUN));
    let d = (0..3)
        .map(|i| earth.position_m[i] - sun.position_m[i])
        .map(|d| d * d)
        .sum::<f64>()
        .sqrt();
    let shown = panel(&mut product, EARTH, Lang::En);
    let au = pandora_ui::format::format_value(d, pandora_ui::format::DisplayUnit::Au, Lang::En);
    assert!(has(&shown, &au), "{au} absent de {shown:?}");
    assert!((d / AU_M - 1.0).abs() < 0.05, "{d}");
    assert!(product.host.objects().get(star).is_some());

    // Même événement, sans caméra : même état au même instant.
    let hash = product.host.state_hash();
    let t = product.host.time_tdb_s();
    let mut world = fx.world(false);
    let mut payload = event.payload.clone();
    payload.as_object_mut().expect("objet").remove("object");
    world
        .submit(event.kind.clone(), event.epoch_tdb_s, payload)
        .expect("saisie");
    world.advance_to(t).expect("avance");
    assert_eq!(world.state_hash(), hash, "aucun recentrage");
}

fn neutral_input() -> NavInput {
    NavInput {
        drag_px: [0.0; 2],
        pan_px: [0.0; 2],
        scroll: 0.0,
        keys: KeyState::default(),
        click_px: None,
        viewport_px: [1920, 1080],
        cancel: false,
    }
}

fn initial_view(fx: &Fixture) -> pandora_coords::CameraView {
    let frame = fx.frame_of(&fx.world(false), support::T0_TDB_S);
    pandora_app::product_camera::initial_rig(&frame, 1.0)
        .expect("vue de départ")
        .view()
}

/// Coût mesuré, à lancer en `--release` : évaluation (fil à part) et part du fil de rendu, avec l'échantillon de
/// masses-tests.
#[test]
fn creator_cost_measure() {
    let fx = Fixture::load();
    let mut product = Product::paused(&fx, true);
    product.open(FormRequest::Create(CreatorKind::Planet));
    product.settle();
    let mut latencies = Vec::new();
    product.render_cost.clear();
    for k in 0..20 {
        product.form().orbit.semi_major = format!("{}", 2.0 + f64::from(k) / 100.0);
        let begun = Instant::now();
        product.settle();
        latencies.push(begun.elapsed());
    }
    // Panneau, sur le fil de rendu : un astre créé parmi 10⁴ objets, deux étoiles dans la région.
    let _ = product.ui.event_form_mut().close();
    let _ = panel(&mut product, EARTH, Lang::En);
    let body = product.ui.event_form_mut().feed().body.clone();
    let scene = product.scene();
    let shown = scene.view(Some(EARTH));
    let catalog = Catalog::new(Lang::En).expect("catalogue");
    let mut panels: Vec<_> = (0..200)
        .map(|_| {
            let begun = Instant::now();
            let model = inspector::rows_with(&shown, &catalog, body.as_ref()).expect("panneau");
            let spent = begun.elapsed();
            assert!(!model.rows.is_empty());
            spent
        })
        .collect();
    panels.sort();
    eprintln!(
        "panneau : modèle médiane {:?}, 99e {:?}, max {:?}",
        panels[panels.len() / 2],
        panels[panels.len() * 99 / 100],
        panels[panels.len() - 1]
    );
    drop(scene);
    product.open(FormRequest::Create(CreatorKind::Planet));
    product.settle();
    let view = product.host.view().expect("vue");
    let draft = product.form().draft().expect("saisie").clone();
    let t = product.host.present_tdb_s().0;
    let mut durations: Vec<_> = (0..50)
        .map(|_| {
            let begun = Instant::now();
            let out = pandora_app::creator_eval::with_context(&view, &fx.registries, t, |ctx| {
                pandora_app::creator_eval::evaluate_draft(&draft, ctx)
            });
            assert!(out.0.result.is_ok());
            begun.elapsed()
        })
        .collect();
    durations.sort();
    latencies.sort();
    let mut render = product.render_cost.clone();
    render.sort();
    eprintln!(
        "créateur ({} objets) : évaluation médiane {:?}, max {:?} ; fil de rendu médiane {:?}, 99e {:?}, max {:?} ; \
         saisie vers réponse (images de ~1 ms) médiane {:?}",
        product.host.objects().iter().count(),
        durations[durations.len() / 2],
        durations[durations.len() - 1],
        render[render.len() / 2],
        render[render.len() * 99 / 100],
        render[render.len() - 1],
        latencies[latencies.len() / 2],
    );
}

#[test]
fn the_units_of_the_form_equal_the_core_constants() {
    use pandora_sim::constants as core;
    use pandora_ui::creator::units;
    let pairs = [
        (units::EARTH_MASS_KG, core::EARTH_MASS_KG),
        (units::EARTH_RADIUS_M, core::EARTH_RADIUS_M),
        (units::GM_SUN_M3_PER_S2, core::GM_SUN_NOMINAL_M3_PER_S2),
        (units::AU_M, core::AU_M),
        (units::DAY_S, core::DAY_S),
        (units::YEAR_S, core::JULIAN_YEAR_S),
    ];
    for (ui, expected) in pairs {
        assert_eq!(ui.to_bits(), expected.to_bits(), "{ui} contre {expected}");
    }
}

/// Lignes TX-07 et noms cités, tels que le formulaire les affiche.
fn unstable_lines(product: &mut Product<'_>) -> Vec<String> {
    product.settle();
    let scene = product.scene();
    let view = scene.view(None);
    let catalog = Catalog::new(Lang::En).expect("catalogue");
    let m = pandora_ui::panels::event_form::creator::model::model(
        product_form(&mut product.ui),
        &view,
        &catalog,
    );
    m.warnings
        .into_iter()
        .filter(|w| w.starts_with("Orbit probably unstable"))
        .collect()
}

#[test]
fn m4_v2_warnings_name_the_typed_body_and_only_what_the_input_causes() {
    let fx = Fixture::load();
    let mut product = Product::paused(&fx, false);
    product.open(FormRequest::Create(CreatorKind::Planet));
    product.form().name = "Vulcan".into();
    product.settle();
    let lines = unstable_lines(&mut product);
    assert!(
        lines
            .iter()
            .any(|l| l.contains("Earth") && l.contains("Vulcan")),
        "{lines:?}"
    );
    assert!(lines.iter().all(|l| !l.contains('#')), "{lines:?}");
    let _ = product.ui.event_form_mut().close();

    // Une planète instable déjà créée ne revient pas quand on saisit un astre qui n'y est pour rien.
    product.create(CreatorKind::Planet, "First", |s| {
        s.orbit.semi_major = "2,5".into();
        s.orbit.eccentricity = "0,4".into();
    });
    product.open(FormRequest::Create(CreatorKind::Star));
    product.form().name = "Far".into();
    product.settle();
    let lines = unstable_lines(&mut product);
    assert!(
        lines
            .iter()
            .all(|l| !l.contains("First") || l.contains("Far")),
        "{lines:?}"
    );
    // P4 : l'étoile trop proche cite toujours la Terre.
    product.form().orbit.semi_major = "2".into();
    product.settle();
    let lines = unstable_lines(&mut product);
    assert!(
        lines
            .iter()
            .any(|l| l.contains("Earth") && l.contains("Far")),
        "{lines:?}"
    );
}

#[test]
fn m2_a_new_centre_keeps_the_body_where_it_is() {
    let fx = Fixture::load();
    let mut product = Product::paused(&fx, false);
    let moon = product.create(CreatorKind::Planet, "Selene", |s| {
        s.mass = "0,0001".into();
        s.centre = Some(EARTH);
        s.orbit.semi_major = "400000".into();
    });
    let before = product.state_of(moon);
    let _ = panel(&mut product, moon, Lang::En);
    product.open(FormRequest::Modify(moon));
    let scene = product.scene();
    let view = scene.view(Some(moon));
    product.form_set_orbit(&view);
    drop(scene);
    product.settle();
    product.form().centre = Some(SUN);
    product.settle();
    product.settle();
    let payload = product.form().draft().expect("saisie").payload.clone();
    assert_eq!(payload["orbit"]["center"]["body"], SUN.0, "{payload}");
    let a = payload["orbit"]["elements"]["semi_major_axis_m"]
        .as_f64()
        .expect("demi-grand axe");
    assert!((a / AU_M - 1.0).abs() < 0.1, "{a}");
    product.submit();
    let after = product.state_of(moon);
    let moved = (0..3)
        .map(|i| (after.position_m[i] - before.position_m[i]).abs())
        .fold(0.0, f64::max);
    assert!(moved < 1.0e-6 * AU_M, "{moved} m");
}

#[test]
fn minor2_an_unbound_body_has_no_current_orbit() {
    let fx = Fixture::load();
    let mut product = Product::paused(&fx, false);
    let id = product.create(CreatorKind::Planet, "Runaway", |s| {
        s.placement = PlacementChoice::State;
        s.reference = Some(SUN);
        s.position = ["3".into(), "0".into(), "0".into()];
        s.velocity = ["0".into(), "100".into(), "0".into()];
    });
    let _ = panel(&mut product, id, Lang::En);
    product.open(FormRequest::Modify(id));
    product.form().centre = Some(SUN);
    let scene = product.scene();
    let view = scene.view(Some(id));
    product.form_set_orbit(&view);
    drop(scene);
    product.settle();
    product.settle();
    assert_eq!(product.form().orbit.semi_major, "");
    let payload = product.form().draft().expect("saisie").payload.clone();
    assert!(payload.get("orbit").is_none(), "{payload}");
}

#[test]
fn minor3_two_stars_are_read_by_the_host() {
    let fx = Fixture::load();
    let mut product = Product::paused(&fx, false);
    let lit = |p: &mut Product<'_>| {
        panel(p, EARTH, Lang::En)
            .iter()
            .any(|t| t.contains("eclipses of the other star"))
    };
    assert!(!lit(&mut product));
    product.create(CreatorKind::Star, "Second", |_| {});
    let begun = Instant::now();
    while !lit(&mut product) {
        assert!(begun.elapsed() < TIMEOUT, "TX-11 jamais affiché");
    }
}

#[test]
fn minor4_a_dead_computation_is_reported_to_the_form() {
    let fx = Fixture::load();
    let mut product = Product::paused(&fx, false);
    product.creator = CreatorHost::without_worker();
    product.open(FormRequest::Create(CreatorKind::Planet));
    assert!(product.ui.event_form_mut().feed().evaluator_lost);
}

/// Couleurs de la comparaison (lot 3b) : corps noir pour une étoile et pour le Soleil, teinte d'ADR-0032 pour une
/// planète.
#[test]
fn e21_3b_the_host_gives_the_colours_of_the_comparison() {
    let fx = Fixture::load();
    let mut product = Product::paused(&fx, false);
    let black_body = |t: f64| {
        let rgb = pandora_render::stars::color::blackbody_srgb_linear(t);
        let max = rgb[0].max(rgb[1]).max(rgb[2]);
        rgb.map(|c| (c / max) as f32)
    };
    for kind in [CreatorKind::Star, CreatorKind::Planet] {
        product.open(FormRequest::Create(kind));
        product.settle();
        let view = product.host.view().expect("vue");
        let draft = product.form().draft().expect("saisie").clone();
        let t = product.host.present_tdb_s().0;
        let (answer, _) =
            pandora_app::creator_eval::with_context(&view, &fx.registries, t, |ctx| {
                pandora_app::creator_eval::evaluate_draft(&draft, ctx)
            });
        let got = answer.result.expect("évaluation");
        let colour = got.colour_linear_srgb.expect("couleur");
        if kind == CreatorKind::Star {
            let temperature = got
                .value(Linked::Temperature)
                .expect("température")
                .value_si;
            assert_eq!(colour, black_body(temperature));
            assert_eq!(got.reference_colour_linear_srgb, Some(black_body(5_772.0)));
        } else {
            let albedo = got.value(Linked::Albedo).expect("albédo").value_si;
            let tint = pandora_render::Tint {
                class: pandora_render::TintClass::Rock,
                bond_albedo: albedo as f32,
            };
            assert_eq!(colour, tint.reflectance());
            assert_eq!(got.reference_colour_linear_srgb, None);
        }
    }
}

fn length(v: [f64; 3]) -> f64 {
    v.iter().map(|x| x * x).sum::<f64>().sqrt()
}

/// Crée une étoile de 1 M☉ dans un système isolé, sans toucher à la distance ni à la direction ; rend ce que les champs
/// proposaient.
fn create_system(product: &mut Product<'_>, name: &str) -> (ObjectId, String, String) {
    product.open(FormRequest::Create(CreatorKind::Star));
    let scene = product.scene();
    let view = scene.view(product.selected);
    product
        .form()
        .set_placement(&view, PlacementChoice::Isolated);
    drop(scene);
    product.form().name = name.to_owned();
    product.settle();
    assert!(product.creator.preview().is_none(), "aucun aperçu d'orbite");
    let texts = &product.form().isolated;
    let proposed = (texts.distance.clone(), texts.longitude.clone());
    product.submit();
    (product.id_of(name), proposed.0, proposed.1)
}

#[test]
fn lot5b_an_isolated_star_then_a_planet_at_1_au_from_the_form() {
    let fx = Fixture::load();
    let mut product = Product::paused(&fx, false);
    let (alpha, distance, longitude) = create_system(&mut product, "Alpha");
    assert_eq!((distance.as_str(), longitude.as_str()), ("50000", "0"));
    assert_eq!(product.host.regions().len(), 2);
    let region = product.host.regions()[1].clone();
    assert_eq!(region.primary, Some(alpha));

    // « Aller à l'astre » du journal mène à l'étoile.
    let scene = product.scene();
    let view = scene.view(None);
    let catalog = Catalog::new(Lang::Fr).expect("catalogue");
    let journal = JournalIndex::default().refreshed(&view, &catalog);
    assert!(matches!(journal.entries(), [Entry::Single(row)] if row.goto == Some(alpha)));
    drop(scene);

    // Planète : l'étoile sélectionnée est le centre proposé, à 1 au.
    product.selected = Some(alpha);
    product.open(FormRequest::Create(CreatorKind::Planet));
    assert_eq!(product.form().centre, Some(alpha));
    product.form().name = "Beta".to_owned();
    product.settle();
    product.submit();
    let beta = product.id_of("Beta");
    assert_eq!(
        product.host.objects().get(beta).expect("objet").region,
        region.id
    );
    let relative = |product: &Product<'_>| {
        let (star, planet) = (product.state_of(alpha), product.state_of(beta));
        length(std::array::from_fn(|k| {
            planet.position_m[k] - star.position_m[k]
        }))
    };
    assert!((relative(&product) / AU_M - 1.0).abs() < 1e-6);
    // Elle reste en orbite : après 30 jours, toujours à 1 au de son étoile (GM de 1 M☉).
    let start = product.host.present_tdb_s().0;
    let before = product.state_of(beta).position_m;
    product
        .host
        .send(HostCommand::SetWarp(10.0 * 86_400.0))
        .expect("vitesse");
    product
        .host
        .send(HostCommand::Pause(false))
        .expect("reprise");
    until("30 jours", || {
        product.host.present_tdb_s().0 - start > 30.0 * 86_400.0
    });
    product.host.send(HostCommand::Pause(true)).expect("pause");
    until("pause", || product.host.clock().is_paused());
    let after = product.state_of(beta).position_m;
    let moved = length(std::array::from_fn(|k| after[k] - before[k]));
    assert!(moved > 0.4 * AU_M, "{moved}");
    let radius = relative(&product) / AU_M;
    assert!((radius - 1.0).abs() < 1e-3, "{radius}");

    // La fiche : la distance à l'étoile, et elle seule.
    product.selected = Some(beta);
    let scene = product.scene();
    let view = scene.view(Some(beta));
    let model = inspector::rows(&view, &catalog).expect("fiche");
    let value = |key: &str| {
        let label = catalog.tr(key, &[]);
        model
            .rows
            .iter()
            .find(|r| r.label == label)
            .and_then(|r| r.value_si)
    };
    let distance = value("ui-row-distance-star").expect("distance à l'étoile");
    assert!((distance / AU_M - 1.0).abs() < 1e-3);
    assert_eq!(value("ui-row-distance-sun"), None);
}

#[test]
fn lot5b_the_second_system_is_proposed_elsewhere_and_a_conflict_is_said_in_the_form() {
    let fx = Fixture::load();
    let mut product = Product::paused(&fx, false);
    create_system(&mut product, "Alpha");
    let (_, _, longitude) = create_system(&mut product, "Gamma");
    assert_eq!(longitude, "90");
    assert_eq!(product.host.regions().len(), 3);

    // La direction du premier système : refus dit avant l'envoi.
    product.open(FormRequest::Create(CreatorKind::Star));
    let scene = product.scene();
    let view = scene.view(None);
    product
        .form()
        .set_placement(&view, PlacementChoice::Isolated);
    drop(scene);
    product.settle();
    assert_eq!(product.form().isolated.longitude, "180");
    product.form().isolated.longitude = "0".to_owned();
    product.settle();
    let message = refusal_message(&mut product);
    assert!(
        message.contains("another") || message.contains("other"),
        "{message}"
    );

    // Distance sous le minimum : refus en au.
    product.form().isolated.longitude = "180".to_owned();
    product.form().isolated.distance = "1000".to_owned();
    product.settle();
    let message = refusal_message(&mut product);
    assert!(
        message.contains("1000") && message.contains("au"),
        "{message}"
    );

    // Masse trop grande : 90 000 au imposés, TX-13, et le système se crée.
    product.form().isolated.distance = String::new();
    product.form().mass = "100".to_owned();
    product.settle();
    assert_eq!(product.form().isolated.distance, "90000");
}

/// Le refus affiché par le formulaire, sans les marques d'isolation de Fluent.
fn refusal_message(product: &mut Product<'_>) -> String {
    let scene = product.scene();
    let view = scene.view(None);
    let catalog = Catalog::new(Lang::En).expect("catalogue");
    let state = product.form();
    creator_model::model(state, &view, &catalog)
        .refusal
        .expect("refus")
        .replace(['\u{2068}', '\u{2069}'], "")
}

/// L'aperçu d'un placement par position et vitesse, sans corps de référence, est dessiné à l'endroit où l'astre naît :
/// l'origine de sa région, et non celle de l'univers.
#[test]
fn lot5b_the_preview_of_a_state_placement_is_drawn_where_the_body_is_posed() {
    let fx = Fixture::load();
    let mut product = Product::paused(&fx, false);
    let (alpha, _, _) = create_system(&mut product, "Alpha");
    for (name, centre) in [("Solaire", SUN), ("Lointaine", alpha)] {
        product.open(FormRequest::Create(CreatorKind::Planet));
        let state = product.form();
        state.name = name.to_owned();
        state.placement = PlacementChoice::State;
        state.centre = Some(centre);
        state.reference = None;
        state.position = ["2,5".into(), "0,4".into(), "0,1".into()];
        state.velocity = ["0".into(), "19".into(), "0".into()];
        product.settle();
        let preview = product.creator.preview().expect("aperçu").clone();
        let source = preview_source(&preview, Some(&product.host));
        let draw = preview_draw(&source, &[]).expect("tracé");
        let drawn = draw
            .centre
            .try_add(DVec3::from_array(draw.body_from_centre_m))
            .expect("position");
        product.submit();
        let id = product.id_of(name);
        let t = product.host.present_tdb_s().0;
        product.state_of(id);
        let posed = product.host.state_of(id, t).expect("état").0.position;
        let gap = UniversePos::delta_m(drawn, posed).length();
        assert!(gap < 1.0, "{name} : {gap} m");
    }
}

/// Les avertissements que le formulaire montre pour la saisie courante.
fn shown_warnings(product: &mut Product<'_>) -> Vec<String> {
    let scene = product.scene();
    let view = scene.view(product.selected);
    let catalog = Catalog::new(Lang::En).expect("catalogue");
    creator_model::model(product.form(), &view, &catalog).warnings
}

#[test]
fn lot5b_tx13_is_said_before_an_addition_or_a_change_crosses_the_threshold() {
    let fx = Fixture::load();
    let mut product = Product::paused(&fx, false);
    let tx13 = Catalog::new(Lang::En)
        .expect("catalogue")
        .tr("ui-creator-tx13", &[]);
    let (alpha, _, _) = create_system(&mut product, "Alpha");
    product.selected = Some(alpha);

    // Une planète ne porte pas le système au-delà de 12 M☉ ; une étoile de 20 M☉, si.
    product.open(FormRequest::Create(CreatorKind::Planet));
    product.settle();
    assert!(!shown_warnings(&mut product).contains(&tx13));
    product.open(FormRequest::Create(CreatorKind::Star));
    product.form().mass = "20".to_owned();
    product.form().orbit.semi_major = "100".to_owned();
    product.settle();
    assert!(shown_warnings(&mut product).contains(&tx13));

    // La même limite franchie par une modification.
    product.frame();
    product.open(FormRequest::Modify(alpha));
    product.form().mass = "20".to_owned();
    product.settle();
    assert!(shown_warnings(&mut product).contains(&tx13));
}

/// Lot 5c : ce que devient un rapport après un chargement et un retour arrière (les rapports ne sont pas enregistrés).
#[test]
fn lot5c_reports_are_not_reissued_by_a_load_and_are_by_a_replay() {
    let fx = Fixture::load();
    let mut product = Product::paused(&fx, false);
    product.create(CreatorKind::Planet, "Beta", |state| {
        state.orbit.semi_major = "1,7".to_owned();
    });
    let reports = |product: &Product<'_>, from: usize| {
        product.notices[from..]
            .iter()
            .filter(|n| matches!(n, HostNotice::Report(..)))
            .count()
    };
    assert_eq!(reports(&product, 0), 1);
    let dir = std::env::temp_dir().join(format!("pandora-5c-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dossier");
    let path = dir.join("partie.pandora-save.json");
    let seen = |product: &mut Product<'_>, what: &str, wanted: fn(&HostNotice) -> bool| {
        let from = product.notices.len();
        until(what, || {
            product.frame();
            product.notices[from..].iter().any(wanted)
        });
    };
    let save = HostCommand::SaveGame {
        path: path.clone(),
        view: None,
    };
    product.host.send(save).expect("ordre");
    seen(&mut product, "enregistrée", |n| {
        matches!(n, HostNotice::GameSaved(_))
    });
    let from = product.notices.len();
    let load = HostCommand::LoadGame(path.clone());
    product.host.send(load).expect("ordre");
    seen(&mut product, "chargée", |n| {
        matches!(n, HostNotice::GameLoaded(_))
    });
    for _ in 0..50 {
        product.frame();
    }
    assert_eq!(reports(&product, from), 0, "chargement : rien de réémis");
    assert_eq!(product.host.events().log.len(), 1, "l'événement reste");
    std::fs::remove_dir_all(&dir).ok();

    // Partie neuve : un retour avant l'événement puis le rejeu le réémet.
    let mut product = Product::paused(&fx, false);
    let t0 = product.host.earliest_tdb_s();
    product.create(CreatorKind::Planet, "Gamma", |_| {});
    let from = product.notices.len();
    product.host.send(HostCommand::Rewind(t0)).expect("ordre");
    product
        .host
        .send(HostCommand::Pause(false))
        .expect("reprise");
    until("rejeu", || {
        product.frame();
        reports(&product, from) > 0
    });
}
