//! CA-190 : un test par ligne du § 6 de la spec 005 — le texte s'affiche en FR et en EN dans sa condition, et pas en
//! dehors. TX-04, TX-12 et TX-13 (lots 4 et 5) ne sont que des textes. CA-188 : TX-01, TX-02 et TX-20 distincts.

#[allow(dead_code)]
mod support;

#[path = "support/creator.rs"]
mod creator;

use creator::{PLANET, STAR, answer, catalog, open, scene, state, state_mut, with_creations};
use pandora_i18n::{Arg, Lang};
use pandora_model::{ObjectId, Unit};
use pandora_ui::UiView;
use pandora_ui::creator::{
    BodyInfo, CoreRefusal, CreatorEvaluation, CreatorKind, DefaultMark, HostFeed, Linked,
};
use pandora_ui::panels::event_form::creator::model::model;
use pandora_ui::panels::event_form::when::WhenMode;
use pandora_ui::panels::event_form::{FormRequest, FormState};
use pandora_ui::panels::{inspector, time};
use support::Scene;

const LANGS: [Lang; 2] = [Lang::Fr, Lang::En];

const TX01: [&str; 2] = [
    "hors modèle — Valeur fixée par vous, hors modèle",
    "off-model — Value set by you, off-model",
];
const TX02: [&str; 2] = [
    "extrapolé — Hors du domaine publié de la relation : valeur extrapolée",
    "extrapolated — Outside the published domain of the relation: extrapolated value",
];
const TX05: [&str; 2] = [
    "Valeur par défaut : convention de Pandora, aucune loi ne la prédit",
    "Default value: Pandora convention, no law predicts it",
];
const TX06: [&str; 2] = [
    "Aperçu : ignore les perturbations des autres astres",
    "Preview: ignores perturbations from other bodies",
];
const TX08: [&str; 2] = ["Stabilité non évaluée", "Stability not evaluated"];
const TX11: [&str; 2] = [
    "Ombres, atmosphères et anneaux suivent l'étoile qui éclaire le plus chaque astre ; les éclipses de l'autre étoile ne sont pas calculées",
    "Shadows, atmospheres and rings follow the star that lights each body most; eclipses of the other star are not computed",
];
const TX14: [&str; 2] = [
    "extrapolé — Éclat extrapolé : température hors de la table mesurée (2 800 à 44 900 K)",
    "extrapolated — Extrapolated brightness: temperature outside the measured table (2,800 to 44,900 K)",
];
const TX16: [&str; 2] = [
    "Astre créé : sphère parfaite, sans marées, sans atmosphère, sans évolution. Relativité calculée autour du Soleil seulement.",
    "Created body: perfect sphere, no tides, no atmosphere, no evolution. Relativity computed around the Sun only.",
];
const TX17: [&str; 2] = ["Inclinaison à la création", "Obliquity at creation"];
const TX18: [&str; 2] = [
    "Rotation plus rapide que la limite de cohésion",
    "Rotation faster than the breakup limit",
];
const TX20: [&str; 2] = ["choisi par vous", "set by you"];

fn pick(text: [&str; 2], lang: Lang) -> &str {
    match lang {
        Lang::Fr => text[0],
        Lang::En => text[1],
    }
}

/// Tous les textes du formulaire à cet instant.
fn form_texts(form: &FormState, view: &UiView<'_>, lang: Lang) -> Vec<String> {
    let m = model(state(form), view, &catalog(lang));
    let mut out: Vec<String> = m
        .rows
        .iter()
        .flat_map(|r| r.marks.iter().chain(&r.quiet).cloned())
        .collect();
    for c in m.computed {
        out.push(c.value);
        out.push(c.badge);
        out.push(c.detail);
        out.extend(c.marks);
    }
    out.extend(m.warnings);
    out.extend(m.notes);
    out.extend(m.refusal);
    out
}

