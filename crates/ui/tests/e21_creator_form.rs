//! E2.1, lot 3 : le formulaire du créateur. Champs de D154 avec leurs unités en FR et EN et noms accessibles (CA-187),
//! unités converties dans la charge utile, cadenas, validation différée, modification, luminosité du panneau, TX-21 à
//! l'écran, crédits.

#[allow(dead_code)]
mod support;

#[path = "support/creator.rs"]
mod creator;

use creator::{PLANET, STAR, answer, catalog, open, scene, state, state_mut, with_creations};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use pandora_i18n::Lang;
use pandora_ui::creator::{BodyInfo, CentreChoice, CreatorKind, HostFeed, Linked};
use pandora_ui::panels::event_form::creator::PlacementChoice;
use pandora_ui::panels::event_form::{self, FormRequest, FormState, request_open};
use pandora_ui::panels::inspector;
use pandora_ui::{Ui, UiCommand};
use support::Scene;

const DEG: f64 = std::f64::consts::PI / 180.0;

/// Fenêtre du formulaire seule, ouverte sur `request`.
fn window(scene: &Scene, request: FormRequest, lang: Lang) -> Harness<'_, FormState> {
    let mut asked = false;
    let catalog = catalog(lang);
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1920.0, 2400.0))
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

#[test]
fn ca187_the_star_form_offers_the_d154_list_with_units_in_both_languages() {
    let scene = scene();
    for (lang, fields, units) in [
        (
            Lang::En,
            vec![
                "Name",
                "Mass",
                "Semi-major axis",
                "Eccentricity",
                "Mean anomaly",
            ],
            vec!["solar masses", "solar radii", "K", "d", "au", "°"],
        ),
        (
            Lang::Fr,
            vec![
                "Nom",
                "Masse",
                "Demi-grand axe",
                "Excentricité",
                "Anomalie moyenne",
            ],
            vec!["masses solaires", "rayons solaires", "K", "j", "au", "°"],
        ),
    ] {
        let harness = window(&scene, FormRequest::Create(CreatorKind::Star), lang);
        for field in fields {
            // Libellé et champ portent le même nom : le champ est atteignable au clavier.
            assert!(
                harness.query_all_by_label(field).count() >= 1,
                "{lang:?} {field}"
            );
        }
        for unit in units {
            assert!(
                harness.query_all_by_label(unit).count() >= 1,
                "{lang:?} unité {unit}"
            );
        }
        let c = catalog(lang);
        for linked in [
            "ui-creator-radius",
            "ui-creator-temperature",
            "ui-creator-rotation",
        ] {
            let name = c.tr(linked, &[]);
            let hint = c.tr(
                "ui-creator-unlock-hint",
                &[("field", pandora_i18n::Arg::Str(&name))],
            );
            assert!(
                harness.query_by_label(&hint).is_some(),
                "{lang:?} cadenas {name}"
            );
        }
        for absent in [
            "ui-creator-albedo",
            "ui-creator-obliquity",
            "ui-creator-ice",
        ] {
            assert!(
                harness.query_by_label(&c.tr(absent, &[])).is_none(),
                "{absent}"
            );
        }
    }
}

#[test]
fn ca187_the_planet_form_offers_composition_albedo_and_tilt() {
    let scene = scene();
    for lang in [Lang::En, Lang::Fr] {
        let harness = window(&scene, FormRequest::Create(CreatorKind::Planet), lang);
        let c = catalog(lang);
        for key in ["ui-creator-ice", "ui-creator-gas", "ui-creator-mass"] {
            let name = c.tr(key, &[]);
            assert!(harness.query_all_by_label(&name).count() >= 1, "{name}");
        }
        let earth = [
            c.tr("ui-creator-unit-earth-mass", &[]),
            c.tr("ui-creator-unit-earth-radius", &[]),
        ];
        for unit in [earth[0].as_str(), earth[1].as_str(), "h", "%"] {
            assert!(
                harness.query_all_by_label(unit).count() >= 1,
                "unité {unit}"
            );
        }
        for key in [
            "ui-creator-radius",
            "ui-creator-albedo",
            "ui-creator-rotation",
            "ui-creator-obliquity",
        ] {
            let name = c.tr(key, &[]);
            let hint = c.tr(
                "ui-creator-unlock-hint",
                &[("field", pandora_i18n::Arg::Str(&name))],
            );
            assert!(harness.query_by_label(&hint).is_some(), "cadenas {name}");
        }
        let temperature = c.tr("ui-creator-temperature", &[]);
        assert!(harness.query_by_label(&temperature).is_none());
    }
}

