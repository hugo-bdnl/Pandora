//! CA-73, EF-10 : valeurs, unités et marque d'approximation du panneau du corps (lot U2c, c7 à c9).

#[allow(dead_code)]
mod support;

use pandora_i18n::keys::ui;
use pandora_i18n::{Catalog, Lang};
use pandora_model::{PropertyKey, keys};
use pandora_ui::format::{DisplayUnit, format_value};
use pandora_ui::panels::inspector;
use support::{G, Scene, catalog};

const NAME: usize = 0;
const MASS: usize = 1;
const RADIUS: usize = 2;
const SPEED: usize = 3;
const DISTANCE: usize = 4;
const AU_M: f64 = 149_597_870_700.0;

fn id_named(scene: &Scene, name: &str) -> pandora_model::ObjectId {
    scene
        .objects
        .iter()
        .find(|o| o.name == name)
        .expect("corps")
        .id
}

#[test]
fn ca73_panel_shows_name_mass_radius_speed_and_distance_with_units() {
    let scene = Scene::reference();
    let earth = scene.earth();
    let c = catalog(Lang::En);
    let model = inspector::rows(&scene.view_of(earth), &c).expect("panneau");
    assert_eq!(model.rows[NAME].value, "Earth");
    assert_eq!(model.category, "Planet");
    assert!(
        model.rows[MASS].value.ends_with(" kg"),
        "{:?}",
        model.rows[MASS]
    );
    assert!(model.rows[RADIUS].value.ends_with(" km"));
    assert!(model.rows[SPEED].value.ends_with(" km/s"));
    assert!(model.rows[DISTANCE].value.ends_with(" au"));
    assert_eq!(model.rows[MASS].label, c.tr(ui::ROW_MASS, &[]));
    assert_eq!(model.rows[DISTANCE].label, c.tr(ui::ROW_DISTANCE_SUN, &[]));
    let gm =
        scene.objects.get(earth).expect("Terre").properties[&PropertyKey::new(keys::GM)].value_si;
    let mass = model.rows[MASS].value_si.expect("masse");
    assert!(((mass - gm / G) / (gm / G)).abs() <= f64::EPSILON);
    assert!(
        model.rows[MASS].detail.contains("6.67430"),
        "{}",
        model.rows[MASS].detail
    );
    // Terre : vitesse héliocentrique voisine de 29,8 km/s, distance voisine de 0,983 au (J2000).
    let speed = model.rows[SPEED].value_si.expect("vitesse");
    assert!((29_000.0..30_500.0).contains(&speed), "{speed}");
    let distance = model.rows[DISTANCE].value_si.expect("distance");
    assert!((0.97..0.99).contains(&(distance / AU_M)));
    assert!(
        model.rows[DISTANCE].detail.contains(" km"),
        "{}",
        model.rows[DISTANCE].detail
    );
}

#[test]
fn the_french_panel_uses_french_names_and_units() {
    let scene = Scene::reference();
    let c = catalog(Lang::Fr);
    let saturn = id_named(&scene, "Saturn");
    let model = inspector::rows(&scene.view_of(saturn), &c).expect("panneau");
    assert_eq!(model.rows[NAME].value, "Saturne");
    assert_eq!(model.category, "Planète");
}

#[test]
fn mars_to_pluto_show_the_system_mass_and_the_others_the_mass() {
    let scene = Scene::reference();
    let c: Catalog = catalog(Lang::En);
    for name in ["Mars", "Jupiter", "Saturn", "Uranus", "Neptune", "Pluto"] {
        let model = inspector::rows(&scene.view_of(id_named(&scene, name)), &c).expect("panneau");
        assert_eq!(
            model.rows[MASS].label,
            c.tr(ui::ROW_MASS_SYSTEM, &[]),
            "{name}"
        );
        assert!(model.rows[MASS].detail.contains("moons"), "{name}");
    }
    for name in [
        "Sun", "Mercury", "Venus", "Earth", "Moon", "Ceres", "Pallas", "Vesta",
    ] {
        let model = inspector::rows(&scene.view_of(id_named(&scene, name)), &c).expect("panneau");
        assert_eq!(model.rows[MASS].label, c.tr(ui::ROW_MASS, &[]), "{name}");
    }
}