/// Tous les textes du panneau de `id`.
fn panel_texts(scene: &Scene, id: ObjectId, info: Option<&BodyInfo>, lang: Lang) -> Vec<String> {
    let view = scene.view_of(id);
    let m = inspector::rows_with(&view, &catalog(lang), info).expect("panneau");
    let mut out = m.notes;
    for r in m.rows {
        out.push(r.label);
        out.push(r.value);
        out.push(r.badge);
        out.push(r.detail);
        out.extend(r.marks);
        out.extend(r.quiet);
    }
    out
}

fn info(id: ObjectId) -> BodyInfo {
    BodyInfo {
        creator: true,
        ..BodyInfo::unknown(id)
    }
}

fn has(texts: &[String], wanted: &str) -> bool {
    texts.iter().any(|t| t == wanted)
}

/// Ouvre une création, répond, et rend les textes.
fn created(
    kind: CreatorKind,
    lang: Lang,
    setup: impl Fn(&mut FormState),
    tweak: impl Fn(&mut pandora_ui::creator::Assessed),
) -> Vec<String> {
    let scene = scene();
    let view = scene.view(None, None, true);
    let mut form = open(&view, FormRequest::Create(kind), lang);
    setup(&mut form);
    answer(&mut form, &view, |a| tweak(a));
    form_texts(&form, &view, lang)
}

fn unlock(form: &mut FormState, linked: Linked, text: &str) {
    let input = state_mut(form)
        .linked
        .get_mut(&linked)
        .expect("valeur liée");
    input.unlocked = true;
    text.clone_into(&mut input.text);
}

#[test]
fn tx01_off_model_on_an_unlocked_radius_or_star_temperature_only() {
    let scene = with_creations(scene());
    for lang in LANGS {
        let tx = pick(TX01, lang);
        let locked = created(CreatorKind::Star, lang, |_| {}, |_| {});
        assert!(!has(&locked, tx), "{locked:?}");
        for linked in [Linked::Radius, Linked::Temperature] {
            let t = created(CreatorKind::Star, lang, |f| unlock(f, linked, "2"), |_| {});
            assert!(has(&t, tx), "{linked:?} {t:?}");
        }
        // Une rotation n'est prédite par aucune loi : jamais « hors modèle » (D162).
        let t = created(
            CreatorKind::Star,
            lang,
            |f| unlock(f, Linked::Rotation, "2"),
            |_| {},
        );
        assert!(!has(&t, tx), "{t:?}");
        assert!(!has(
            &panel_texts(&scene, STAR, Some(&info(STAR)), lang),
            tx
        ));
        let set = BodyInfo {
            user_set: ["radius".to_owned()].into(),
            ..info(STAR)
        };
        assert!(has(&panel_texts(&scene, STAR, Some(&set), lang), tx));
    }
}

#[test]
fn tx20_set_by_you_on_albedo_rotation_or_obliquity_only() {
    let scene = with_creations(scene());
    for lang in LANGS {
        let tx = pick(TX20, lang);
        assert!(!has(
            &created(CreatorKind::Planet, lang, |_| {}, |_| {}),
            tx
        ));
        for linked in [Linked::Albedo, Linked::Rotation, Linked::Obliquity] {
            let t = created(
                CreatorKind::Planet,
                lang,
                |f| unlock(f, linked, "1"),
                |_| {},
            );
            assert!(has(&t, tx), "{linked:?} {t:?}");
        }
        let radius = created(
            CreatorKind::Planet,
            lang,
            |f| unlock(f, Linked::Radius, "1"),
            |_| {},
        );
        assert!(!has(&radius, tx));
        let set = BodyInfo {
            user_set: ["bond_albedo".to_owned()].into(),
            ..info(PLANET)
        };
        let panel = panel_texts(&scene, PLANET, Some(&set), lang);
        assert!(has(&panel, tx) && !has(&panel, pick(TX01, lang)));
        assert!(!has(
            &panel_texts(&scene, PLANET, Some(&info(PLANET)), lang),
            tx
        ));
    }
}

