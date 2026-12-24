//! Lot U3f : panneau du corps (plan U3 § 2.7, tests f13 et f15) : luminosité et température d'une étoile, domaine de
//! validité, boutons d'événement, sélection d'un objet disparu.

mod kit;
#[allow(dead_code)]
mod support;

use std::sync::Arc;

use egui_kittest::kittest::Queryable;
use pandora_i18n::Lang;
use pandora_i18n::keys::ui;
use pandora_model::{
    BadgeKind, EventId, MessageKey, ModelId, Original, PropertyKey, Provenance, Quantity, Unit,
    keys,
};
use pandora_ui::UiCommand;
use pandora_ui::panels::inspector;
use support::{Scene, catalog};

const SOLAR_LUMINOSITY_W: f64 = 3.828e26;
const SUN_TEMPERATURE_K: f64 = 5_772.0;

fn modified(rule: Provenance) -> Provenance {
    Provenance::Modified {
        event: EventId(4),
        original: Arc::new(Original::Quantity(Quantity {
            value_si: 1.0,
            unit: Unit::Kg,
            provenance: Provenance::Created { event: EventId(1) },
        })),
        rule: Some(Box::new(rule)),
    }
}

fn law() -> Provenance {
    Provenance::Derived {
        model: ModelId("eker-2018-mass-luminosity".to_owned()),
        inputs: Vec::new(),
    }
}

fn speculative() -> Provenance {
    Provenance::Speculative {
        model: ModelId("eker-2018-mass-luminosity".to_owned()),
        reason: MessageKey::from_static("provenance-reason-star-mass-out-of-range"),
    }
}

fn star_scene(provenance: &Provenance) -> (Scene, pandora_model::ObjectId) {
    let mut scene = Scene::reference();
    let sun = scene
        .objects
        .iter()
        .find(|o| o.name == "Sun")
        .expect("Soleil")
        .id;
    for (key, value, unit) in [
        (keys::LUMINOSITY, SOLAR_LUMINOSITY_W, Unit::W),
        (keys::EFFECTIVE_TEMPERATURE, SUN_TEMPERATURE_K, Unit::K),
    ] {
        scene.objects = scene
            .objects
            .with_property(
                sun,
                PropertyKey::new(key),
                Quantity {
                    value_si: value,
                    unit,
                    provenance: provenance.clone(),
                },
                &scene.categories,
            )
            .expect("propriété");
    }
    (scene, sun)
}

#[test]
fn ef18_star_rows_show_luminosity_and_temperature() {
    let (scene, sun) = star_scene(&modified(law()));
    for lang in [Lang::En, Lang::Fr] {
        let c = catalog(lang);
        let model = inspector::rows(&scene.view_of(sun), &c).expect("panneau");
        let find = |label: &str| {
            model
                .rows
                .iter()
                .find(|r| r.label == label)
                .unwrap_or_else(|| panic!("ligne {label}"))
        };
        let l = find(&c.tr(ui::ROW_LUMINOSITY, &[]));
        assert!(l.value.contains("W"), "{}", l.value);
        assert!(
            l.value.contains("3.828") || l.value.contains("3,828"),
            "{}",
            l.value
        );
        assert!(
            l.detail.contains("1.000 L☉") || l.detail.contains("1,000 L☉"),
            "L☉ dans le détail : {}",
            l.detail
        );
        assert_eq!(l.kind, BadgeKind::Modified);
        assert_eq!(l.badge, c.tr(ui::BADGE_MODIFIED, &[]));
        assert!(l.detail.contains('4'), "événement 4 : {}", l.detail);
        let t = find(&c.tr(ui::ROW_TEMPERATURE, &[]));
        assert!(t.value.ends_with(" K"), "{}", t.value);
        assert!(!t.badge.is_empty() && !t.detail.is_empty());
    }
}

#[test]
fn the_sun_at_launch_has_no_luminosity_or_temperature_row() {
    let scene = Scene::reference();
    let sun = scene
        .objects
        .iter()
        .find(|o| o.name == "Sun")
        .expect("Soleil")
        .id;
    let c = catalog(Lang::En);
    let model = inspector::rows(&scene.view_of(sun), &c).expect("panneau");
    assert_eq!(model.rows.len(), 5);
}

#[test]
fn ef19_extrapolated_values_are_speculative_out_of_domain() {
    let (scene, sun) = star_scene(&speculative());
    for (lang, reason, badge) in [
        (Lang::En, "0.179 to 31", "Speculative"),
        (Lang::Fr, "0,179 à 31", "Spéculatif"),
    ] {
        let c = catalog(lang);
        let model = inspector::rows(&scene.view_of(sun), &c).expect("panneau");
        let l = model
            .rows
            .iter()
            .find(|r| r.label == c.tr(ui::ROW_LUMINOSITY, &[]))
            .expect("luminosité");
        assert_eq!(l.kind, BadgeKind::Speculative);
        assert_eq!(l.badge, badge);
        assert!(l.detail.contains(reason), "{}", l.detail);
        assert!(!l.detail.contains('⟦'));
    }
}

#[test]
fn inspector_buttons_open_prefilled_forms() {
    let scene = Scene::reference();
    let earth = scene.earth();
    let mut h = kit::harness(&scene, Some(earth), |_| {});
    h.get_by_label("Change…").click();
    h.run();
    assert!(
        h.query_by_label("Change Earth").is_some(),
        "formulaire de la Terre"
    );
    // « Aller » : le temps était en marche, le formulaire met la pause (D76).
    assert!(h.state().commands.contains(&UiCommand::Pause(true)));

    let mut h = kit::harness(&scene, Some(earth), |_| {});
    h.get_by_label("Remove…").click();
    h.run();
    assert!(h.query_by_label("Remove Earth").is_some());

    let mut h = kit::harness(&scene, Some(earth), |_| {});
    h.get_by_label("Aim at this body…").click();
    h.run();
    assert!(h.query_by_label("Launch a body (target: Earth)").is_some());
}

#[test]
fn ef20_a_removed_body_leaves_the_selection() {
    let scene = Scene::reference();
    let earth = scene.earth();
    let mut gone = Scene::reference();
    gone.objects = gone.objects.without(earth).expect("retiré");
    let mut h = kit::harness(&gone, Some(earth), |_| {});
    h.run();
    assert!(
        h.state().commands.contains(&UiCommand::Select(None)),
        "{:?}",
        h.state().commands
    );
    // Objet présent : la sélection reste.
    let mut h = kit::harness(&scene, Some(earth), |_| {});
    h.run();
    assert!(!h.state().commands.contains(&UiCommand::Select(None)));
}