#[test]
fn numbers_follow_the_language() {
    let kg = DisplayUnit::Kg;
    assert_eq!(format_value(5.972e24, kg, Lang::Fr), "5,972 × 10²⁴ kg");
    assert_eq!(format_value(5.972e24, kg, Lang::En), "5.972 × 10²⁴ kg");
    let km = DisplayUnit::Km;
    assert_eq!(format_value(6_371_000.0, km, Lang::Fr), "6\u{202f}371,0 km");
    assert_eq!(format_value(6_371_000.0, km, Lang::En), "6,371.0 km");
    let speed = DisplayUnit::KmPerS;
    assert_eq!(format_value(29_784.0, speed, Lang::En), "29.784 km/s");
    assert_eq!(format_value(29_784.0, speed, Lang::Fr), "29,784 km/s");
    let au = DisplayUnit::Au;
    assert_eq!(format_value(AU_M, au, Lang::En), "1.00000 au");
    assert_eq!(format_value(4.0 * AU_M, au, Lang::Fr), "4,00000 au");
    assert_eq!(format_value(1e-11, kg, Lang::En), "1.000 × 10⁻¹¹ kg");
    assert_eq!(format_value(9.9996e3, kg, Lang::En), "1.000 × 10⁴ kg");
    assert_eq!(format_value(0.0, kg, Lang::En), "0.000 × 10⁰ kg");
    for unit in [kg, km, au, speed] {
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(format_value(bad, unit, Lang::En), "—");
        }
    }
}

#[test]
fn an_approximate_state_is_marked() {
    let scene = Scene::reference();
    let earth = scene.earth();
    let c = catalog(Lang::En);
    let state = scene.states.get(&earth);
    let approx = inspector::rows(&scene.view(Some(earth), state, false), &c).expect("panneau");
    assert!(
        approx.rows[SPEED].value.starts_with('≈'),
        "{:?}",
        approx.rows[SPEED]
    );
    assert!(approx.rows[DISTANCE].value.starts_with('≈'));
    assert_eq!(approx.approximate, Some(c.tr(ui::STATE_APPROXIMATE, &[])));
    let exact = inspector::rows(&scene.view(Some(earth), state, true), &c).expect("panneau");
    assert!(!exact.rows[SPEED].value.contains('≈'));
    assert_eq!(exact.approximate, None);
}

#[test]
fn a_missing_state_shows_dashes_but_still_five_rows_with_badges() {
    let scene = Scene::reference();
    let earth = scene.earth();
    let c = catalog(Lang::En);
    let model = inspector::rows(&scene.view(Some(earth), None, true), &c).expect("panneau");
    assert_eq!(model.rows.len(), 5);
    assert_eq!(model.rows[SPEED].value, "—");
    assert_eq!(model.rows[DISTANCE].value, "—");
    assert!(
        model
            .rows
            .iter()
            .all(|r| !r.badge.is_empty() && !r.detail.is_empty())
    );
}

#[test]
fn no_selection_or_unknown_object_gives_no_panel() {
    let scene = Scene::reference();
    let c = catalog(Lang::En);
    assert!(inspector::rows(&scene.view(None, None, true), &c).is_none());
    let unknown = pandora_model::ObjectId(999_999);
    assert!(inspector::rows(&scene.view(Some(unknown), None, true), &c).is_none());
}

fn region_row(scene: &Scene, lang: Lang) -> String {
    let c = catalog(lang);
    inspector::rows(&scene.view_of(scene.earth()), &c)
        .expect("panneau")
        .region
}

fn scene_in_region(name: &str) -> Scene {
    let mut scene = Scene::reference();
    scene.regions[0].name = name.to_owned();
    scene
}

#[test]
fn ef10_the_region_row_shows_a_translated_name_not_the_raw_identifier() {
    let scene = scene_in_region("solar-system");
    assert_eq!(region_row(&scene, Lang::En), "Solar system");
    assert_eq!(region_row(&scene, Lang::Fr), "Système solaire");
}

#[test]
fn ef10_an_unknown_region_falls_back_to_its_identifier_without_a_placeholder() {
    let scene = scene_in_region("andromeda-x");
    for lang in [Lang::En, Lang::Fr] {
        let text = region_row(&scene, lang);
        assert_eq!(text, "andromeda-x");
        assert!(!text.contains('⟦'));
    }
}