#[test]
fn tx02_extrapolated_when_the_law_leaves_its_published_domain() {
    let scene = with_creations(scene());
    let outside = |a: &mut pandora_ui::creator::Assessed| {
        a.values[0].mark = DefaultMark::Extrapolated;
    };
    for lang in LANGS {
        let tx = pick(TX02, lang);
        assert!(!has(
            &created(CreatorKind::Planet, lang, |_| {}, |_| {}),
            tx
        ));
        assert!(has(
            &created(CreatorKind::Planet, lang, |_| {}, outside),
            tx
        ));
        // Déverrouillée, la valeur est « hors modèle », plus « extrapolée ».
        let t = created(
            CreatorKind::Planet,
            lang,
            |f| unlock(f, Linked::Radius, "1"),
            outside,
        );
        assert!(!has(&t, tx) && has(&t, pick(TX01, lang)));
        let set = BodyInfo {
            extrapolated: ["radius".to_owned()].into(),
            ..info(PLANET)
        };
        assert!(has(&panel_texts(&scene, PLANET, Some(&set), lang), tx));
        assert!(!has(
            &panel_texts(&scene, PLANET, Some(&info(PLANET)), lang),
            tx
        ));
    }
}

#[test]
fn tx03_computed_from_an_off_model_value() {
    let scene = with_creations(scene());
    for lang in LANGS {
        let c = catalog(lang);
        let line = |values: &str| c.tr("ui-creator-tx03", &[("value", Arg::Str(values))]);
        let radius = c.tr("ui-creator-radius", &[]).to_lowercase();
        let lum = |f: &mut FormState| unlock(f, Linked::Radius, "2");
        let watts = |a: &mut pandora_ui::creator::Assessed| a.luminosity_w = Some(4.0e26);
        assert!(has(
            &created(CreatorKind::Star, lang, lum, watts),
            &line(&radius)
        ));
        assert!(!has(
            &created(CreatorKind::Star, lang, |_| {}, watts),
            &line(&radius)
        ));
        // Panneau : la température d'équilibre lit la luminosité d'une étoile au rayon fixé.
        let of_star = c.tr(
            "ui-creator-input-of",
            &[("field", Arg::Str(&radius)), ("name", Arg::Str("Alpha"))],
        );
        let off = BodyInfo {
            equilibrium_temperature_k: Some(Some(250.0)),
            off_model_inputs: vec![(STAR, "radius".to_owned())],
            ..info(PLANET)
        };
        assert!(has(
            &panel_texts(&scene, PLANET, Some(&off), lang),
            &line(&of_star)
        ));
        let clean = BodyInfo {
            off_model_inputs: Vec::new(),
            ..off
        };
        assert!(!has(
            &panel_texts(&scene, PLANET, Some(&clean), lang),
            &line(&of_star)
        ));
        let lum_off = BodyInfo {
            user_set: ["radius".to_owned()].into(),
            ..info(STAR)
        };
        assert!(has(
            &panel_texts(&scene, STAR, Some(&lum_off), lang),
            &line(&radius)
        ));
    }
}

#[test]
fn tx04_tx12_tx13_texts_exist_and_are_not_shown() {
    let scene = with_creations(scene());
    let expected = [
        [
            "généré — Surface générée, graine 7, version 1",
            "generated — Generated surface, seed 7, version 1",
        ],
        [
            "Système isolé : l'attraction entre ce système et le système solaire n'est pas calculée",
            "Isolated system: attraction between this system and the solar system is not computed",
        ],
        [
            "Attraction négligée supérieure au seuil : système trop massif pour cette distance",
            "Neglected attraction above threshold: system too massive for this distance",
        ],
    ];
    for lang in LANGS {
        let c = catalog(lang);
        let texts = [
            c.tr(
                "ui-creator-tx04",
                &[("seed", Arg::Str("7")), ("version", Arg::Str("1"))],
            ),
            c.tr("ui-creator-tx12", &[]),
            c.tr("ui-creator-tx13", &[]),
        ];
        let shown = panel_texts(&scene, PLANET, Some(&info(PLANET)), lang);
        for (text, wanted) in texts.iter().zip(expected) {
            assert_eq!(text, pick(wanted, lang));
            assert!(!has(&shown, text));
        }
    }
}