/// Aucun signe affiché ne doit manquer aux polices d'egui (il s'afficherait en carré).
#[test]
fn every_symbol_of_the_form_has_a_glyph_in_the_interface_fonts() {
    let mut harness = Harness::new_ui_state(
        |ui, missing: &mut String| {
            let font = egui::TextStyle::Body.resolve(ui.style());
            let mut symbols = "☉°%—≈×".to_owned();
            for lang in [Lang::Fr, Lang::En] {
                let c = catalog(lang);
                for key in pandora_i18n::keys::creator::ALL {
                    symbols.push_str(&c.tr(key, &[]));
                }
            }
            *missing = symbols
                .chars()
                .filter(|c| !c.is_control() && !ui.ctx().fonts_mut(|f| f.has_glyph(&font, *c)))
                .collect();
        },
        String::new(),
    );
    harness.run();
    assert_eq!(harness.state(), "", "glyphes absents");
}

#[test]
fn a_click_on_the_padlock_unlocks_with_the_computed_value_and_locks_back() {
    let scene = scene();
    let mut harness = window(&scene, FormRequest::Create(CreatorKind::Planet), Lang::En);
    let view = scene.view(None, None, true);
    answer(harness.state_mut(), &view, |_| {});
    harness.run();
    harness
        .get_by_label("Radius: computed value. Click to set it yourself")
        .click();
    harness.run();
    let radius = state(harness.state()).linked[&Linked::Radius].clone();
    assert!(radius.unlocked);
    assert_eq!(radius.text, "1", "6,371e6 m = 1 R⊕");
    let payload = &state(harness.state()).draft().expect("saisie").payload;
    assert_eq!(payload["radius_m"].as_f64(), Some(6.371e6));
    harness
        .get_by_label("Radius: value set by you. Click to return to the computed value")
        .click();
    harness.run();
    assert!(!state(harness.state()).linked[&Linked::Radius].unlocked);
    let payload = &state(harness.state()).draft().expect("saisie").payload;
    assert!(
        payload.get("radius_m").is_none(),
        "verrouillée : la loi calcule"
    );
}

#[test]
fn the_payload_is_in_si_whatever_the_input_units() {
    let scene = scene();
    let view = scene.view(None, None, true);
    let mut form = open(&view, FormRequest::Create(CreatorKind::Planet), Lang::Fr);
    let s = state_mut(&mut form);
    s.mass = "2".into();
    s.ice = "50".into();
    s.gas = "10".into();
    s.orbit.semi_major = "1,5".into();
    s.orbit.inclination = "90".into();
    for (linked, text) in [(Linked::Rotation, "10"), (Linked::Obliquity, "30")] {
        let input = s.linked.get_mut(&linked).expect("liée");
        input.unlocked = true;
        input.text = text.into();
    }
    form.refresh_creator(&view);
    let p = state(&form).draft().expect("saisie").payload.clone();
    assert_eq!(p["mass_kg"].as_f64(), Some(2.0 * 5.972_2e24));
    assert_eq!(p["ice_fraction"].as_f64(), Some(0.5));
    assert_eq!(p["gas_fraction"].as_f64(), Some(0.1));
    assert_eq!(p["rotation_period_s"].as_f64(), Some(36_000.0));
    assert_eq!(p["obliquity_rad"].as_f64(), Some(30.0 * DEG));
    let elements = &p["trajectory"]["elements"];
    assert_eq!(
        elements["semi_major_axis_m"].as_f64(),
        Some(1.5 * 149_597_870_700.0)
    );
    assert_eq!(elements["inclination_rad"].as_f64(), Some(90.0 * DEG));
    assert_eq!(p["trajectory"]["center"]["body"], 0);
    assert!(
        p["trajectory"].get("plane").is_none(),
        "plan par défaut : écrit par l'hôte"
    );

    let mut form = open(&view, FormRequest::Create(CreatorKind::Star), Lang::En);
    let s = state_mut(&mut form);
    s.mass = "0.5".into();
    let input = s.linked.get_mut(&Linked::Rotation).expect("liée");
    input.unlocked = true;
    input.text = "2".into();
    form.refresh_creator(&view);
    let p = state(&form).draft().expect("saisie").payload.clone();
    assert_eq!(p["mass_solar"].as_f64(), Some(0.5));
    assert!(p.get("mass_kg").is_none());
    assert_eq!(p["rotation_period_s"].as_f64(), Some(172_800.0));
}

