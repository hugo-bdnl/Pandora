//! EF-39 : la saisie d'un visiteur est contrôlée à la frontière, avec un message qui nomme le champ, en français et en
//! anglais ; le préréglage remplit le côté du passage et laisse la date.

#[allow(dead_code)]
mod support;

use pandora_i18n::{Catalog, Lang};
use pandora_ui::creator::aid::visitor::PRESETS;
use pandora_ui::panels::event_form::visitor::{VisitorState, parse};
use pandora_ui::{DateInput, EventLimits, UiView};
use support::Scene;

fn catalog(lang: Lang) -> Catalog {
    Catalog::new(lang).expect("catalogue")
}

fn a_date(_: &str) -> DateInput {
    DateInput::Tdb(0.0)
}

/// La scène, avec les bornes et une lecture de date utilisables.
fn scene() -> Scene {
    let mut scene = Scene::reference();
    scene.events.limits = EventLimits {
        name_max_chars: 64,
        position_max_m: 1.0e15,
        speed_max_m_per_s: 2.9e7,
        ..EventLimits::default()
    };
    scene
}

fn view(scene: &Scene) -> UiView<'_> {
    UiView {
        tdb_of_text: a_date,
        ..scene.view(None, None, true)
    }
}

fn message(state: &VisitorState, scene: &Scene, lang: Lang) -> String {
    parse(state, &view(scene))
        .expect_err("refus")
        .message(&catalog(lang))
        .replace(['\u{2068}', '\u{2069}'], "")
}

#[test]
fn a_preset_fills_the_side_and_leaves_the_date_and_the_name() {
    let scene = scene();
    let view = view(&scene);
    let fr = catalog(Lang::Fr);
    let mut state = VisitorState::new(&view, &fr);
    let (date, name) = (state.passage.clone(), state.name.clone());
    assert_eq!(state.side, "0");
    state.apply_preset(&PRESETS[0], Lang::Fr);
    assert_eq!(
        (state.side.as_str(), state.v_inf.as_str()),
        ("171,5", "26,39")
    );
    assert_eq!((state.passage.clone(), state.name.clone()), (date, name));
}

#[test]
fn each_field_refuses_a_bad_value_with_its_name() {
    let scene = scene();
    let view = view(&scene);
    let fresh = VisitorState::new(&view, &catalog(Lang::En));
    type Edit = fn(&mut VisitorState);
    let cases: [(Edit, &str, &str); 7] = [
        (
            |s| s.v_inf = "abc".into(),
            "Arrival speed: enter a number.",
            "Vitesse d'arrivée : saisissez un nombre.",
        ),
        (
            |s| s.v_inf = "0,5".into(),
            "Too slow: the object would stay bound to the Sun. Minimum arrival speed: 1 km/s.",
            "Trop lent : l'objet resterait lié au Soleil. Vitesse d'arrivée minimale : 1 km/s.",
        ),
        (
            |s| s.periapsis = "-1".into(),
            "Minimum distance to the Sun: a value above zero is needed.",
            "Distance minimale au Soleil : une valeur supérieure à zéro est nécessaire.",
        ),
        (
            |s| s.latitude = "91".into(),
            "Source latitude: between −90° and 90°.",
            "Latitude de provenance : entre −90° et 90°.",
        ),
        (
            |s| s.diameter = "NaN".into(),
            "Diameter: enter a number.",
            "Diamètre : saisissez un nombre.",
        ),
        (
            |s| s.density = "0".into(),
            "Density: a value above zero is needed.",
            "Masse volumique : une valeur supérieure à zéro est nécessaire.",
        ),
        (
            |s| s.side = "inf".into(),
            "Side of the flyby: enter a number.",
            "Côté du passage : saisissez un nombre.",
        ),
    ];
    for (edit, en, fr) in cases {
        let mut state = fresh.clone();
        edit(&mut state);
        assert_eq!(message(&state, &scene, Lang::En), en);
        assert_eq!(message(&state, &scene, Lang::Fr), fr);
    }
}