#[test]
fn tx05_convention_on_a_locked_default_only() {
    let scene = with_creations(scene());
    let convention = |a: &mut pandora_ui::creator::Assessed| {
        a.values[1].mark = DefaultMark::Convention;
    };
    for lang in LANGS {
        let tx = pick(TX05, lang);
        assert!(!has(
            &created(CreatorKind::Planet, lang, |_| {}, |_| {}),
            tx
        ));
        assert!(has(
            &created(CreatorKind::Planet, lang, |_| {}, convention),
            tx
        ));
        let unlocked = created(
            CreatorKind::Planet,
            lang,
            |f| unlock(f, Linked::Albedo, "0,3"),
            convention,
        );
        assert!(!has(&unlocked, tx));
        assert!(has(
            &panel_texts(&scene, PLANET, Some(&info(PLANET)), lang),
            tx
        ));
        // La Terre n'a aucune convention.
        let earth = scene.earth();
        assert!(!has(&panel_texts(&scene, earth, None, lang), tx));
    }
}

#[test]
fn tx06_preview_note_only_with_a_preview() {
    for lang in LANGS {
        let tx = pick(TX06, lang);
        assert!(has(&created(CreatorKind::Planet, lang, |_| {}, |_| {}), tx));
        let none = created(CreatorKind::Planet, lang, |_| {}, |a| a.preview = false);
        assert!(!has(&none, tx));
    }
}

#[test]
fn tx07_tx08_stability_names_the_bodies_and_the_criterion_and_never_says_stable() {
    for lang in LANGS {
        let c = catalog(lang);
        let quiet = created(CreatorKind::Planet, lang, |_| {}, |_| {});
        assert!(!has(&quiet, pick(TX08, lang)));
        assert!(
            quiet
                .iter()
                .all(|t| !t.to_lowercase().contains("orbite stable")
                    && !t.to_lowercase().contains("stable orbit")),
            "{quiet:?}"
        );
        let skipped = created(
            CreatorKind::Planet,
            lang,
            |_| {},
            |a| {
                a.not_evaluated = vec![ObjectId(3)];
            },
        );
        assert!(has(&skipped, pick(TX08, lang)));
        let scene = scene();
        let earth = scene.earth();
        let earth_name = c.tr("body-earth", &[]);
        for criterion in 1..=7_u8 {
            let t = created(
                CreatorKind::Planet,
                lang,
                |_| {},
                |a| {
                    a.warnings = vec![(criterion, vec![earth])];
                },
            );
            let wanted = c.tr(
                "ui-creator-tx07",
                &[
                    ("bodies", Arg::Str(&earth_name)),
                    (
                        "criterion",
                        Arg::Str(&c.tr(&format!("ui-creator-criterion-{criterion}"), &[])),
                    ),
                ],
            );
            assert!(has(&t, &wanted), "{wanted} {t:?}");
            let prefix = pick(
                ["Orbite probablement instable", "Orbit probably unstable"],
                lang,
            );
            assert!(wanted.starts_with(prefix));
            assert!(!has(&quiet, &wanted));
        }
    }
}

#[test]
fn tx07_cites_the_body_being_typed_first() {
    for lang in LANGS {
        let c = catalog(lang);
        let earth = scene().earth();
        let typed = ObjectId(999);
        let texts = created(
            CreatorKind::Planet,
            lang,
            |form| state_mut(form).name = "Vulcan".to_owned(),
            |a| {
                a.body = Some(typed);
                a.warnings = vec![(3, vec![earth, typed])];
            },
        );
        let names = format!("Vulcan, {}", c.tr("body-earth", &[]));
        let wanted = c.tr(
            "ui-creator-tx07",
            &[
                ("bodies", Arg::Str(&names)),
                ("criterion", Arg::Str(&c.tr("ui-creator-criterion-3", &[]))),
            ],
        );
        assert!(has(&texts, &wanted), "{wanted} {texts:?}");
    }
}