#[test]
fn a_distance_around_a_planet_is_in_kilometres() {
    let scene = scene();
    let view = scene.view(None, None, true);
    let mut form = open(&view, FormRequest::Create(CreatorKind::Planet), Lang::En);
    assert_eq!(state(&form).distance_unit().0, "au");
    state_mut(&mut form).centre = Some(scene.earth());
    form.refresh_creator(&view);
    assert_eq!(state(&form).distance_unit().0, "km");
    assert_eq!(state(&form).orbit.semi_major, "400000");
    // Une valeur tapée garde sa longueur quand l'unité change.
    state_mut(&mut form).orbit.semi_major = "299195741.4".into();
    state_mut(&mut form).centre = Some(pandora_model::ObjectId(0));
    form.refresh_creator(&view);
    assert_eq!(state(&form).orbit.semi_major, "2");
}

#[test]
fn a_submission_asked_before_the_answer_leaves_with_a_quiet_answer() {
    let scene = scene();
    let view = scene.view(None, None, true);
    let mut form = open(&view, FormRequest::Create(CreatorKind::Star), Lang::En);
    assert!(form.submit(&view).is_err());
    assert!(form.refusal().is_none(), "une attente n'est pas un refus");
    assert!(state(&form).submit_pending());
    answer(&mut form, &view, |a| {
        a.payload["plane_written"] = true.into()
    });
    let commands = form.submit(&view).expect("réponse arrivée");
    assert!(form.form().is_none());
    match &commands[0] {
        UiCommand::SubmitNow { kind, payload } => {
            assert_eq!(kind, "create-body");
            assert_eq!(payload["plane_written"], true, "la charge utile évaluée");
        }
        other => panic!("{other:?}"),
    }
}

/// Une réponse à une saisie dépassée ne valide rien.
#[test]
fn a_stale_answer_never_submits() {
    let scene = scene();
    let view = scene.view(None, None, true);
    let mut form = open(&view, FormRequest::Create(CreatorKind::Star), Lang::En);
    answer(&mut form, &view, |_| {});
    state_mut(&mut form).mass = "3".into();
    assert!(form.submit(&view).is_err());
    assert!(form.form().is_some());
}

fn modification(scene: &Scene, id: pandora_model::ObjectId, user_set: &[&str]) -> FormState {
    let mut form = FormState::default();
    form.set_feed(HostFeed {
        body: Some(BodyInfo {
            creator: true,
            user_set: user_set.iter().map(|k| (*k).to_owned()).collect(),
            centre: Some(CentreChoice::Body(pandora_model::ObjectId(0))),
            ..BodyInfo::unknown(id)
        }),
        ..HostFeed::default()
    });
    let view = scene.view_of(id);
    let _ = form.open(FormRequest::Modify(id), &view, &catalog(Lang::En));
    form.refresh_creator(&view);
    form
}

#[test]
fn a_modification_sends_only_what_changed() {
    let scene = with_creations(scene());
    let view = scene.view_of(PLANET);
    let mut form = modification(&scene, PLANET, &["bond_albedo"]);
    let s = state(&form);
    assert_eq!(s.placement, PlacementChoice::Unchanged);
    assert_eq!((s.ice.as_str(), s.gas.as_str()), ("50", "0"));
    assert!(s.linked[&Linked::Albedo].unlocked && !s.linked[&Linked::Radius].unlocked);
    assert!(form.submit(&view).is_err(), "rien à modifier");

    // Reverrouiller : `lock`. Changer l'inclinaison : la grandeur et son repère `tilt`.
    let s = state_mut(&mut form);
    s.linked.get_mut(&Linked::Albedo).expect("liée").unlocked = false;
    let tilt = s.linked.get_mut(&Linked::Obliquity).expect("liée");
    tilt.unlocked = true;
    tilt.text = "10".into();
    form.refresh_creator(&view);
    let p = state(&form).draft().expect("saisie").payload.clone();
    assert_eq!(p["object"], PLANET.0);
    assert_eq!(p["lock"], serde_json::json!(["bond_albedo"]));
    assert_eq!(p["tilt"]["center"]["body"], 0);
    assert_eq!(p["properties"].as_array().map(Vec::len), Some(1));
    assert_eq!(p["properties"][0]["key"], "obliquity");

    // « Orbite » choisie sans rien saisir : pas d'orbite, l'inclinaison garde son repère `tilt`.
    state_mut(&mut form).set_placement(&view, PlacementChoice::Orbit);
    form.refresh_creator(&view);
    let p = state(&form).draft().expect("saisie").payload.clone();
    assert!(p.get("orbit").is_none() && p.get("tilt").is_some());
    // Avec une orbite saisie, `orbit` tient lieu de `tilt`.
    state_mut(&mut form).orbit.eccentricity = "0,2".into();
    form.refresh_creator(&view);
    let p = state(&form).draft().expect("saisie").payload.clone();
    assert!(p.get("orbit").is_some() && p.get("tilt").is_none());
}

