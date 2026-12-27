//! E2.1, lot 3b : l'aide à la création (CA-203 à CA-207). Les valeurs, noms et phrases du code sont comparés à ceux de
//! `docs/physics/exemples-astres.md`, seule source.

#[allow(dead_code)]
mod support;

#[allow(dead_code)]
#[path = "support/creator.rs"]
mod creator;

use creator::{answer, catalog, scene, state, state_mut};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use pandora_i18n::keys::aid as tx;
use pandora_i18n::{Arg, Lang};
use pandora_ui::creator::aid::sentence::{self, PlanetValues, StarValues};
use pandora_ui::creator::aid::{self, AidKind, PresetValues, data, slider};
use pandora_ui::creator::{CreatorKind, HostFeed};
use pandora_ui::panels::event_form::modify;
use pandora_ui::panels::event_form::number::{mass_text, parse_number};
use pandora_ui::panels::event_form::spawn::{self, SmallBody, SpawnState};
use pandora_ui::panels::event_form::{self, Form, FormRequest, FormState, request_open};
use support::Scene;

const DOC: &str = include_str!("../../../docs/physics/exemples-astres.md");
const SIZE: egui::Vec2 = egui::Vec2::new(1536.0, 864.0);

/// Cellules d'une ligne de tableau, sans le gras.
fn cells(line: &str) -> Vec<String> {
    line.trim()
        .trim_matches('|')
        .split('|')
        .map(|c| c.replace("**", "").trim().to_owned())
        .collect()
}

fn section(start: &str, end: &str) -> &'static str {
    let from = DOC.find(start).expect("début de section");
    let to = DOC[from..].find(end).expect("fin de section");
    &DOC[from..from + to]
}

/// Lignes de données d'un tableau de la section.
fn rows(start: &str, end: &str) -> Vec<Vec<String>> {
    section(start, end)
        .lines()
        .filter(|l| l.starts_with('|'))
        .skip(2)
        .map(cells)
        .collect()
}

/// « 7,327 × 10¹⁰ », « 1 » ou « 13,3 ».
fn doc_number(text: &str) -> f64 {
    let plain: String = text.chars().filter(|c| *c != ' ').collect();
    parse_number(&plain).unwrap_or_else(|| panic!("nombre du document : {text}"))
}

#[test]
fn ca203_presets_carry_the_names_and_values_of_the_document() {
    let fr = catalog(Lang::Fr);
    let en = catalog(Lang::En);
    for (kind, start, end) in [
        (AidKind::Star, "### 1.1", "### 1.2"),
        (AidKind::Planet, "### 1.2", "### 1.3"),
        (AidKind::Asteroid, "### 1.3", "### 1.4"),
        (AidKind::Meteor, "### 1.4", "### 1.5"),
    ] {
        let rows = rows(start, end);
        let presets = kind.presets();
        assert_eq!(rows.len(), presets.len(), "{kind:?}");
        assert!((3..=6).contains(&presets.len()));
        for (row, preset) in rows.iter().zip(presets) {
            assert_eq!(fr.tr(preset.name_key, &[]), row[0], "{kind:?}");
            assert_eq!(en.tr(preset.name_key, &[]), row[1], "{kind:?}");
            match preset.values {
                PresetValues::Star { mass_solar } => assert_eq!(mass_solar, doc_number(&row[2])),
                PresetValues::Planet {
                    mass_earths,
                    ice,
                    gas,
                } => {
                    assert_eq!(mass_earths, doc_number(&row[2]));
                    let parts: Vec<f64> = row[3].split(';').map(doc_number).collect();
                    assert_eq!([ice, gas], [parts[1], parts[2]], "{}", row[0]);
                }
                PresetValues::Small { mass_kg, radius } => {
                    assert_eq!(mass_kg, doc_number(&row[2]), "{}", row[0]);
                    assert_eq!(radius, doc_number(&row[3]), "{}", row[0]);
                }
            }
        }
    }
}