#[test]
fn tx09_slowdown_and_tx10_dissolution() {
    for lang in LANGS {
        let c = catalog(lang);
        let slow = created(
            CreatorKind::Planet,
            lang,
            |_| {},
            |a| {
                a.warns_slowdown = true;
                a.years_per_s = 0.25;
                a.intruded_systems = vec![ObjectId(3)];
            },
        );
        let rate = pick(["0,25", "0.25"], lang);
        let tx09 = pick(
            [
                "Simulation ralentie : environ 0,25 an/s au plus",
                "Slower simulation: about 0.25 yr/s at most",
            ],
            lang,
        );
        assert!(tx09.contains(rate) && has(&slow, tx09), "{slow:?}");
        let planet = c.tr("body-earth", &[]);
        let tx10 = c.tr("ui-creator-tx10", &[("planet", Arg::Str(&planet))]);
        assert!(tx10.contains(&planet) && has(&slow, &tx10));
        let fast = created(CreatorKind::Planet, lang, |_| {}, |a| a.years_per_s = 9.0);
        assert!(!has(&fast, &tx10));
        assert!(
            fast.iter()
                .all(|t| !t.contains(pick(["ralentie", "Slower"], lang)))
        );
    }
}

#[test]
fn tx11_when_two_stars_light_the_observed_body() {
    let one = scene();
    let two = with_creations(scene());
    for lang in LANGS {
        let tx = pick(TX11, lang);
        let earth = one.earth();
        // « Deux étoiles » est lu dans le monde par l'hôte (test d'`app`) ; le panneau affiche ce qu'il dit.
        let lit = BodyInfo {
            lit_by_two_stars: true,
            ..BodyInfo::unknown(earth)
        };
        assert!(!has(&panel_texts(&one, earth, None, lang), tx));
        assert!(has(&panel_texts(&two, earth, Some(&lit), lang), tx));
        assert!(!has(&panel_texts(&two, STAR, Some(&lit), lang), tx));
    }
}

#[test]
fn tx14_brightness_outside_the_measured_table() {
    let scene = with_creations(scene());
    for lang in LANGS {
        let tx = pick(TX14, lang);
        assert!(!has(&created(CreatorKind::Star, lang, |_| {}, |_| {}), tx));
        let out = created(
            CreatorKind::Star,
            lang,
            |_| {},
            |a| {
                a.temperature_outside_photometry_table = true;
            },
        );
        assert!(has(&out, tx));
        let set = BodyInfo {
            temperature_outside_photometry_table: true,
            ..info(STAR)
        };
        assert!(has(&panel_texts(&scene, STAR, Some(&set), lang), tx));
        assert!(!has(
            &panel_texts(&scene, STAR, Some(&info(STAR)), lang),
            tx
        ));
    }
}

