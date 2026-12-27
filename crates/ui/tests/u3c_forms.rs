//! Lot U3c : formulaires d'événement (plan U3 § 2.4, tests c1 à c14). Les critères se testent sur les fonctions pures
//! (`model`, `submission`, `commands`) ; c14 passe par le vrai `Ui::frame` (`egui_kittest`).

mod kit;
#[allow(dead_code)]
mod support;

use std::f64::consts::PI;

use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use pandora_i18n::keys::ui;
use pandora_i18n::{Arg, Lang};
use pandora_model::{CategoryId, Fidelity, ObjectId, StateVector};
use pandora_ui::creator::units::{AU_M, KM_M};
use pandora_ui::panels::event_form::modify::{
    self, FrameChoice, LawChoice, ModifyField, ModifyState,
};
use pandora_ui::panels::event_form::spawn::{self, BodyClass, SpawnState, TrajectoryChoice};
use pandora_ui::panels::event_form::when::{NowPolicy, PauseInfo, Timing, WhenMode, now_commands};
use pandora_ui::panels::event_form::{
    Field, Form, FormRequest, FormState, Reason, fidelity, kinds, parse_number, remove,
};
use pandora_ui::{DateInput, EventLimits, SpawnKindView, SpawnPreset, UiCommand, UiView};
use serde_json::{Value, json};
use support::{Scene, catalog};

const DAY_S: f64 = 86_400.0;
const C_M_PER_S: f64 = 299_792_458.0;
const MASS_FLOOR: f64 = 1.0;

/// Limites égales aux bornes documentées de `content::bounds` (test d2 d'U3d : égalité avec le vrai contenu).
fn limits() -> EventLimits {
    EventLimits {
        mass_max_kg: 1.0e33,
        massive_mass_min_kg: MASS_FLOOR,
        radius_max_m: 1.0e12,
        position_max_m: 1.0e15,
        speed_max_m_per_s: 0.1 * C_M_PER_S,
        massive_threshold_kg: 1.0e16,
        impact_parameter_max: 0.9,
        aim_span_max_s: 365.25 * DAY_S,
        star_domain_solar: (0.179, 31.0),
        solar_mass_kg: 1.988_4e30,
        name_max_chars: 64,
    }
}

/// Valeurs documentées du plan § 2.4 : R = 10 m et 1 km à 3 000 kg/m3 ; planète et étoile de substitution.
fn presets() -> Vec<SpawnPreset> {
    let ball = |radius_m: f64| 4.0 / 3.0 * PI * radius_m * radius_m * radius_m * 3_000.0;
    vec![
        SpawnPreset {
            kind: SpawnKindView::Meteor,
            mass_kg: ball(10.0),
            radius_m: 10.0,
        },
        SpawnPreset {
            kind: SpawnKindView::Asteroid,
            mass_kg: ball(1_000.0),
            radius_m: 1_000.0,
        },
        SpawnPreset {
            kind: SpawnKindView::Planet,
            mass_kg: 5.972e24,
            radius_m: 6.371e6,
        },
        SpawnPreset {
            kind: SpawnKindView::Star,
            mass_kg: 1.988_4e30,
            radius_m: 6.957e8,
        },
    ]
}

/// Dates factices : un nombre de secondes TDB, ou un refus choisi par le texte.
fn fake_date(text: &str) -> DateInput {
    match text {
        "bad" => DateInput::Format,
        "range" => DateInput::OutOfRange {
            min: "1976".to_owned(),
            max: "2076".to_owned(),
        },
        "ghost" => DateInput::Invalid,
        other => other
            .parse::<f64>()
            .map_or(DateInput::Format, DateInput::Tdb),
    }
}

fn scene() -> Scene {
    let mut scene = Scene::reference();
    scene.events.limits = limits();
    scene.events.presets = presets();
    scene
}

fn view(scene: &Scene, selected: Option<ObjectId>, exact: bool) -> UiView<'_> {
    let mut view = scene.view(
        selected,
        selected.and_then(|id| scene.states.get(&id)),
        exact,
    );
    view.tdb_of_text = fake_date;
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

/// Ajoute une masse-test « Rock » (copie de la Terre, catégorie `test_mass`).
fn with_test_mass(mut scene: Scene) -> (Scene, ObjectId) {
    let mut rock = scene.objects.get(scene.earth()).expect("Terre").clone();
    rock.id = ObjectId(1 << 32);
    rock.category = CategoryId::new("test_mass");
    rock.name = "Rock".to_owned();
    let id = rock.id;
    scene.objects = scene
        .objects
        .with_objects([rock], &scene.categories)
        .expect("masse-test");
    (scene, id)
}

fn modify_earth(scene: &Scene, exact: bool) -> (ModifyState, ObjectId) {
    let earth = scene.earth();
    let view = view(scene, Some(earth), exact);
    (ModifyState::new(&view, earth).expect("formulaire"), earth)
}

fn close(text: &str, wanted: f64) -> bool {
    parse_number(text).is_some_and(|v| (v - wanted).abs() <= 1.0e-9 * wanted.abs())
}

fn payload_of(
    result: Result<
        pandora_ui::panels::event_form::when::Submission,
        pandora_ui::panels::event_form::FormRefusal,
    >,
) -> Value {
    result.expect("charge utile").payload
}

// ---------------------------------------------------------------------------------------------------------------
// c1
// ---------------------------------------------------------------------------------------------------------------