#[test]
fn ca205_the_sentences_are_word_for_word_those_of_the_document() {
    let keys: [(&str, &str); 29] = [
        ("E-0", tx::STAR_USER),
        ("E-1", tx::STAR_BROWN_DWARF),
        ("E-2", tx::STAR_TOO_MASSIVE),
        ("E-M", tx::STAR_M),
        ("E-K", tx::STAR_K),
        ("E-G", tx::STAR_G),
        ("E-F", tx::STAR_F),
        ("E-A", tx::STAR_A),
        ("E-B", tx::STAR_B),
        ("E-O", tx::STAR_O),
        ("P-0", tx::PLANET_USER),
        ("P-2", tx::PLANET_BROWN_DWARF),
        ("P-1", tx::PLANET_EXTRAPOLATED),
        ("P-GG", tx::PLANET_GAS_GIANT),
        ("P-GL", tx::PLANET_ICE_GIANT),
        ("P-EG", tx::PLANET_ENVELOPE),
        ("P-I", tx::PLANET_ICY),
        ("P-RI", tx::PLANET_ROCK_ICE),
        ("P-T", tx::PLANET_TERRESTRIAL),
        ("P-ST", tx::PLANET_SUPER_EARTH),
        ("P-RM", tx::PLANET_MASSIVE_ROCK),
        ("I-1", tx::BODY_UNKNOWN),
        ("I-M", tx::BODY_METAL),
        ("I-a", tx::BODY_METEOROID),
        ("I-b", tx::BODY_DISINTEGRATES),
        ("I-c", tx::BODY_AIRBURST),
        ("I-d", tx::BODY_LOCAL),
        ("I-e", tx::BODY_REGION),
        ("I-f", tx::BODY_WORLDWIDE),
    ];
    let args = [
        ("d", Arg::Str("{ D }")),
        ("c", Arg::Str("{ C }")),
        ("l", Arg::Str("{ L }")),
        ("g", Arg::Str("{ g }")),
    ];
    let table: Vec<Vec<String>> = section("## 3. Phrases", "## 4.")
        .lines()
        .filter(|l| l.starts_with("| **"))
        .map(cells)
        .collect();
    assert_eq!(table.len(), keys.len() + 1, "I-g comprise");
    let all = keys.into_iter().chain([("I-g", tx::BODY_EXTINCTION)]);
    for (id, key) in all {
        let row = table.iter().find(|r| r[0] == id).expect(id);
        assert_eq!(catalog(Lang::Fr).tr(key, &args), row[2], "{id} FR");
        assert_eq!(catalog(Lang::En).tr(key, &args), row[3], "{id} EN");
    }
    let words: Vec<&str> = section("- **Pandora ne simule pas", "## 4.")
        .split_whitespace()
        .collect();
    let note = words.join(" ");
    for lang in [Lang::Fr, Lang::En] {
        assert!(note.contains(&catalog(lang).tr(tx::NO_ATMOSPHERE, &[])));
    }
}

#[test]
fn ca205_star_sentences_switch_at_the_bounds() {
    let at = |mass_solar, temperature_k| {
        sentence::star(StarValues {
            mass_solar,
            temperature_k,
            unlocked: false,
        })
    };
    assert_eq!(at(0.074, 2_000.0), tx::STAR_BROWN_DWARF);
    assert_eq!(at(0.075, 2_000.0), tx::STAR_M);
    assert_eq!(at(31.0, 40_000.0), tx::STAR_O);
    assert_eq!(at(31.1, 40_000.0), tx::STAR_TOO_MASSIVE);
    for (limit, below, from) in [
        (3_890.0, tx::STAR_M, tx::STAR_K),
        (5_325.0, tx::STAR_K, tx::STAR_G),
        (5_960.0, tx::STAR_G, tx::STAR_F),
        (7_310.0, tx::STAR_F, tx::STAR_A),
        (10_050.0, tx::STAR_A, tx::STAR_B),
        (31_650.0, tx::STAR_B, tx::STAR_O),
    ] {
        assert_eq!(at(1.0, limit - 0.5), below);
        assert_eq!(at(1.0, limit), from);
    }
    let unlocked = StarValues {
        mass_solar: 0.01,
        temperature_k: 5_000.0,
        unlocked: true,
    };
    assert_eq!(sentence::star(unlocked), tx::STAR_USER);
}