#[test]
fn tx15_equilibrium_temperature_with_its_derived_badge() {
    let scene = with_creations(scene());
    for lang in LANGS {
        let c = catalog(lang);
        // 257,97 K, à trois chiffres en °C.
        let celsius = |t: &str| match (t, lang) {
            ("258", Lang::Fr) => "-15,2",
            ("258", _) => "-15.2",
            _ => "—",
        };
        let line = |t: &str| {
            pick(
                [
                    "Température d'équilibre, sans atmosphère : T K (C °C)",
                    "Equilibrium temperature, without atmosphere: T K (C °C)",
                ],
                lang,
            )
            .replace("T K (C °C)", &format!("{t} K ({} °C)", celsius(t)))
        };
        let warm = created(
            CreatorKind::Planet,
            lang,
            |_| {},
            |a| {
                a.equilibrium_temperature_k = Some(257.97);
            },
        );
        assert!(has(&warm, &line("258")), "{warm:?}");
        assert!(has(&warm, &c.tr("ui-badge-derived", &[])));
        let dark = created(CreatorKind::Planet, lang, |_| {}, |_| {});
        assert!(has(&dark, &line("—")));
        let star = created(CreatorKind::Star, lang, |_| {}, |_| {});
        assert!(star.iter().all(|t| !t.starts_with(&line("—")[..10])));
        let set = BodyInfo {
            equilibrium_temperature_k: Some(Some(257.97)),
            ..info(PLANET)
        };
        let panel = panel_texts(&scene, PLANET, Some(&set), lang);
        assert!(has(&panel, &line("258")));
        // Badge « dérivé », modèle et entrées nommés.
        let model = c.tr("ui-model-creator-equilibrium-temperature", &[]);
        let inputs = c.tr("ui-creator-equilibrium-inputs", &[]);
        assert!(
            panel
                .iter()
                .any(|t| t.contains(&model) && t.contains(&inputs)),
            "{panel:?}"
        );
        assert!(!has(
            &panel_texts(&scene, STAR, Some(&info(STAR)), lang),
            &line("258")
        ));
    }
}

#[test]
fn tx16_and_tx17_in_the_panel_of_a_created_body_only() {
    let scene = with_creations(scene());
    for lang in LANGS {
        let planet = panel_texts(&scene, PLANET, Some(&info(PLANET)), lang);
        assert!(has(&planet, pick(TX16, lang)));
        assert!(has(&planet, pick(TX17, lang)));
        let earth = panel_texts(&scene, scene.earth(), None, lang);
        assert!(!has(&earth, pick(TX16, lang)) && !has(&earth, pick(TX17, lang)));
        // Un corps de `spawn-body` (non « créé » au sens du créateur) n'a rien de tout cela.
        let other = panel_texts(&scene, PLANET, Some(&BodyInfo::unknown(PLANET)), lang);
        assert!(!has(&other, pick(TX16, lang)));
    }
}

#[test]
fn tx18_rotation_faster_than_the_breakup_limit() {
    let scene = with_creations(scene());
    for lang in LANGS {
        let tx = pick(TX18, lang);
        assert!(!has(
            &created(CreatorKind::Planet, lang, |_| {}, |_| {}),
            tx
        ));
        let fast = created(
            CreatorKind::Planet,
            lang,
            |_| {},
            |a| {
                a.exceeds_cohesion_limit = true;
            },
        );
        assert!(has(&fast, tx));
        let set = BodyInfo {
            exceeds_cohesion_limit: true,
            ..info(PLANET)
        };
        assert!(has(&panel_texts(&scene, PLANET, Some(&set), lang), tx));
        assert!(!has(
            &panel_texts(&scene, PLANET, Some(&info(PLANET)), lang),
            tx
        ));
    }
}

/// TX-19, saisie illisible : champ, valeur tapée et règle, en une phrase.
#[test]
fn tx19_an_unreadable_value_is_refused_with_field_value_and_rule() {
    for lang in LANGS {
        let scene = scene();
        let view = scene.view(None, None, true);
        let mut form = open(&view, FormRequest::Create(CreatorKind::Star), lang);
        state_mut(&mut form).mass = "douze".to_owned();
        form.refresh_creator(&view);
        let wanted = pick(
            [
                "Masse : douze refusée. Attendu : un nombre fini",
                "Mass: douze rejected. Expected: a finite number",
            ],
            lang,
        );
        assert!(has(&form_texts(&form, &view, lang), wanted));
        assert!(state(&form).draft().is_none(), "rien à évaluer");
        assert!(form.submit(&view).is_err(), "aucune commande");
        assert!(form.form().is_some(), "le formulaire reste ouvert");
        state_mut(&mut form).mass = "1".to_owned();
        form.refresh_creator(&view);
        assert!(!has(&form_texts(&form, &view, lang), wanted));
    }
}