#[test]
fn ef16_modify_form_offers_exactly_mass_radius_position_velocity() {
    let scene = scene();
    let (state, _) = modify_earth(&scene, true);
    let c = catalog(Lang::En);
    let model = modify::model(&state, &view(&scene, Some(scene.earth()), true), &c);
    let ids: Vec<ModifyField> = model.fields.iter().map(|f| f.id).collect();
    assert_eq!(
        ids,
        vec![
            ModifyField::Mass,
            ModifyField::Radius,
            ModifyField::Position,
            ModifyField::Velocity
        ]
    );
    let units: Vec<&str> = model.fields.iter().map(|f| f.unit).collect();
    assert_eq!(units, vec!["kg", "km", "au", "km/s"]);
    let components: Vec<usize> = model.fields.iter().map(|f| f.components).collect();
    assert_eq!(components, vec![1, 1, 3, 3]);
    assert_eq!(model.fields[0].label, c.tr(ui::FORM_MASS, &[]));
    assert_eq!(model.fields[3].label, c.tr(ui::FORM_VELOCITY, &[]));
    assert_eq!(kinds::MODIFY_BODY, "modify-body");
    assert_eq!(kinds::SPAWN_BODY, "spawn-body");
    assert_eq!(kinds::REMOVE_BODY, "remove-body");
    assert_eq!(kinds::SET_FIDELITY, "set-fidelity");
}

// ---------------------------------------------------------------------------------------------------------------
// c2
// ---------------------------------------------------------------------------------------------------------------