#[test]
fn ca205_planet_sentences_switch_at_the_bounds() {
    let plain = PlanetValues {
        mass_earths: 1.0,
        ice: 0.0,
        gas: 0.0,
        radius_unlocked: false,
        radius_extrapolated: false,
    };
    let at = |mass_earths, ice, gas| {
        sentence::planet(PlanetValues {
            mass_earths,
            ice,
            gas,
            ..plain
        })
    };
    assert_eq!(at(1.999, 0.0, 0.0), tx::PLANET_TERRESTRIAL);
    assert_eq!(at(2.0, 0.0, 0.0), tx::PLANET_SUPER_EARTH);
    assert_eq!(at(10.0, 0.0, 0.0), tx::PLANET_SUPER_EARTH);
    assert_eq!(at(10.01, 0.0, 0.0), tx::PLANET_MASSIVE_ROCK);
    assert_eq!(at(1.0, 0.05, 0.0), tx::PLANET_ROCK_ICE);
    assert_eq!(at(1.0, 0.5, 0.0), tx::PLANET_ICY);
    assert_eq!(at(10.0, 0.5, 0.01), tx::PLANET_ICE_GIANT);
    assert_eq!(at(9.9, 0.5, 0.01), tx::PLANET_ENVELOPE);
    assert_eq!(at(17.15, 0.44, 0.1), tx::PLANET_ENVELOPE);
    assert_eq!(at(95.0, 0.1, 0.5), tx::PLANET_GAS_GIANT);
    assert_eq!(at(4_132.0, 0.0, 0.0), tx::PLANET_BROWN_DWARF);
    let extrapolated = PlanetValues {
        radius_extrapolated: true,
        ..plain
    };
    assert_eq!(sentence::planet(extrapolated), tx::PLANET_EXTRAPOLATED);
    let unlocked = PlanetValues {
        radius_unlocked: true,
        ..extrapolated
    };
    assert_eq!(sentence::planet(unlocked), tx::PLANET_USER);
}

#[test]
fn ca205_small_body_sentences_switch_at_the_bounds() {
    let key = |d, rho| sentence::small(d, rho).key;
    for (bound, below, from) in [
        (1.0, tx::BODY_METEOROID, tx::BODY_DISINTEGRATES),
        (10.0, tx::BODY_DISINTEGRATES, tx::BODY_AIRBURST),
        (25.0, tx::BODY_AIRBURST, tx::BODY_LOCAL),
        (140.0, tx::BODY_LOCAL, tx::BODY_REGION),
        (1_000.0, tx::BODY_REGION, tx::BODY_WORLDWIDE),
        (10_000.0, tx::BODY_WORLDWIDE, tx::BODY_EXTINCTION),
    ] {
        assert_eq!(key(bound * 0.999, 2_500.0), below);
        assert_eq!(key(bound, 2_500.0), from);
    }
    assert_eq!(key(1.0e6, 2_500.0), tx::BODY_EXTINCTION);
    assert_eq!(key(1.001e6, 2_500.0), tx::BODY_UNKNOWN);
    assert_eq!(key(50.0, 999.0), tx::BODY_UNKNOWN);
    assert_eq!(key(50.0, 5_000.0), tx::BODY_UNKNOWN);
    assert_eq!(key(29.0, 7_853.0), tx::BODY_UNKNOWN);
    assert_eq!(key(30.0, 7_853.0), tx::BODY_METAL);
    assert_eq!(key(140.0, 7_853.0), tx::BODY_REGION);
    assert!(sentence::small(19.0, 3_341.0).atmosphere_note);
    assert!(sentence::small(50.0, 7_853.0).atmosphere_note);
    assert!(!sentence::small(484.0, 1_231.0).atmosphere_note);
}

