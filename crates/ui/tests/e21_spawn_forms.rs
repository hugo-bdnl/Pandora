//! Formulaires « Nouvel astéroïde », « Nouveau météore » et « Lancer un corps » alignés sur ceux du créateur : même
//! fenêtre, unités lisibles, charge utile par défaut identique au bit près, orbite par défaut, angles en degrés.

#[allow(dead_code)]
mod support;

use std::f64::consts::PI;

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use pandora_i18n::Lang;
use pandora_model::{ObjectId, keys};
use pandora_ui::creator::CreatorKind;
use pandora_ui::creator::units::{AU_M, KM_M};
use pandora_ui::panels::event_form::spawn::{self, SmallBody, SpawnState, TrajectoryChoice};
use pandora_ui::panels::event_form::{self, FormRequest, FormState, Reason, request_open};
use pandora_ui::{EventLimits, SpawnKindView, SpawnPreset, UiView};
use serde_json::{Value, json};
use support::{Scene, catalog};

const KINDS: [SpawnKindView; 4] = [
    SpawnKindView::Meteor,
    SpawnKindView::Asteroid,
    SpawnKindView::Planet,
    SpawnKindView::Star,
];

fn presets() -> Vec<SpawnPreset> {
    let ball = |radius_m: f64| 4.0 / 3.0 * PI * radius_m * radius_m * radius_m * 3_000.0;
    let preset = |kind, mass_kg, radius_m| SpawnPreset {
        kind,
        mass_kg,
        radius_m,
    };
    vec![
        preset(SpawnKindView::Meteor, ball(10.0), 10.0),
        preset(SpawnKindView::Asteroid, ball(1_000.0), 1_000.0),
        preset(SpawnKindView::Planet, 5.972_168e24, 6_371_008.4),
        preset(SpawnKindView::Star, 1.988_409_870_698_051e30, 6.957e8),
    ]
}

fn scene() -> Scene {
    let mut scene = Scene::reference();
    scene.events.presets = presets();
    scene.events.limits = EventLimits {
        mass_max_kg: 1.0e33,
        massive_mass_min_kg: 1.0,
        radius_max_m: 1.0e12,
        position_max_m: 1.0e15,
        speed_max_m_per_s: 29_979_245.8,
        massive_threshold_kg: 1.0e16,
        impact_parameter_max: 0.9,
        aim_span_max_s: 365.25 * 86_400.0,
        star_domain_solar: (0.179, 31.0),
        solar_mass_kg: 1.988_4e30,
        name_max_chars: 64,
    };
    scene
}

fn paused(scene: &Scene) -> UiView<'_> {
    let mut view = scene.view(None, None, true);
    view.paused = true;
    view
}

fn id_named(scene: &Scene, name: &str) -> ObjectId {
    scene
        .objects
        .iter()
        .find(|o| o.name == name)
        .expect("corps")
        .id
}

fn payload(state: &SpawnState, view: &UiView<'_>) -> Value {
    spawn::submission(state, view)
        .expect("charge utile")
        .payload
}

fn number(value: &Value) -> f64 {
    value.as_f64().expect("nombre")
}

fn window(scene: &Scene, request: FormRequest, lang: Lang) -> Harness<'_, FormState> {
    let catalog = catalog(lang);
    let mut asked = false;
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1536.0, 864.0))
        .build_ui_state(
            move |ui, form: &mut FormState| {
                let view = scene.view(None, None, true);
                if !asked {
                    request_open(ui.ctx(), request);
                    asked = true;
                }
                let ctx = ui.ctx().clone();
                let _ = event_form::show(&ctx, form, &view, &catalog);
            },
            FormState::default(),
        );
    harness.run();
    harness
}