#[test]
fn ef16_invalid_values_are_refused_with_a_message() {
    let scene = scene();
    let earth = scene.earth();
    let v = view(&scene, Some(earth), true);
    type Edit = fn(&mut ModifyState);
    let cases: [(&str, Edit, &str, Reason); 8] = [
        (
            "masse 0",
            |s| s.mass = "0".to_owned(),
            ui::FORM_MASS,
            Reason::MassNotPositive,
        ),
        (
            "masse -1",
            |s| s.mass = "-1".to_owned(),
            ui::FORM_MASS,
            Reason::MassNotPositive,
        ),
        (
            "masse abc",
            |s| s.mass = "abc".to_owned(),
            ui::FORM_MASS,
            Reason::NotANumber,
        ),
        (
            "masse vide",
            |s| s.mass = String::new(),
            ui::FORM_MASS,
            Reason::NotANumber,
        ),
        (
            "masse NaN",
            |s| s.mass = "NaN".to_owned(),
            ui::FORM_MASS,
            Reason::NotANumber,
        ),
        (
            "rayon 0",
            |s| s.radius = "0".to_owned(),
            ui::FORM_RADIUS,
            Reason::RadiusNotPositive,
        ),
        (
            "position abc",
            |s| s.position[1] = "abc".to_owned(),
            ui::FORM_POSITION,
            Reason::NotANumber,
        ),
        (
            "masse 2e33",
            |s| s.mass = "2e33".to_owned(),
            ui::FORM_MASS,
            Reason::MassMax { max: 1.0e33 },
        ),
    ];
    for (name, edit, label_key, reason) in cases {
        let mut state = ModifyState::new(&v, earth).expect("formulaire");
        edit(&mut state);
        let refusal = modify::commands(&state, &v, PauseInfo::default()).expect_err(name);
        assert_eq!(refusal.reason, reason, "{name}");
        for lang in [Lang::En, Lang::Fr] {
            let c = catalog(lang);
            let message = refusal.message(&c);
            assert!(
                message.contains(&c.tr(label_key, &[])),
                "{name} ({lang:?}) : le champ n'est pas nommé : {message}"
            );
            assert!(!message.contains('⟦'), "{name} : clé manquante : {message}");
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------
// c3
// ---------------------------------------------------------------------------------------------------------------

#[test]
fn ef16_numbers_accept_both_separators_and_exponents() {
    let expected = 5.972e24;
    assert_eq!(parse_number("5,972e24"), Some(expected));
    assert_eq!(parse_number("5.972E24"), Some(expected));
    assert_eq!(parse_number("5\u{202f}972\u{202f}000"), Some(5_972_000.0));
    assert_eq!(parse_number("5 972 000"), Some(5_972_000.0));
    assert_eq!(parse_number("-1,5"), Some(-1.5));
    assert_eq!(parse_number("1e400"), None, "dépassement : infini refusé");
    for refused in [
        "", "  ", "NaN", "nan", "inf", "-inf", "infinity", "abc", "1.2.3", "1,2,3", "--1", "0x10",
    ] {
        assert_eq!(parse_number(refused), None, "{refused:?}");
    }
}

// ---------------------------------------------------------------------------------------------------------------
// c4
// ---------------------------------------------------------------------------------------------------------------

#[test]
fn p5d_a_massive_target_below_one_kilogram_is_refused_locally() {
    let scene = scene();
    let (mut state, earth) = modify_earth(&scene, true);
    state.mass = "0.5".to_owned();
    let v = view(&scene, Some(earth), true);
    let refusal = modify::commands(&state, &v, PauseInfo::default()).expect_err("sous 1 kg");
    assert_eq!(
        refusal.reason,
        Reason::MassMinMassive {
            min: limits().massive_mass_min_kg
        }
    );
    let c = catalog(Lang::En);
    assert!(refusal.message(&c).contains('1'));
    state.mass = "1".to_owned();
    assert!(
        modify::commands(&state, &v, PauseInfo::default()).is_ok(),
        "1 kg exactement"
    );
}

#[test]
fn d55_a_test_mass_may_weigh_half_a_kilogram() {
    let (scene, rock) = with_test_mass(scene());
    let v = view(&scene, Some(rock), true);
    let mut state = ModifyState::new(&v, rock).expect("formulaire");
    state.mass = "0.5".to_owned();
    let payload = payload_of(modify::submission(&state, &v));
    assert_eq!(payload["properties"][0]["value_si"], json!(0.5));
    let c = catalog(Lang::En);
    let model = modify::model(&state, &v, &c);
    assert!(
        model.hints.contains(&c.tr(ui::FORM_HINT_TEST_MASS, &[])),
        "{:?}",
        model.hints
    );
    // Une masse-test n'a pas de loi de rayon (corps massif seulement).
    assert!(model.laws.is_empty());
}

// ---------------------------------------------------------------------------------------------------------------
// c5
// ---------------------------------------------------------------------------------------------------------------

#[test]
fn ef17_default_radius_law_is_omitted() {
    let scene = scene();
    let (mut state, earth) = modify_earth(&scene, true);
    state.mass = "6e24".to_owned();
    let payload = payload_of(modify::submission(&state, &view(&scene, Some(earth), true)));
    assert!(payload.get("radius_law").is_none(), "{payload}");
    assert_eq!(payload["object"], json!(earth.0));
    assert_eq!(
        payload["properties"],
        json!([{ "key": "mass", "value_si": 6e24, "unit": "Kg" }])
    );
}

#[test]
fn ef17_a_chosen_law_is_sent() {
    let scene = scene();
    let (mut state, earth) = modify_earth(&scene, true);
    state.mass = "6e24".to_owned();
    for (law, text) in [
        (LawChoice::ConstantDensity, "constant-density"),
        (LawChoice::ConstantRadius, "constant-radius"),
    ] {
        state.law = law;
        let payload = payload_of(modify::submission(&state, &view(&scene, Some(earth), true)));
        assert_eq!(payload["radius_law"], json!(text));
    }
    // Sans changement de masse, le contenu refuserait `radius_law` : le formulaire ne l'envoie pas.
    let (mut unchanged_mass, earth) = modify_earth(&scene, true);
    unchanged_mass.radius = "6400".to_owned();
    unchanged_mass.law = LawChoice::ConstantDensity;
    let payload = payload_of(modify::submission(
        &unchanged_mass,
        &view(&scene, Some(earth), true),
    ));
    assert!(payload.get("radius_law").is_none(), "{payload}");
}

#[test]
fn ef17_stellar_law_only_for_stars() {
    let scene = scene();
    let c = catalog(Lang::En);
    let earth_model = modify::model(
        &modify_earth(&scene, true).0,
        &view(&scene, Some(scene.earth()), true),
        &c,
    );
    assert!(
        !earth_model
            .laws
            .iter()
            .any(|(law, _)| *law == LawChoice::Stellar)
    );
    assert_eq!(earth_model.laws.len(), 3, "défaut, densité, rayon");
    let sun = id_named(&scene, "Sun");
    let v = view(&scene, Some(sun), true);
    let mut state = ModifyState::new(&v, sun).expect("formulaire");
    let sun_model = modify::model(&state, &v, &c);
    assert!(
        sun_model
            .laws
            .iter()
            .any(|(law, _)| *law == LawChoice::Stellar)
    );
    state.mass = "2e30".to_owned();
    state.law = LawChoice::Stellar;
    let payload = payload_of(modify::submission(&state, &v));
    assert_eq!(payload["radius_law"], json!("stellar"));
}

// ---------------------------------------------------------------------------------------------------------------
// c6
// ---------------------------------------------------------------------------------------------------------------

#[test]
fn ef19_star_mass_out_of_domain_is_previewed_not_blocked() {
    let scene = scene();
    let sun = id_named(&scene, "Sun");
    let v = view(&scene, Some(sun), true);
    let mut state = ModifyState::new(&v, sun).expect("formulaire");
    let c = catalog(Lang::En);
    assert!(
        modify::model(&state, &v, &c).out_of_domain.is_none(),
        "1 M☉ : dans le domaine"
    );
    state.mass = format!("{:e}", 40.0 * limits().solar_mass_kg);
    let model = modify::model(&state, &v, &c);
    let preview = model.out_of_domain.expect("aperçu hors domaine");
    assert!(
        preview.contains("0.179") && preview.contains("31"),
        "{preview}"
    );
    let commands = modify::commands(&state, &v, PauseInfo::default()).expect("non bloqué");
    assert!(
        commands
            .iter()
            .any(|c| matches!(c, UiCommand::SubmitNow { kind, .. } if kind == "modify-body")),
        "{commands:?}"
    );
    // Lecture en masses solaires pour une étoile.
    let readback = &model.fields[0].readbacks[0];
    assert!(
        readback.contains("solar masses") && readback.contains("40"),
        "{readback}"
    );
}

// ---------------------------------------------------------------------------------------------------------------
// c7
// ---------------------------------------------------------------------------------------------------------------

fn bits(v: &Value) -> Vec<u64> {
    v.as_array()
        .expect("vecteur")
        .iter()
        .map(|x| x.as_f64().expect("nombre").to_bits())
        .collect()
}

#[test]
fn ef16_state_is_prefilled_from_the_exact_state_and_sent_in_the_region_frame() {
    let scene = scene();
    let earth = scene.earth();
    let selected = scene.states.get(&earth).expect("état");
    let local: StateVector = selected.local;
    let helio: StateVector = selected.heliocentric.expect("héliocentrique");
    // Position et vitesse « maintenant » exigent le temps en pause (seconde relecture U3, B1).
    let mut v = view(&scene, Some(earth), true);
    v.paused = true;
    let mut state = ModifyState::new(&v, earth).expect("formulaire");

    // Ouvert puis validé sans changement : rien n'est modifié, aucune commande.
    let refusal = modify::commands(&state, &v, PauseInfo::default()).expect_err("rien à envoyer");
    assert_eq!(refusal.reason, Reason::NothingChanged);

    // Préremplissage : relatif au primaire par défaut.
    assert_eq!(state.frame, FrameChoice::Primary);
    // Affichées en au et en km/s, à dix chiffres.
    assert!(close(&state.position[0], helio.position_m[0] / AU_M));
    assert!(close(&state.velocity[2], helio.velocity_m_per_s[2] / KM_M));

    // Une seule composante change : `local = saisi + (local - helio)` pour elle, bits exacts pour les autres.
    state.velocity[1] = "15".to_owned();
    let payload = payload_of(modify::submission(&state, &v));
    let sent = &payload["state"];
    let expected_vy = 1.5e4 + (local.velocity_m_per_s[1] - helio.velocity_m_per_s[1]);
    let velocity = bits(&sent["velocity_m_per_s"]);
    assert_eq!(velocity[1], expected_vy.to_bits());
    assert_eq!(velocity[0], local.velocity_m_per_s[0].to_bits());
    assert_eq!(velocity[2], local.velocity_m_per_s[2].to_bits());
    let position = bits(&sent["position_m"]);
    let local_position: Vec<u64> = local.position_m.iter().map(|x| x.to_bits()).collect();
    assert_eq!(
        position, local_position,
        "position inchangée : bits du repère de la région"
    );
    assert!(
        payload
            .get("properties")
            .is_none_or(|p| p.as_array().is_some_and(Vec::is_empty))
    );

    // Repère barycentrique : la saisie est envoyée telle quelle.
    let mut bary = ModifyState::new(&v, earth).expect("formulaire");
    bary.set_frame(&v, FrameChoice::Barycentric);
    assert!(close(&bary.position[0], local.position_m[0] / AU_M));
    bary.position[0] = "0.7".to_owned();
    let payload = payload_of(modify::submission(&bary, &v));
    assert_eq!(
        bits(&payload["state"]["position_m"])[0],
        (0.7 * AU_M).to_bits()
    );
}

#[test]
fn ef16_state_fields_are_inactive_when_the_state_is_not_exact() {
    let scene = scene();
    let (mut state, earth) = modify_earth(&scene, false);
    let v = view(&scene, Some(earth), false);
    let c = catalog(Lang::En);
    let model = modify::model(&state, &v, &c);
    assert!(model.fields[0].enabled && model.fields[1].enabled);
    assert!(!model.fields[2].enabled && !model.fields[3].enabled);
    assert!(model.state_note.is_some());
    state.mass = "6e24".to_owned();
    let payload = payload_of(modify::submission(&state, &v));
    assert!(payload.get("state").is_none_or(Value::is_null), "{payload}");
}

// ---------------------------------------------------------------------------------------------------------------
// c8
// ---------------------------------------------------------------------------------------------------------------

#[test]
fn ef21_four_types_with_presets_and_the_test_mass_threshold() {
    let scene = scene();
    let v = view(&scene, None, true);
    let c = catalog(Lang::En);
    let mut state = SpawnState::new(&v, None);
    let all = [
        SpawnKindView::Meteor,
        SpawnKindView::Asteroid,
        SpawnKindView::Planet,
        SpawnKindView::Star,
    ];
    // Les quatre types ne se choisissent que dans le tir visé depuis la fiche d'un corps.
    let launch = SpawnState::aimed_at(&v, id_named(&scene, "Moon"));
    let model = spawn::model(&launch, &v, &c);
    assert_eq!(model.kinds.iter().map(|(k, _)| *k).collect::<Vec<_>>(), all);
    for preset in presets() {
        state.set_kind(&v, &c, preset.kind);
        let sent = payload_of(spawn::submission(&state, &v));
        assert_eq!(sent["mass_kg"], json!(preset.mass_kg), "{:?}", preset.kind);
        assert_eq!(
            sent["radius_m"],
            json!(preset.radius_m),
            "{:?}",
            preset.kind
        );
    }
    state.set_kind(&v, &c, SpawnKindView::Meteor);
    state.mass = "9.99e15".to_owned();
    assert_eq!(
        spawn::model(&state, &v, &c).class,
        Some(BodyClass::TestMass)
    );
    assert!(
        spawn::model(&state, &v, &c)
            .hints
            .contains(&c.tr(ui::FORM_HINT_TEST_MASS, &[]))
    );
    state.mass = "1e16".to_owned();
    assert_eq!(spawn::model(&state, &v, &c).class, Some(BodyClass::Massive));
    assert!(
        spawn::model(&state, &v, &c)
            .hints
            .contains(&c.tr(ui::FORM_HINT_MASSIVE, &[]))
    );
    for kind in [SpawnKindView::Planet, SpawnKindView::Star] {
        state.set_kind(&v, &c, kind);
        assert_eq!(spawn::model(&state, &v, &c).class, Some(BodyClass::Massive));
    }
    // Le plancher de 1 kg d'un corps massif s'applique à la création.
    state.set_kind(&v, &c, SpawnKindView::Planet);
    state.mass = "0.5".to_owned();
    let refusal = spawn::submission(&state, &v).expect_err("sous 1 kg");
    assert_eq!(refusal.reason, Reason::MassMinMassive { min: MASS_FLOOR });
    // Nom : 1 à 64 caractères.
    state.set_kind(&v, &c, SpawnKindView::Meteor);
    state.name = "   ".to_owned();
    assert_eq!(
        spawn::submission(&state, &v).expect_err("nom").reason,
        Reason::NameEmpty
    );
    state.name = "x".repeat(65);
    assert_eq!(
        spawn::submission(&state, &v).expect_err("nom").reason,
        Reason::NameTooLong { max: 64 }
    );
    state.name = "x".repeat(64);
    assert!(spawn::submission(&state, &v).is_ok());
}

// ---------------------------------------------------------------------------------------------------------------
// c9
// ---------------------------------------------------------------------------------------------------------------

#[test]
fn ef22_free_trajectory_payloads() {
    let scene = scene();
    let moon = id_named(&scene, "Moon");
    let v = view(&scene, Some(moon), true);
    let c = catalog(Lang::En);
    let mut state = SpawnState::new(&v, Some(moon));
    state.name = "Rocher".to_owned();
    state.position = ["1".to_owned(), "2".to_owned(), "3".to_owned()];
    state.velocity = ["4".to_owned(), "5,5".to_owned(), "-6".to_owned()];
    state.trajectory = TrajectoryChoice::Free;
    let payload = payload_of(spawn::submission(&state, &v));
    assert!(
        payload.get("object").is_none(),
        "attribué par le monde : {payload}"
    );
    assert_eq!(payload["kind"], json!("meteor"));
    assert_eq!(payload["name"], json!("Rocher"));
    assert_eq!(payload["region"], json!(0));
    assert_eq!(
        payload["trajectory"],
        json!({
            "frame": "barycentric",
            "state": {
                "position_m": [AU_M, 2.0 * AU_M, 3.0 * AU_M],
                "velocity_m_per_s": [4_000.0, 5_500.0, -6_000.0]
            }
        })
    );
    assert_eq!(payload["mass_kg"], json!(presets()[0].mass_kg));
    assert_eq!(payload["radius_m"], json!(10.0));

    state.trajectory = TrajectoryChoice::Relative;
    state.reference = Some(moon);
    state.position = ["0".to_owned(), "0".to_owned(), "0".to_owned()];
    state.sync_distance_unit(&v);
    state.position = ["1".to_owned(), "2".to_owned(), "3".to_owned()];
    let payload = payload_of(spawn::submission(&state, &v));
    assert_eq!(
        payload["trajectory"],
        json!({
            "frame": "relative",
            "reference": moon.0,
            "state": {
                "position_m": [1_000.0, 2_000.0, 3_000.0],
                "velocity_m_per_s": [4_000.0, 5_500.0, -6_000.0]
            }
        })
    );
    let moon_region = scene.objects.get(moon).expect("Lune").region.0;
    assert_eq!(payload["region"], json!(moon_region));

    for kind in [
        SpawnKindView::Asteroid,
        SpawnKindView::Planet,
        SpawnKindView::Star,
    ] {
        state.set_kind(&v, &c, kind);
        state.name = "N".to_owned();
        let kind_text =
            spawn::submission(&state, &v).expect("charge utile").payload["kind"].clone();
        let expected = match kind {
            SpawnKindView::Asteroid => "asteroid",
            SpawnKindView::Planet => "planet",
            _ => "star",
        };
        assert_eq!(kind_text, json!(expected));
    }
    // Un état hors des bornes est refusé avec un message.
    state.set_kind(&v, &c, SpawnKindView::Meteor);
    state.name = "N".to_owned();
    state.velocity[0] = "5e4".to_owned();
    let refusal = spawn::submission(&state, &v).expect_err("vitesse");
    assert!(
        matches!(refusal.reason, Reason::SpeedMax { .. }),
        "{refusal:?}"
    );
    assert_eq!(refusal.field, Field::Velocity(0));
}

// ---------------------------------------------------------------------------------------------------------------
// c10
// ---------------------------------------------------------------------------------------------------------------

#[test]
#[allow(clippy::approx_constant)] // 0,7071 : littéral du scénario EF-30, pas 1/√2
fn ef23_aimed_payload() {
    let scene = scene();
    let mut v = view(&scene, None, true);
    v.paused = true;
    let moon = id_named(&scene, "Moon");
    // Sans sélection, la cible par défaut est la Lune ; défauts du scénario EF-30.
    let mut state = SpawnState::new(&v, None);
    state.trajectory = TrajectoryChoice::Aimed;
    state.name = "Tir".to_owned();
    let submission = spawn::submission(&state, &v).expect("charge utile");
    let payload = submission.payload;
    let aimed = &payload["trajectory"];
    assert_eq!(aimed["frame"], json!("aimed"));
    assert_eq!(aimed["target"], json!(moon.0));
    assert_eq!(aimed["impact_epoch_tdb_s"], json!(v.t_tdb_s + 20.0 * DAY_S));
    assert_eq!(aimed["impact_speed_m_per_s"], json!(20_000.0));
    assert_eq!(aimed["arrival_direction"], json!([0.3, -0.5, 0.8]));
    assert_eq!(aimed["impact_parameter"], json!(0.7071));
    assert_eq!(aimed["azimuth_rad"], json!(1.0));
    // La cible choisie est celle du corps sélectionné.
    let earth = scene.earth();
    let mut ve = view(&scene, Some(earth), true);
    ve.paused = true;
    let mut aimed_at_earth = SpawnState::new(&ve, Some(earth));
    aimed_at_earth.trajectory = TrajectoryChoice::Aimed;
    aimed_at_earth.name = "Tir".to_owned();
    let payload = payload_of(spawn::submission(&aimed_at_earth, &ve));
    assert_eq!(payload["trajectory"]["target"], json!(earth.0));
    assert_eq!(
        payload["region"],
        json!(scene.objects.get(earth).expect("Terre").region.0)
    );

    // b = sin(angle) dans [0 ; 0,9].
    for (angle, ok) in [
        ("0", true),
        ("64.1", true),
        ("64,1", true),
        ("64.2", false),
        ("-0.1", false),
        ("x", false),
    ] {
        state.impact_angle_deg = angle.to_owned();
        assert_eq!(spawn::submission(&state, &v).is_ok(), ok, "angle = {angle}");
    }
    state.impact_angle_deg = "72".to_owned();
    assert!(matches!(
        spawn::submission(&state, &v).expect_err("b").reason,
        Reason::ImpactParameter { .. }
    ));
    state.impact_angle_deg = "45".to_owned();
    // N dans ]0 ; 365,25].
    for (n, ok) in [
        ("365.25", true),
        ("0.001", true),
        ("0", false),
        ("-3", false),
        ("366", false),
        ("abc", false),
    ] {
        state.impact_days = n.to_owned();
        assert_eq!(spawn::submission(&state, &v).is_ok(), ok, "N = {n}");
    }
    state.impact_days = "400".to_owned();
    let refusal = spawn::submission(&state, &v).expect_err("fenêtre");
    assert!(matches!(refusal.reason, Reason::ImpactWindow { .. }));
    let c = catalog(Lang::En);
    assert!(
        refusal.message(&c).contains("365.25"),
        "{}",
        refusal.message(&c)
    );
    // Direction nulle et vitesse hors bornes.
    state.impact_days = "20".to_owned();
    state.direction = ["0".to_owned(), "0".to_owned(), "0".to_owned()];
    assert_eq!(
        spawn::submission(&state, &v).expect_err("direction").reason,
        Reason::DirectionZero
    );
    state.direction = ["0.3".to_owned(), "-0.5".to_owned(), "0.8".to_owned()];
    state.speed = "4e4".to_owned();
    assert!(matches!(
        spawn::submission(&state, &v).expect_err("vitesse").reason,
        Reason::SpeedMax { .. }
    ));
    // Le sens de l'angle est dit à côté du champ.
    state.speed = "20".to_owned();
    let model = spawn::model(&state, &v, &c);
    assert_eq!(model.aim_hint, c.tr(ui::FORM_AIM_ANGLE, &[]));
}

// ---------------------------------------------------------------------------------------------------------------
// c11
// ---------------------------------------------------------------------------------------------------------------

#[test]
fn ef20_remove_payload() {
    let scene = scene();
    let moon = id_named(&scene, "Moon");
    let v = view(&scene, Some(moon), true);
    let state = remove::RemoveState::new(moon);
    let submission = remove::submission(&state, &v).expect("charge utile");
    assert_eq!(submission.kind, kinds::REMOVE_BODY);
    assert_eq!(submission.payload, json!({ "object": moon.0 }));
    assert_eq!(submission.timing, Timing::Now);
}

// ---------------------------------------------------------------------------------------------------------------
// c12
// ---------------------------------------------------------------------------------------------------------------

#[test]
fn ef14_now_follows_the_q3_policy() {
    let payload = json!({ "object": 7 });
    let now = |policy, running, by_form| {
        now_commands(
            policy,
            PauseInfo {
                running,
                paused_by_form: by_form,
            },
            "remove-body",
            payload.clone(),
        )
    };
    let submit_now = UiCommand::SubmitNow {
        kind: "remove-body".to_owned(),
        payload: payload.clone(),
    };
    // A : l'instant du monde, aucune pause.
    assert_eq!(
        now(NowPolicy::WorldInstant, true, false),
        vec![submit_now.clone()]
    );
    // B : pause, envoi, reprise si le temps défilait.
    assert_eq!(
        now(NowPolicy::PauseSendResume, true, false),
        vec![
            UiCommand::Pause(true),
            submit_now.clone(),
            UiCommand::Pause(false)
        ]
    );
    assert_eq!(
        now(NowPolicy::PauseSendResume, false, false),
        vec![submit_now.clone()]
    );
    // C : l'envoi, puis la reprise si c'est le formulaire qui avait mis la pause.
    assert_eq!(
        now(NowPolicy::PauseWhileEditing, false, true),
        vec![submit_now.clone(), UiCommand::Pause(false)]
    );
    assert_eq!(
        now(NowPolicy::PauseWhileEditing, false, false),
        vec![submit_now]
    );
    // La politique retenue (D76) est C.
    assert_eq!(
        pandora_ui::panels::event_form::when::NOW_POLICY,
        NowPolicy::PauseWhileEditing
    );
}

#[test]
fn ef14_a_dated_event_uses_tdb_of_text() {
    let scene = scene();
    let moon = id_named(&scene, "Moon");
    let v = view(&scene, Some(moon), true);
    let mut state = remove::RemoveState::new(moon);
    state.when.mode = WhenMode::Date;
    let future = v.t_tdb_s + 3.0 * DAY_S;
    state.when.text = format!("{future}");
    let submission = remove::submission(&state, &v).expect("date");
    assert_eq!(submission.timing, Timing::At(future));
    let commands = submission.into_commands(
        pandora_ui::panels::event_form::when::NOW_POLICY,
        PauseInfo {
            running: true,
            paused_by_form: true,
        },
    );
    assert_eq!(
        commands,
        vec![
            UiCommand::Submit {
                kind: "remove-body".to_owned(),
                epoch_tdb_s: future,
                payload: json!({ "object": moon.0 }),
            },
            UiCommand::Pause(false),
        ]
    );
    // La date affichée elle-même est admise ; une date passée est refusée localement.
    state.when.text = format!("{}", v.t_tdb_s);
    assert!(remove::submission(&state, &v).is_ok());
    // Préremplie, elle est arrondie à la microseconde, parfois juste avant : c'est encore la date affichée.
    state.when.text = format!("{}", v.t_tdb_s - 5.0e-7);
    let rounded = remove::submission(&state, &v).expect("date affichée arrondie");
    assert_eq!(rounded.timing, Timing::At(v.t_tdb_s));
    state.when.text = format!("{}", v.t_tdb_s - 1.0);
    let refusal = remove::submission(&state, &v).expect_err("passé");
    assert_eq!(refusal.reason, Reason::DatePast);
    // Refus de lecture : affichés tels que `tdb_of_text` les rend.
    for (text, expected) in [
        ("bad", "Format"),
        ("ghost", "Format"),
        ("range", "OutOfRange"),
    ] {
        state.when.text = text.to_owned();
        let refusal = remove::submission(&state, &v).expect_err(text);
        assert_eq!(refusal.field, Field::Date);
        for lang in [Lang::En, Lang::Fr] {
            let c = catalog(lang);
            let message = refusal.message(&c);
            assert!(!message.contains('⟦'), "{text} : {message}");
            match expected {
                "OutOfRange" => assert!(
                    message.contains("1976") && message.contains("2076"),
                    "{message}"
                ),
                _ => assert!(message.contains(&c.tr(ui::DATE_FORMAT, &[])), "{message}"),
            }
        }
    }
    let c = catalog(Lang::En);
    state.when.text = format!("{}", v.t_tdb_s - 1.0);
    assert!(
        remove::submission(&state, &v)
            .expect_err("passé")
            .message(&c)
            .contains(&c.tr(ui::EVENT_DATE_PAST, &[]))
    );
}

// ---------------------------------------------------------------------------------------------------------------
// c13
// ---------------------------------------------------------------------------------------------------------------

#[test]
fn q2_set_fidelity_form() {
    let scene = scene();
    let v = view(&scene, None, true);
    let c = catalog(Lang::En);
    let mut state = fidelity::FidelityState::new(&v).expect("région");
    let model = fidelity::model(&state, &v, &c);
    assert_eq!(model.hint, c.tr(ui::FORM_FIDELITY_HINT, &[]));
    assert!(!model.hint.contains('⟦'));
    assert_eq!(model.levels.len(), 3);
    // Le niveau en vigueur (N-corps) n'est pas un changement.
    assert_eq!(
        fidelity::submission(&state, &v)
            .expect_err("inchangé")
            .reason,
        Reason::NothingChanged
    );
    for (level, text) in [
        (Fidelity::Analytic, "Analytic"),
        (Fidelity::Frozen, "Frozen"),
    ] {
        state.level = level;
        let submission = fidelity::submission(&state, &v).expect("charge utile");
        assert_eq!(submission.kind, kinds::SET_FIDELITY);
        assert_eq!(submission.payload, json!({ "region": 0, "level": text }));
    }
}

// ---------------------------------------------------------------------------------------------------------------
// État du formulaire : ouverture, pause (D76), fermeture, case de pause à l'impact (Q4)
// ---------------------------------------------------------------------------------------------------------------

#[test]
fn d76_opening_pauses_a_running_clock_and_closing_resumes_it() {
    let scene = scene();
    let c = catalog(Lang::En);
    let earth = scene.earth();
    let v = view(&scene, Some(earth), true);
    let mut form = FormState::default();
    assert_eq!(
        form.open(FormRequest::Modify(earth), &v, &c),
        vec![UiCommand::Pause(true)]
    );
    assert!(matches!(form.form(), Some(Form::Modify(_))));
    assert_eq!(form.close(), vec![UiCommand::Pause(false)]);
    assert!(form.form().is_none());
    assert!(form.close().is_empty(), "déjà fermé");

    // Temps déjà en pause : le formulaire ne le reprend pas.
    let mut paused = view(&scene, Some(earth), true);
    paused.paused = true;
    let mut form = FormState::default();
    assert!(
        form.open(FormRequest::Modify(earth), &paused, &c)
            .is_empty()
    );
    assert!(form.close().is_empty());
}

#[test]
fn d76_a_user_action_on_the_clock_cancels_the_automatic_resume() {
    let scene = scene();
    let c = catalog(Lang::En);
    let earth = scene.earth();
    let mut running = view(&scene, Some(earth), true);
    let mut form = FormState::default();
    assert_eq!(
        form.open(FormRequest::Remove(earth), &running, &c),
        vec![UiCommand::Pause(true)]
    );
    // L'hôte applique la pause à l'image suivante, puis l'utilisateur reprend le temps.
    running.paused = true;
    form.observe(&running);
    running.paused = false;
    form.observe(&running);
    assert!(
        form.close().is_empty(),
        "le formulaire ne reprend plus ce que l'utilisateur a repris"
    );

    // Une validation reprend le temps quand c'est le formulaire qui avait mis la pause.
    let mut form = FormState::default();
    form.open(
        FormRequest::Remove(earth),
        &view(&scene, Some(earth), true),
        &c,
    );
    let commands = form
        .submit(&view(&scene, Some(earth), true))
        .expect("commandes");
    assert_eq!(
        commands,
        vec![
            UiCommand::SubmitNow {
                kind: "remove-body".to_owned(),
                payload: json!({ "object": earth.0 })
            },
            UiCommand::Pause(false)
        ]
    );
    assert!(form.form().is_none(), "fermé après l'envoi");
}

#[test]
fn a_refused_form_stays_open_and_emits_nothing() {
    let scene = scene();
    let c = catalog(Lang::En);
    let earth = scene.earth();
    let v = view(&scene, Some(earth), true);
    let mut form = FormState::default();
    form.open(FormRequest::Modify(earth), &v, &c);
    if let Some(Form::Modify(state)) = form.form_mut() {
        state.mass = "0".to_owned();
    }
    let refusal = form.submit(&v).expect_err("refusé");
    assert_eq!(refusal.reason, Reason::MassNotPositive);
    assert!(matches!(form.form(), Some(Form::Modify(_))));
}

#[test]
// Demande de l'owner (2026-12-24) : un impact n'interrompt plus la simulation, la case n'est plus cochée par défaut.
fn q4_the_pause_at_impact_box_is_unchecked_by_default_and_recorded_when_checked() {
    let scene = scene();
    let c = catalog(Lang::En);
    let mut v = view(&scene, None, true);
    v.paused = true;
    let mut form = FormState::default();
    form.open(FormRequest::Spawn(spawn::SmallBody::Meteor), &v, &c);
    let Some(Form::Spawn(state)) = form.form_mut() else {
        panic!("formulaire de création attendu");
    };
    assert!(
        !state.pause_at_impact,
        "décochée hors tir visé (revue U3, M2)"
    );
    state.trajectory = TrajectoryChoice::Aimed;
    assert!(!state.pause_at_impact, "décochée aussi pour un tir visé");
    state.pause_at_impact = true;
    form.submit(&v).expect("commandes");
    let watches = form.impact_watches();
    assert_eq!(watches.len(), 1);
    assert_eq!(
        watches[0].impact_epoch_tdb_s,
        Some(v.t_tdb_s + 20.0 * DAY_S)
    );

    // Case décochée : rien n'est retenu.
    let mut form = FormState::default();
    form.open(FormRequest::Aim(id_named(&scene, "Moon")), &v, &c);
    let Some(Form::Spawn(state)) = form.form_mut() else {
        panic!("formulaire de création attendu");
    };
    assert_eq!(state.trajectory, TrajectoryChoice::Aimed);
    assert!(!state.pause_at_impact);
    form.submit(&v).expect("commandes");
    assert!(form.impact_watches().is_empty());
}

#[test]
fn the_inspector_requests_open_forms_through_the_context() {
    let scene = scene();
    let c = catalog(Lang::En);
    let earth = scene.earth();
    let v = view(&scene, Some(earth), true);
    let ctx = egui::Context::default();
    let mut form = FormState::default();
    pandora_ui::panels::event_form::request_open(&ctx, FormRequest::Aim(earth));
    let commands = form.take_request(&ctx, &v, &c);
    assert_eq!(commands, vec![UiCommand::Pause(true)]);
    let Some(Form::Spawn(state)) = form.form() else {
        panic!("formulaire de création attendu");
    };
    assert_eq!(state.target, Some(earth));
    assert!(
        form.take_request(&ctx, &v, &c).is_empty(),
        "la demande est consommée"
    );
}

#[test]
fn every_form_label_exists_in_both_languages() {
    let args = [
        ("name", Arg::Str("x")),
        ("min", Arg::Str("1")),
        ("max", Arg::Str("2")),
        ("span", Arg::Str("3")),
        ("degrees", Arg::Str("4")),
        ("value", Arg::Str("5")),
    ];
    for lang in [Lang::En, Lang::Fr] {
        let c = catalog(lang);
        for key in pandora_i18n::keys::ui::ALL
            .iter()
            .filter(|k| k.starts_with("ui-form-"))
        {
            assert!(!c.tr(key, &args).contains('⟦'), "{key} ({lang:?})");
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------
// c14 (egui_kittest)
// ---------------------------------------------------------------------------------------------------------------

#[test]
fn ca41_change_the_earth_mass_in_the_interface() {
    let scene = scene();
    let earth = scene.earth();
    let mut h = kit::harness(&scene, Some(earth), |v| v.tdb_of_text = fake_date);
    // Action 1 : « Change… » dans le panneau de la Terre.
    h.get_by_label("Change…").click();
    h.run();
    assert!(
        h.state().commands.contains(&UiCommand::Pause(true)),
        "{:?}",
        h.state().commands
    );
    // Action 2 : la masse.
    let field = h.get_by_role_and_label(Role::TextInput, "Mass");
    field.focus();
    field.type_text("6e24");
    h.run();
    // Action 3 : « Apply ».
    h.get_by_label("Apply").click();
    h.run();
    let commands = &h.state().commands;
    let expected_payload = json!({
        "object": earth.0,
        "properties": [{ "key": "mass", "value_si": 6e24, "unit": "Kg" }],
    });
    assert!(
        commands
            .iter()
            .any(|c| matches!(c, UiCommand::SubmitNow { kind, payload }
            if kind == "modify-body" && payload["object"] == expected_payload["object"]
                && payload["properties"] == expected_payload["properties"])),
        "{commands:?}"
    );
    assert_eq!(
        commands.last(),
        Some(&UiCommand::Pause(false)),
        "{commands:?}"
    );
}

#[test]
fn escape_closes_the_form_and_a_refusal_shows_its_message() {
    let scene = scene();
    let earth = scene.earth();
    let mut h = kit::harness(&scene, Some(earth), |v| v.tdb_of_text = fake_date);
    h.get_by_label("Change…").click();
    h.run();
    let field = h.get_by_role_and_label(Role::TextInput, "Mass");
    field.focus();
    field.type_text("0");
    h.run();
    h.get_by_label("Apply").click();
    h.run();
    assert!(
        !h.state()
            .commands
            .iter()
            .any(|c| matches!(c, UiCommand::SubmitNow { .. })),
        "{:?}",
        h.state().commands
    );
    let c = catalog(Lang::En);
    assert!(
        h.query_by_label_contains(&c.tr(ui::FORM_ERROR_MASS_POSITIVE, &[]))
            .is_some(),
        "le message de refus est affiché"
    );
    h.key_press(egui::Key::Escape);
    h.run();
    assert!(h.query_by_label("Apply").is_none(), "formulaire fermé");
    assert_eq!(h.state().commands.last(), Some(&UiCommand::Pause(false)));
}