#[test]
fn ca204_both_shapes_share_one_scale_and_nothing_is_enlarged() {
    for (body_m, expected) in [
        (4.1, 12.0),
        (65.0, 105.0),
        (484.0, 330.0),
        (16_840.0, 8_849.0),
        (522_770.0, 183_000.0),
        (939_400.0, 3_474_800.0),
    ] {
        let reference = data::small_landmark(body_m);
        assert_eq!(reference.size_m, expected, "{body_m}");
        let (body, other) = aid::scaled(body_m, reference);
        let ratio = f64::from(body / other) / (body_m / reference.size_m);
        assert!((ratio - 1.0).abs() < 0.01, "{body_m}: {ratio}");
        let (wide, tall) = reference.shape.extent();
        let widest = f64::from(body).max(wide * f64::from(other));
        let tallest = f64::from(body).max(tall * f64::from(other));
        assert!(widest <= f64::from(aid::COLUMN_WIDTH) + 0.01);
        assert!(tallest <= f64::from(aid::SHAPE_HEIGHT) + 0.01);
    }
    // Les seuils entre repères sont leurs moyennes géométriques (§ 2).
    assert_eq!(data::small_landmark(35.4).size_m, 12.0);
    assert_eq!(data::small_landmark(35.6).size_m, 105.0);
    let c = catalog(Lang::Fr);
    let none = aid::Colours::default();
    let tiny = aid::compare("X", 1.0e6, data::SUN, none, &c).expect("comparaison");
    assert!(tiny.body_px < 1.0, "jamais grossi : {}", tiny.body_px);
    assert!(tiny.too_small.iter().any(|l| l.contains("trop petit")));
    let jupiter = aid::compare("Alpha", 139_820_000.0, data::EARTH, none, &c).expect("comparaison");
    assert_eq!(jupiter.body.0, "Alpha");
    assert_eq!(jupiter.reference.0, "Terre");
    assert_eq!(jupiter.ratio, "11 fois le diamètre de la Terre");
    assert!(jupiter.earth && jupiter.too_small.is_empty());
}

/// Un nombre rond garde ses zéros : « 330 m », pas « 33 m ».
#[test]
fn round_numbers_keep_their_zeros() {
    for (value, digits, text) in [
        (330.0, 5, "330"),
        (10.0, 4, "10"),
        (100.0, 5, "100"),
        (20.0, 3, "20"),
        (0.5, 3, "0,5"),
        (1.25, 5, "1,25"),
    ] {
        assert_eq!(aid::number(value, digits, Lang::Fr), text);
    }
    let c = catalog(Lang::Fr);
    let sizes: Vec<String> = [4.1, 65.0, 484.0, 16_840.0, 522_770.0, 939_400.0]
        .map(|d| {
            let r = data::small_landmark(d);
            let shown = aid::compare("X", d, r, aid::Colours::default(), &c);
            shown
                .expect("comparaison")
                .reference
                .1
                .replace(|x: char| x.is_whitespace(), " ")
        })
        .to_vec();
    assert_eq!(
        sizes,
        ["12 m", "105 m", "330 m", "8 849 m", "183 km", "3 474,8 km"]
    );
}