// 1 : même place, même largeur, boutons au même endroit, dans l'écran.
#[test]
fn the_small_body_and_launch_windows_sit_where_the_planet_form_sits() {
    let scene = scene();
    let moon = id_named(&scene, "Moon");
    let buttons = |request, primary: &str| {
        let harness = window(&scene, request, Lang::En);
        let cancel = harness.get_by_label("Cancel").rect();
        let primary = harness.get_by_label(primary).rect();
        assert!(cancel.max.y <= 864.0 && cancel.max.x < 1536.0 * 0.35);
        (primary.min, cancel.min.y)
    };
    let planet = buttons(FormRequest::Create(CreatorKind::Planet), "Create");
    for (request, primary) in [
        (FormRequest::Spawn(SmallBody::Asteroid), "Create"),
        (FormRequest::Spawn(SmallBody::Meteor), "Create"),
        (FormRequest::Aim(moon), "Launch"),
    ] {
        let got = buttons(request, primary);
        assert!((got.0.x - planet.0.x).abs() < 0.5, "{got:?} {planet:?}");
        assert!((got.0.y - planet.0.y).abs() < 0.5, "{got:?} {planet:?}");
        assert!((got.1 - planet.1).abs() < 0.5, "{got:?} {planet:?}");
    }
}

// 2 : unités lisibles, nombres de la langue.
#[test]
fn defaults_are_shown_in_readable_units() {
    let scene = scene();
    let view = paused(&scene);
    let c = catalog(Lang::Fr);
    let asteroid = SpawnState::small(&view, None, SmallBody::Asteroid).with_default_name(&c);
    assert_eq!(asteroid.mass, "1,25664 × 10¹³");
    assert_eq!(asteroid.radius, "1");
    assert_eq!(spawn::model(&asteroid, &view, &c).radius_unit, "km");
    let meteor = SpawnState::small(&view, None, SmallBody::Meteor).with_default_name(&c);
    assert_eq!(meteor.radius, "10");
    assert_eq!(spawn::model(&meteor, &view, &c).radius_unit, "m");
    assert_eq!(meteor.speed, "20");
    assert_eq!(meteor.direction, ["0,3", "-0,5", "0,8"]);
    assert_eq!(meteor.impact_angle_deg, "45");
    assert_eq!(meteor.azimuth_deg, "57,3");
    assert_eq!(meteor.position, ["2,7", "0", "0"]);
}

// 2 : sans toucher aux champs, la charge utile est celle d'avant, au bit près.
#[test]
fn untouched_fields_send_the_exact_values_in_both_languages() {
    let scene = scene();
    let view = paused(&scene);
    let moon = id_named(&scene, "Moon");
    for lang in [Lang::En, Lang::Fr] {
        let c = catalog(lang);
        let mut state = SpawnState::aimed_at(&view, moon).with_default_name(&c);
        for preset in presets() {
            state.set_kind(&view, &c, preset.kind);
            let got = payload(&state, &view);
            let t = &got["trajectory"];
            let bits = [
                (&got["mass_kg"], preset.mass_kg),
                (&got["radius_m"], preset.radius_m),
                (&t["impact_speed_m_per_s"], 20_000.0),
                (&t["impact_parameter"], spawn::AIM_DEFAULT_IMPACT_PARAMETER),
                (&t["azimuth_rad"], spawn::AIM_DEFAULT_AZIMUTH_RAD),
            ];
            for (value, wanted) in bits {
                assert_eq!(
                    number(value).to_bits(),
                    wanted.to_bits(),
                    "{:?}",
                    preset.kind
                );
            }
            assert_eq!(t["arrival_direction"], json!([0.3, -0.5, 0.8]));
        }
    }
    assert_eq!(KINDS.len(), presets().len());
}

#[test]
fn a_typed_value_is_read_in_the_shown_unit() {
    let scene = scene();
    let view = paused(&scene);
    let mut state = SpawnState::small(&view, None, SmallBody::Asteroid);
    state.name = "N".to_owned();
    state.radius = "2,5".to_owned();
    state.position = ["1".to_owned(), "0".to_owned(), "0".to_owned()];
    state.velocity = ["0".to_owned(), "30".to_owned(), "0".to_owned()];
    let got = payload(&state, &view);
    assert_eq!(number(&got["radius_m"]), 2_500.0);
    assert_eq!(
        got["trajectory"]["state"]["position_m"],
        json!([AU_M, 0.0, 0.0])
    );
    assert_eq!(
        got["trajectory"]["state"]["velocity_m_per_s"],
        json!([0.0, 30_000.0, 0.0])
    );
}