#[test]
fn a_star_mass_is_modified_through_gm_only() {
    let scene = with_creations(scene());
    let view = scene.view_of(STAR);
    let mut form = modification(&scene, STAR, &[]);
    assert_eq!(state(&form).mass, "1");
    state_mut(&mut form).mass = "2".into();
    form.refresh_creator(&view);
    let p = state(&form).draft().expect("saisie").payload.clone();
    let properties = p["properties"].as_array().expect("grandeurs");
    assert_eq!(properties.len(), 1);
    assert_eq!(properties[0]["key"], "gm");
    assert_eq!(
        properties[0]["value_si"].as_f64(),
        Some(2.0 * 1.327_124_4e20)
    );
}

/// La luminosité du magasin reste périmée après un changement de rayon : le panneau affiche la valeur calculée.
#[test]
fn the_panel_shows_the_computed_luminosity_not_the_stored_one() {
    let mut scene = with_creations(scene());
    let objects: Vec<_> = scene
        .objects
        .iter()
        .cloned()
        .map(|mut o| {
            if o.id == STAR {
                let radius = o
                    .properties
                    .get_mut(&pandora_model::PropertyKey::new("radius"))
                    .expect("rayon");
                radius.value_si *= 2.0;
            }
            o
        })
        .collect();
    scene.objects = pandora_model::ObjectStore::empty()
        .with_objects(objects, &scene.categories)
        .expect("objets");
    let view = scene.view_of(STAR);
    let c = catalog(Lang::En);
    let model = inspector::rows(&view, &c).expect("panneau");
    let row = model
        .rows
        .iter()
        .find(|r| r.label == "Luminosity")
        .expect("luminosité");
    assert_eq!(row.value_si, Some(4.0 * 3.828e26));
    assert!(row.detail.contains("Stefan-Boltzmann"), "{}", row.detail);
}

#[test]
fn the_chooser_creates_a_star_or_a_planet_and_keeps_the_e1_bodies() {
    let catalog = catalog(Lang::En);
    let mut harness = Harness::new_ui(move |ui| event_form::chooser(ui, &catalog));
    harness.run();
    for label in [
        "Create a star",
        "Create a planet",
        "Create an asteroid",
        "Create a meteor",
    ] {
        assert!(harness.query_by_label(label).is_some(), "{label}");
    }
}

/// TX-21 à l'écran : sous 99 % de la vitesse demandée seulement.
#[test]
fn the_time_bar_shows_the_actual_speed_only_when_the_computation_is_late() {
    let scene = scene();
    for (lang, wanted) in [
        (Lang::En, "Actual speed: 0.5 yr/s"),
        (Lang::Fr, "Vitesse réelle : 0,5 an/s"),
    ] {
        for (actual, shown) in [(0.5, true), (1.0, false)] {
            let year = 31_557_600.0;
            let mut ui = Ui::new(catalog(lang));
            ui.set_feed(HostFeed {
                actual_warp_s_per_s: Some(actual * year),
                ..HostFeed::default()
            });
            let scene = &scene;
            let mut harness = Harness::builder()
                .with_size(egui::vec2(1920.0, 1080.0))
                .build_ui_state(
                    move |egui_ui, ui: &mut Ui| {
                        let mut view = scene.view(None, None, true);
                        view.paused = false;
                        view.warp_s_per_s = year;
                        let ctx = egui_ui.ctx().clone();
                        let _ = ui.frame(&ctx, &view);
                    },
                    ui,
                );
            harness.run_steps(3);
            assert_eq!(harness.query_by_label(wanted).is_some(), shown, "{lang:?}");
        }
    }
}

/// EF-34 : les crédits affichés sont `assets/LICENSES.md`, qui cite la table d'éclat des étoiles.
#[test]
fn the_credits_cite_pecaut_and_mamajek() {
    let text = std::fs::read_to_string(support::workspace_root().join("assets/LICENSES.md"))
        .expect("crédits");
    assert!(text.contains("Pecaut & Mamajek 2013") && text.contains("2022.04.16"));
}

#[test]
fn a_refusal_does_not_outlive_the_input_it_judged() {
    let scene = scene();
    let view = scene.view(None, None, true);
    let mut form = open(&view, FormRequest::Create(CreatorKind::Planet), Lang::En);
    let mass = state(&form).mass.clone();
    state_mut(&mut form).mass = "abc".into();
    form.refresh_creator(&view);
    assert!(form.submit(&view).is_err());
    form.refresh_creator(&view);
    assert!(form.refusal().is_some(), "affiché tant que rien ne change");
    state_mut(&mut form).mass = mass;
    form.refresh_creator(&view);
    assert!(form.refusal().is_none(), "champ corrigé, refus effacé");
}