#[test]
fn the_slider_is_logarithmic_within_the_bounds_of_the_document() {
    for bounds in [data::STAR_SLIDER, data::METEOR_SLIDER] {
        assert_eq!(slider::value(0.0, bounds), bounds.0);
        assert_eq!(slider::value(1.0, bounds), bounds.1);
        assert_eq!(slider::position(bounds.0 / 10.0, bounds), 0.0);
        assert_eq!(slider::position(bounds.1 * 10.0, bounds), 1.0);
    }
    assert_eq!(slider::value(0.5, data::METEOR_SLIDER), 10.0);
    assert_eq!(data::STAR_SLIDER, (0.179, 31.0));
    assert_eq!(data::ASTEROID_SLIDER, (100.0, 1.0e6));
    assert_eq!(data::planet_slider(0.0), (0.01, 100.0));
    assert_eq!(data::planet_slider(0.000_05), (0.01, 100.0));
    assert_eq!(data::planet_slider(0.2), (1.0, 125.0));
    assert_eq!(data::planet_slider(0.75), (20.0, 400.0));
    assert_eq!(data::planet_slider(1.0), (20.0, 3_594.0));
}

#[test]
fn masses_read_plainly_and_the_old_format_is_still_accepted() {
    assert_eq!(mass_text(83_000.0), "83000");
    assert_eq!(mass_text(7.327e10), "7.327 × 10¹⁰");
    assert_eq!(mass_text(1.2e7), "1.2 × 10⁷");
    for text in ["7,327 × 10¹⁰", "7.327×10^10", "7,327e10"] {
        assert_eq!(parse_number(text), Some(7.327e10), "{text}");
    }
    for text in ["1×10", "×10³", "1e3×10²", "1×10a"] {
        assert_eq!(parse_number(text), None, "{text}");
    }
}