#[test]
fn distances_from_a_moon_or_planet_are_typed_in_km() {
    let scene = scene();
    let view = paused(&scene);
    let c = catalog(Lang::En);
    let mut state = SpawnState::small(&view, None, SmallBody::Meteor).with_default_name(&c);
    state.set_trajectory(TrajectoryChoice::Relative);
    state.position = ["1".to_owned(), "0".to_owned(), "0".to_owned()];
    state.reference = Some(scene.earth());
    state.sync_distance_unit(&view);
    assert_eq!(spawn::model(&state, &view, &c).position_unit, "km");
    // La distance saisie garde sa valeur physique.
    let got = payload(&state, &view);
    let x = number(&got["trajectory"]["state"]["position_m"][0]);
    assert!((x / AU_M - 1.0).abs() < 1.0e-5, "{x}");
    state.position[0] = "400000".to_owned();
    let got = payload(&state, &view);
    assert_eq!(
        number(&got["trajectory"]["state"]["position_m"][0]),
        400_000.0 * KM_M
    );
}

// 4 : un astre créé sans rien toucher tourne autour du Soleil au lieu d'y tomber.
#[test]
fn the_default_free_state_is_a_near_circular_belt_orbit() {
    let scene = scene();
    let view = paused(&scene);
    let sun_id = id_named(&scene, "Sun");
    let sun = scene.states[&sun_id].local;
    let gm = scene.objects.get(sun_id).expect("Soleil").properties
        [&pandora_model::PropertyKey::new(keys::GM)]
        .value_si;
    for body in [SmallBody::Asteroid, SmallBody::Meteor] {
        let c = catalog(Lang::Fr);
        let state = SpawnState::small(&view, None, body).with_default_name(&c);
        assert_eq!(state.trajectory, TrajectoryChoice::Free);
        let got = payload(&state, &view);
        let vector = |key: &str, base: [f64; 3]| -> [f64; 3] {
            std::array::from_fn(|i| number(&got["trajectory"]["state"][key][i]) - base[i])
        };
        let r = vector("position_m", sun.position_m);
        let v = vector("velocity_m_per_s", sun.velocity_m_per_s);
        let norm = |a: [f64; 3]| a.iter().map(|x| x * x).sum::<f64>().sqrt();
        let (r_len, v_len) = (norm(r), norm(v));
        let radial: f64 = r.iter().zip(v).map(|(a, b)| a * b).sum();
        let e: [f64; 3] =
            std::array::from_fn(|i| ((v_len * v_len - gm / r_len) * r[i] - radial * v[i]) / gm);
        assert!(norm(e) < 0.02, "excentricité {}", norm(e));
        assert!((r_len / AU_M - 2.7).abs() < 0.02, "{}", r_len / AU_M);
    }
}

// 5 : angles en degrés, charge utile en SI.
#[test]
fn angles_are_typed_in_degrees() {
    let scene = scene();
    let view = paused(&scene);
    let moon = id_named(&scene, "Moon");
    let mut state = SpawnState::aimed_at(&view, moon);
    state.name = "Tir".to_owned();
    state.impact_angle_deg = "30".to_owned();
    state.azimuth_deg = "180".to_owned();
    let got = payload(&state, &view);
    assert!((number(&got["trajectory"]["impact_parameter"]) - 0.5).abs() < 1.0e-12);
    assert!((number(&got["trajectory"]["azimuth_rad"]) - PI).abs() < 1.0e-12);
    for (angle, ok) in [
        ("0", true),
        ("64,1", true),
        ("64.2", false),
        ("135", false),
        ("-1", false),
        ("x", false),
    ] {
        state.impact_angle_deg = angle.to_owned();
        assert_eq!(spawn::submission(&state, &view).is_ok(), ok, "{angle}");
    }
    state.impact_angle_deg = "70".to_owned();
    let refusal = spawn::submission(&state, &view).expect_err("angle");
    assert!(matches!(refusal.reason, Reason::ImpactParameter { .. }));
    let message = refusal.message(&catalog(Lang::Fr));
    assert!(message.contains("64,1°"), "{message}");
}