/// TX-19, refus du noyau : un texte par borne (CA-174).
#[test]
fn tx19_every_core_bound_names_its_field_and_rule() {
    let bounds: [(CreatorKind, &str, f64, &str, &str); 12] = [
        (
            CreatorKind::Planet,
            "mass",
            -1.0,
            "Mass",
            "a strictly positive mass",
        ),
        (
            CreatorKind::Planet,
            "radius",
            -1.0,
            "Radius",
            "a strictly positive radius",
        ),
        (
            CreatorKind::Star,
            "effective_temperature",
            0.0,
            "Temperature",
            "a strictly positive temperature, in K",
        ),
        (
            CreatorKind::Planet,
            "bond_albedo",
            2.0,
            "Bond albedo",
            "a number from 0 to 1",
        ),
        (
            CreatorKind::Planet,
            "ice_fraction",
            -0.1,
            "Ice",
            "a percentage from 0 to 100",
        ),
        (
            CreatorKind::Planet,
            "eccentricity",
            1.0,
            "Eccentricity",
            "from 0 included to 1 excluded",
        ),
        (
            CreatorKind::Planet,
            "rotation_period",
            0.5,
            "Rotation period",
            "a period of at least 1 s",
        ),
        (
            CreatorKind::Planet,
            "obliquity",
            4.0,
            "Axial tilt",
            "from 0 to 180°",
        ),
        (
            CreatorKind::Planet,
            "inclination",
            4.0,
            "Orbit inclination",
            "from 0 to 180°",
        ),
        (
            CreatorKind::Planet,
            "semi_major_axis",
            0.0,
            "Semi-major axis",
            "a strictly positive semi-major axis",
        ),
        (
            CreatorKind::Planet,
            "position",
            2.0e15,
            "Semi-major axis",
            "a body that stays within 6,685 au of the origin, apoapsis included",
        ),
        (
            CreatorKind::Planet,
            "velocity",
            4.0e7,
            "Velocity",
            "a speed below one tenth of the speed of light",
        ),
    ];
    let scene = scene();
    let view = scene.view(None, None, true);
    let fraction_sum = (
        CreatorKind::Planet,
        "",
        0.0,
        "Gas",
        "ice and gas adding up to at most 100 %",
    );
    for (kind, quantity, value, field, rule) in bounds.into_iter().chain([fraction_sum]) {
        let mut form = open(&view, FormRequest::Create(kind), Lang::En);
        if quantity == "mass" {
            state_mut(&mut form).mass = "-1".to_owned();
        }
        form.refresh_creator(&view);
        let revision = state(&form).draft().expect("saisie").revision;
        let core = if quantity.is_empty() {
            CoreRefusal::FractionSum
        } else {
            CoreRefusal::OutOfBounds {
                quantity: quantity.to_owned(),
                value,
            }
        };
        form.set_feed(HostFeed {
            evaluation: Some(CreatorEvaluation {
                revision,
                result: Err(core),
                current_orbit: None,
            }),
            ..HostFeed::default()
        });
        form.refresh_creator(&view);
        let text = model(state(&form), &view, &catalog(Lang::En))
            .refusal
            .expect("refus affiché");
        assert!(
            text.starts_with(&format!("{field}: ")) && text.ends_with(&format!("Expected: {rule}")),
            "{quantity} : {text}"
        );
        assert!(form.submit(&view).is_err(), "{quantity} : aucune commande");
    }
}