fn window(scene: &Scene, request: FormRequest, lang: Lang) -> Harness<'_, FormState> {
    let mut asked = false;
    let catalog = catalog(lang);
    let mut harness = Harness::builder().with_size(SIZE).build_ui_state(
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

fn small_state(form: &FormState) -> &SpawnState {
    match form.form() {
        Some(Form::Spawn(state)) => state,
        other => panic!("formulaire de petit corps attendu : {other:?}"),
    }
}

/// Clic à l'abscisse `x` (de 0 à 1) du curseur, à la souris.
fn click_slider(harness: &mut Harness<'_, FormState>, label: &str, x: f32) {
    let rect = harness.get_by_label(label).rect();
    let at = egui::pos2(rect.left() + rect.width() * x, rect.center().y);
    harness.hover_at(at);
    harness.drag_at(at);
    harness.drop_at(at);
    harness.run();
}

#[test]
fn ca206_stars_and_planets_are_chosen_and_adjusted_without_typing() {
    let scene = scene();
    for (lang, kind, preset, mass_slider) in [
        (
            Lang::Fr,
            CreatorKind::Star,
            "Type A · Sirius A",
            "Curseur de masse",
        ),
        (
            Lang::En,
            CreatorKind::Planet,
            "Gas giant · Saturn",
            "Mass slider",
        ),
    ] {
        let mut harness = window(&scene, FormRequest::Create(kind), lang);
        let name = state(harness.state()).name.clone();
        harness.get_by_label(preset).click();
        harness.run();
        let got = state(harness.state());
        assert_eq!(got.name, name, "le nom de l'astre réel ne remplace rien");
        if kind == CreatorKind::Star {
            assert_eq!(got.mass, "2,063");
        } else {
            assert_eq!(
                (got.mass.as_str(), got.ice.as_str(), got.gas.as_str()),
                ("95.16", "13", "73.7")
            );
        }
        // Essentiel visible sans défiler : au-dessus des boutons, dans la zone de saisie (486 points).
        for label in [preset, mass_slider] {
            let rect = harness.get_by_label(label).rect();
            assert!(rect.bottom() < 52.0 + 530.0, "{label} {rect:?}");
        }
        let before = state(harness.state()).mass.clone();
        click_slider(&mut harness, mass_slider, 0.25);
        assert_ne!(state(harness.state()).mass, before);
    }
}

#[test]
fn ca206_small_bodies_are_chosen_and_adjusted_without_typing() {
    let scene = scene();
    for (lang, body, preset, label, wanted) in [
        (
            Lang::Fr,
            SmallBody::Asteroid,
            "Géocroiseur · Bennu",
            "Curseur de diamètre",
            ("7,327 × 10¹⁰", "0,24222"),
        ),
        (
            Lang::En,
            SmallBody::Meteor,
            "Bolide · Chelyabinsk",
            "Diameter slider",
            ("1.2 × 10⁷", "9.5"),
        ),
    ] {
        let mut harness = window(&scene, FormRequest::Spawn(body), lang);
        let name = small_state(harness.state()).name.clone();
        harness.get_by_label(preset).click();
        harness.run();
        let got = small_state(harness.state());
        assert_eq!((got.mass.as_str(), got.radius.as_str()), wanted);
        assert_eq!(got.name, name);
        for label in [preset, label] {
            let rect = harness.get_by_label(label).rect();
            assert!(rect.bottom() < 52.0 + 530.0, "{label} {rect:?}");
        }
        let density = |s: &SpawnState| {
            let radius = parse_number(&s.radius).expect("rayon");
            parse_number(&s.mass).expect("masse") / (radius * radius * radius)
        };
        let before = (got.radius.clone(), density(got));
        click_slider(&mut harness, label, 0.3);
        let after = small_state(harness.state());
        assert_ne!(after.radius, before.0);
        assert!((density(after) / before.1 - 1.0).abs() < 0.01);
    }
}

#[test]
fn ca207_an_untouched_preset_sends_what_typing_the_same_values_sends() {
    let scene = scene();
    for (request, preset, typed_mass, typed_radius) in [
        (
            FormRequest::Spawn(SmallBody::Asteroid),
            "Near-Earth asteroid · Bennu",
            "7.327e10",
            "0.24222",
        ),
        (
            FormRequest::Spawn(SmallBody::Meteor),
            "Iron meteorite · Canyon Diablo",
            "514000000",
            "25",
        ),
    ] {
        let mut harness = window(&scene, request, Lang::En);
        harness.get_by_label(preset).click();
        harness.run();
        let view = scene.view(None, None, true);
        let chosen = small_state(harness.state()).clone();
        let mut typed = chosen.clone();
        typed.mass = typed_mass.to_owned();
        typed.radius = typed_radius.to_owned();
        assert_eq!(
            spawn::submission(&chosen, &view).expect("préréglage"),
            spawn::submission(&typed, &view).expect("saisie")
        );
    }
    let mut harness = window(&scene, FormRequest::Create(CreatorKind::Planet), Lang::En);
    harness.get_by_label("Ice giant · Neptune").click();
    harness.run();
    let chosen = state(harness.state())
        .draft()
        .expect("saisie")
        .payload
        .clone();
    let view = scene.view(None, None, true);
    let form = harness.state_mut();
    let fields = state_mut(form);
    (fields.mass, fields.ice, fields.gas) = ("17.15".into(), "65".into(), "10".into());
    form.refresh_creator(&view);
    assert_eq!(state(form).draft().expect("saisie").payload, chosen);
}

#[test]
fn ca205_the_sentence_follows_the_values_and_is_not_rebuilt_without_a_change() {
    let scene = scene();
    let mut harness = window(&scene, FormRequest::Create(CreatorKind::Planet), Lang::Fr);
    let view = scene.view(None, None, true);
    answer(harness.state_mut(), &view, |a| {
        a.payload["mass_kg"] = serde_json::json!(5.972_2e24);
    });
    harness.run();
    let shown = |h: &Harness<'_, FormState>| {
        state(h.state())
            .aid
            .model()
            .expect("rubrique")
            .sentences
            .join(" ")
    };
    assert!(shown(&harness).starts_with("Planète tellurique, rocheuse : 1 fois"));
    // Comparaison et phrase présentes, le curseur reste visible sans défiler.
    assert!(
        state(harness.state())
            .aid
            .model()
            .expect("rubrique")
            .comparison
            .is_some()
    );
    let slider = harness.get_by_label("Curseur de masse").rect();
    assert!(slider.bottom() < 52.0 + 530.0, "{slider:?}");
    assert!(harness.get_by_label("Créer").rect().bottom() <= SIZE.y);
    let builds = state(harness.state()).aid.builds();
    harness.run_steps(5);
    assert_eq!(state(harness.state()).aid.builds(), builds);
    // Saisie illisible : la phrase disparaît au lieu de mentir.
    state_mut(harness.state_mut()).mass = "abc".into();
    harness.run();
    assert_eq!(shown(&harness), "");
}