#[test]
fn tx21_actual_speed_below_99_percent_only_and_without_flicker() {
    let scene = scene();
    for lang in LANGS {
        let c = catalog(lang);
        let year = 31_557_600.0;
        let speed = time::ActualSpeed::default();
        assert_eq!(speed.advanced(Some(year), year, 0.0).shown_s_per_s, None);
        assert_eq!(
            speed.advanced(Some(0.995 * year), year, 0.0).shown_s_per_s,
            None
        );
        assert_eq!(speed.advanced(None, year, 0.0).shown_s_per_s, None);
        let late = speed.advanced(Some(0.4 * year), year, 0.0);
        assert_eq!(late.shown_s_per_s, Some(0.4 * year));
        // Le nombre ne change pas à chaque image, et un rattrapage d'une image ne l'efface pas.
        let next = late.advanced(Some(0.3 * year), year, 0.1);
        assert_eq!(next.shown_s_per_s, Some(0.4 * year));
        let caught_up = next.advanced(Some(year), year, 0.2);
        assert_eq!(caught_up.shown_s_per_s, Some(0.4 * year));
        assert_eq!(
            caught_up.advanced(Some(year), year, 2.0).shown_s_per_s,
            None
        );
        assert_eq!(
            late.advanced(Some(0.3 * year), year, 0.6).shown_s_per_s,
            Some(0.3 * year)
        );
        let text = pandora_ui::creator::texts::actual_speed(0.4 * year, &c);
        assert_eq!(
            text,
            pick(
                ["Vitesse réelle : 0,4 an/s", "Actual speed: 0.4 yr/s"],
                lang
            )
        );
        assert!(
            time::model(&scene.view(None, None, true), &c)
                .actual_speed
                .is_none()
        );
    }
}

/// Date d'événement différente de l'instant courant : le formulaire le dit.
#[test]
fn a_dated_event_says_the_values_are_those_of_the_displayed_date() {
    for lang in LANGS {
        let scene = scene();
        let mut view = scene.view(None, None, true);
        view.tdb_of_text = |_| pandora_ui::DateInput::Tdb(1.0e12);
        let mut form = open(&view, FormRequest::Create(CreatorKind::Planet), lang);
        answer(&mut form, &view, |_| {});
        let note = catalog(lang).tr("ui-creator-instant-note", &[]);
        assert!(!has(&form_texts(&form, &view, lang), &note));
        state_mut(&mut form).when.mode = WhenMode::Date;
        assert!(has(&form_texts(&form, &view, lang), &note));
    }
}

/// CA-188 : les trois marques sont distinctes et n'emploient pas la phrase « hors domaine de validité ».
#[test]
fn the_three_marks_are_distinct_and_off_model_never_uses_the_out_of_domain_sentence() {
    for lang in LANGS {
        let marks = [pick(TX01, lang), pick(TX02, lang), pick(TX20, lang)];
        assert!(marks[0] != marks[1] && marks[1] != marks[2] && marks[0] != marks[2]);
        let mut scene = with_creations(scene());
        let off = pandora_model::Provenance::Speculative {
            model: pandora_model::ModelId("creator-user-value".to_owned()),
            reason: pandora_model::MessageKey::from_static("provenance-reason-off-model"),
        };
        let objects: Vec<_> = scene
            .objects
            .iter()
            .cloned()
            .map(|mut o| {
                if o.id == STAR {
                    o.properties.insert(
                        pandora_model::PropertyKey::new("radius"),
                        creator::quantity(6.957e8, Unit::M, off.clone()),
                    );
                }
                o
            })
            .collect();
        scene.objects = pandora_model::ObjectStore::empty()
            .with_objects(objects, &scene.categories)
            .expect("objets");
        let set = BodyInfo {
            user_set: ["radius".to_owned()].into(),
            ..info(STAR)
        };
        let panel = panel_texts(&scene, STAR, Some(&set), lang);
        let c = catalog(lang);
        assert!(has(&panel, &c.tr("ui-badge-off-model", &[])), "{panel:?}");
        let out_of_domain = pick(
            ["Hors du domaine de validité", "Outside the validity domain"],
            lang,
        );
        assert!(panel.iter().all(|t| !t.contains(out_of_domain)));
        let user = c.tr("ui-model-creator-user-value", &[]);
        assert!(
            panel.iter().any(|t| t.contains(&user)),
            "modèle nommé : {panel:?}"
        );
    }
}