#[test]
fn modify_fields_read_in_creation_units_and_send_nothing_new_when_untouched() {
    let scene = scene();
    let earth = scene.earth();
    let mut view = scene.view(Some(earth), scene.states.get(&earth), true);
    view.paused = true;
    let mut form = FormState::default();
    let _ = form.open(FormRequest::Modify(earth), &view, &catalog(Lang::Fr));
    let Some(Form::Modify(state)) = form.form() else {
        panic!("formulaire de modification attendu");
    };
    let model = modify::model(state, &view, &catalog(Lang::Fr));
    let units: Vec<&str> = model.fields.iter().map(|f| f.unit).collect();
    assert_eq!(units, ["kg", "km", "au", "km/s"]);
    assert!(state.mass.contains("× 10"), "{}", state.mass);
    assert!(!state.velocity[1].contains('.'), "virgule en français");
    // Rien de changé : rien à envoyer. La masse seule : ni rayon ni état dans la charge utile.
    assert!(modify::submission(state, &view).is_err());
    let mut heavier = state.clone();
    heavier.mass = "6e24".to_owned();
    assert_eq!(
        modify::submission(&heavier, &view).expect("masse").payload,
        serde_json::json!({
            "object": earth.0,
            "properties": [{ "key": "mass", "value_si": 6e24, "unit": "Kg" }],
        })
    );
}

#[test]
fn ca205_a_preset_after_the_evaluator_is_lost_never_keeps_the_old_sentence() {
    let scene = scene();
    let mut harness = window(&scene, FormRequest::Create(CreatorKind::Planet), Lang::Fr);
    let view = scene.view(None, None, true);
    answer(harness.state_mut(), &view, |a| {
        a.payload["mass_kg"] = serde_json::json!(5.972_2e24);
    });
    harness.run();
    let lost = HostFeed {
        evaluator_lost: true,
        ..harness.state().feed().clone()
    };
    harness.state_mut().set_feed(lost);
    harness.run();
    let model =
        |h: &Harness<'_, FormState>| state(h.state()).aid.model().expect("rubrique").clone();
    // La saisie calculée reste affichée.
    assert!(!model(&harness).sentences.is_empty());
    state_mut(harness.state_mut()).mass = "318".into();
    harness.run();
    assert!(
        model(&harness).sentences.is_empty(),
        "{:?}",
        model(&harness).sentences
    );
    assert!(model(&harness).comparison.is_none());
}

#[test]
fn an_absurd_radius_shows_no_size_at_all() {
    let scene = scene();
    let mut harness = window(&scene, FormRequest::Spawn(SmallBody::Asteroid), Lang::Fr);
    match harness.state_mut().form_mut() {
        Some(Form::Spawn(state)) => state.radius = "1e306".into(),
        other => panic!("{other:?}"),
    }
    harness.run();
    let model = small_state(harness.state()).aid.model().expect("rubrique");
    let caption = &model.slider.as_ref().expect("curseur").caption;
    assert!(!caption.contains('0'), "{caption}");
    assert!(model.comparison.is_none() && model.sentences.is_empty());
}
