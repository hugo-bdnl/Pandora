//! E2.1, lot 5b : système isolé à l'écran. Formulaire (CA-199, partie affichée ; TX-12, TX-13), centre et région d'un
//! astre d'un système isolé, fiche, message de saut, ligne de tête d'un rapport d'impact.

#[allow(dead_code)]
mod support;

#[path = "support/creator.rs"]
mod creator;

use creator::{PLANET, STAR, answer, catalog, open, scene, state, state_mut, with_creations};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use pandora_events::{EventEnvelope, EventKind, EventLog, EventOrigin, Report};
use pandora_i18n::Lang;
use pandora_model::{EventId, MessageKey, ObjectStore, Region, RegionId};
use pandora_ui::creator::{Assessed, CoreRefusal, CreatorKind, IsolatedPlacement};
use pandora_ui::panels::event_form::creator::PlacementChoice;
use pandora_ui::panels::event_form::{self, Form, FormRequest, FormState, request_open};
use pandora_ui::panels::impact_report;
use pandora_ui::panels::inspector;
use pandora_ui::panels::notices;
use pandora_ui::{HostNoticeView, NoticeSeverity};
use serde_json::json;
use support::Scene;

const AU_M: f64 = 149_597_870_700.0;

fn placed(distance_au: f64, minimum_au: f64, longitude_deg: f64) -> IsolatedPlacement {
    IsolatedPlacement {
        distance_m: distance_au * AU_M,
        minimum_distance_m: minimum_au * AU_M,
        maximum_distance_m: 90_000.0 * AU_M,
        longitude_rad: longitude_deg.to_radians(),
        neglected_above_threshold: minimum_au > 90_000.0,
    }
}

fn answer_placed(form: &mut FormState, scene: &Scene, placement: IsolatedPlacement) {
    let view = scene.view(None, None, true);
    answer(form, &view, |a: &mut Assessed| {
        a.isolated = Some(placement);
        a.preview = false;
    });
}

fn isolated_form(scene: &Scene, lang: Lang) -> FormState {
    let view = scene.view(None, None, true);
    let mut form = open(&view, FormRequest::Create(CreatorKind::Star), lang);
    state_mut(&mut form).set_placement(&view, PlacementChoice::Isolated);
    form.refresh_creator(&view);
    form
}

/// La scène avec « Alpha » (étoile) et « Beta » (planète) dans un système isolé.
fn isolated_scene(with_star: bool) -> Scene {
    let mut scene = with_creations(scene());
    let region = RegionId(1);
    let objects: Vec<_> = scene
        .objects
        .iter()
        .cloned()
        .map(|mut o| {
            if o.id == STAR || o.id == PLANET {
                o.region = region;
            }
            o
        })
        .filter(|o| with_star || o.id != STAR)
        .collect();
    scene.objects = ObjectStore::empty()
        .with_objects(objects, &scene.categories)
        .expect("objets");
    let solar = scene.regions[0].clone();
    scene.regions.push(Region {
        id: region,
        name: "Alpha".to_owned(),
        primary: with_star.then_some(STAR),
        ..solar
    });
    scene
}

#[test]
fn ca199_the_isolated_placement_proposes_distance_and_direction_in_their_units() {
    let scene = scene();
    let view = scene.view(None, None, true);
    let mut form = isolated_form(&scene, Lang::Fr);
    let payload = state(&form).draft().expect("saisie").payload.clone();
    for absent in [
        "object",
        "region",
        "distance_m",
        "longitude_rad",
        "trajectory",
    ] {
        assert!(payload.get(absent).is_none(), "{absent} : {payload}");
    }
    assert_eq!(payload["mass_solar"], json!(1.0));
    assert_eq!(payload["latitude_rad"], json!(0.0));
    answer_placed(&mut form, &scene, placed(50_000.0, 50_000.0, 90.0));
    let texts = &state(&form).isolated;
    assert_eq!(texts.distance, "50000");
    assert_eq!(texts.longitude, "90");
    // Une valeur proposée reste laissée à l'hôte.
    let payload = state(&form).draft().expect("saisie").payload.clone();
    assert!(payload.get("distance_m").is_none(), "{payload}");
    // Le minimum suit la masse, le champ non touché avec lui.
    state_mut(&mut form).mass = "31".into();
    answer_placed(&mut form, &scene, placed(68_600.0, 68_600.0, 90.0));
    assert_eq!(state(&form).isolated.distance, "68600");
    // Une saisie de l'utilisateur est envoyée en mètres et gardée.
    state_mut(&mut form).isolated.distance = "80000".into();
    state_mut(&mut form).isolated.longitude = "45".into();
    form.refresh_creator(&view);
    let payload = state(&form).draft().expect("saisie").payload.clone();
    assert_eq!(payload["distance_m"], json!(80_000.0 * AU_M));
    assert_eq!(payload["longitude_rad"], json!(45.0_f64.to_radians()));
    answer_placed(&mut form, &scene, placed(80_000.0, 68_600.0, 45.0));
    assert_eq!(state(&form).isolated.distance, "80000");
    let sent = form.submit(&view).expect("envoi");
    assert!(format!("{sent:?}").contains("create-system"), "{sent:?}");
}

#[test]
fn ca199_too_massive_fixes_the_distance_and_says_tx13() {
    let scene = scene();
    let view = scene.view(None, None, true);
    for lang in [Lang::Fr, Lang::En] {
        let c = catalog(lang);
        let mut form = isolated_form(&scene, lang);
        state_mut(&mut form).isolated.distance = "60000".into();
        state_mut(&mut form).mass = "100".into();
        answer_placed(&mut form, &scene, placed(90_000.0, 101_000.0, 0.0));
        assert_eq!(state(&form).isolated.distance, "90000");
        let payload = state(&form).draft().expect("saisie").payload.clone();
        assert!(payload.get("distance_m").is_none(), "{payload}");
        let shown = pandora_ui::panels::event_form::creator::model::model(state(&form), &view, &c);
        assert!(shown.warnings.contains(&c.tr("ui-creator-tx13", &[])));
        assert!(shown.notes.contains(&c.tr("ui-creator-tx12", &[])));
        // TX-13 jamais affiché : la validation le montre d'abord.
        assert!(form.submit(&view).is_err(), "{lang:?}");
    }
}

#[test]
fn ca199_a_refusal_is_told_in_the_typed_unit() {
    let scene = scene();
    let view = scene.view(None, None, true);
    let cases = [
        (
            CoreRefusal::Distance {
                value_m: 1_000.0 * AU_M,
                min_m: 50_000.0 * AU_M,
                max_m: 90_000.0 * AU_M,
            },
            ["1000", "50\u{202f}000", "90\u{202f}000", "au"],
        ),
        (
            CoreRefusal::OutOfBounds {
                quantity: "system-distance".into(),
                value: 12_000.0 * AU_M,
            },
            ["Longitude", "12\u{202f}000", "au", "isolés"],
        ),
    ];
    for (refusal, wanted) in cases {
        let mut form = isolated_form(&scene, Lang::Fr);
        state_mut(&mut form).isolated.distance = "1000".into();
        form.refresh_creator(&view);
        let revision = state(&form).draft().expect("saisie").revision;
        form.set_feed(pandora_ui::creator::HostFeed {
            evaluation: Some(pandora_ui::creator::CreatorEvaluation {
                revision,
                result: Err(refusal),
                current_orbit: None,
            }),
            ..Default::default()
        });
        form.refresh_creator(&view);
        let c = catalog(Lang::Fr);
        let shown = pandora_ui::panels::event_form::creator::model::model(state(&form), &view, &c);
        let message = shown.refusal.expect("refus");
        let message = message.replace(['\u{2068}', '\u{2069}'], "");
        for text in wanted {
            assert!(
                message
                    .replace(['\u{202f}', '\u{a0}', ' '], "")
                    .contains(&text.replace('\u{202f}', "")),
                "{text} : {message}"
            );
        }
    }
}

#[test]
fn the_whole_isolated_form_fits_1536_by_864() {
    let scene = scene();
    for lang in [Lang::Fr, Lang::En] {
        let c = catalog(lang);
        let mut asked = false;
        let ui_catalog = catalog(lang);
        let scene = &scene;
        let mut harness = Harness::builder()
            .with_size(egui::vec2(1536.0, 864.0))
            .build_ui_state(
                move |ui, form: &mut FormState| {
                    let view = scene.view(None, None, true);
                    if !asked {
                        request_open(ui.ctx(), FormRequest::Create(CreatorKind::Star));
                        asked = true;
                    }
                    let ctx = ui.ctx().clone();
                    let _ = event_form::show(&ctx, form, &view, &ui_catalog);
                },
                FormState::default(),
            );
        harness.run();
        harness
            .get_by_label(&c.tr("ui-creator-placement-isolated", &[]))
            .click();
        harness.run();
        assert!(matches!(
            harness.state().form(),
            Some(Form::Creator(s)) if s.placement == PlacementChoice::Isolated
        ));
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1536.0, 864.0));
        for name in [
            "ui-creator-distance-sun",
            "ui-creator-longitude",
            "ui-creator-latitude",
        ] {
            let name = c.tr(name, &[]);
            assert!(harness.query_all_by_label(&name).count() >= 1, "{name}");
        }
        for button in ["ui-form-create", "ui-form-cancel"] {
            let rect = harness.get_by_label(&c.tr(button, &[])).rect();
            assert!(screen.contains_rect(rect), "{button} {rect:?}");
        }
    }
}

#[test]
fn a_planet_defaults_to_the_star_of_the_selected_isolated_body() {
    let scene = isolated_scene(true);
    let view = scene.view(Some(PLANET), None, true);
    let form = open(&view, FormRequest::Create(CreatorKind::Planet), Lang::Fr);
    assert_eq!(state(&form).centre, Some(STAR));
    let payload = state(&form).draft().expect("saisie").payload.clone();
    assert_eq!(payload["region"], json!(1));
    // Sans corps de référence, la région reste celle du centre.
    let mut form = form;
    let s = state_mut(&mut form);
    s.placement = PlacementChoice::State;
    s.reference = None;
    form.refresh_creator(&view);
    assert_eq!(
        state(&form).draft().expect("saisie").payload["region"],
        json!(1)
    );
    // TX-12 dans le formulaire.
    let c = catalog(Lang::Fr);
    let shown = pandora_ui::panels::event_form::creator::model::model(state(&form), &view, &c);
    assert!(shown.notes.contains(&c.tr("ui-creator-tx12", &[])));
}

#[test]
fn the_panel_of_an_isolated_body_shows_only_the_distance_to_its_star() {
    for (selected, with_star, shown) in [
        (PLANET, true, true),
        (STAR, true, false),
        (PLANET, false, false),
    ] {
        for lang in [Lang::Fr, Lang::En] {
            let scene = isolated_scene(with_star);
            let view = scene.view(Some(selected), None, true);
            let c = catalog(lang);
            let model = inspector::rows(&view, &c).expect("fiche");
            let has = |key: &str| {
                let label = c.tr(key, &[]);
                model.rows.iter().any(|r| r.label == label)
            };
            assert_eq!(has("ui-row-speed-star"), shown, "{:?}", model.rows);
            assert_eq!(has("ui-row-distance-star"), shown, "{:?}", model.rows);
            for sun in ["ui-row-speed", "ui-row-distance-sun"] {
                assert!(!has(sun), "{:?}", model.rows);
            }
            assert!(model.notes.contains(&c.tr("ui-creator-tx12", &[])));
            assert_eq!(model.region, "Alpha");
        }
    }
}

#[test]
fn a_jump_without_isolated_systems_does_not_count_them() {
    let scene = scene();
    for lang in [Lang::Fr, Lang::En] {
        for (created, said) in [("0", false), ("2", true)] {
            let args = [
                ("target_tdb_s", "8.64e4"),
                ("applied_events", "1"),
                ("pending_events", "0"),
                ("runtime_objects", "2"),
                ("created_regions", created),
            ];
            let notice = HostNoticeView {
                key: MessageKey::from_static("world-jump-drops-runtime-objects"),
                args: args
                    .iter()
                    .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                    .collect(),
                severity: NoticeSeverity::Warning,
                report: None,
                event: None,
            };
            let list = [notice];
            let mut view = scene.view(None, None, true);
            view.notices = &list;
            let rows = notices::rows(&view, &[], &catalog(lang));
            let text = &rows[0].text;
            let word = if lang == Lang::Fr {
                "isolés"
            } else {
                "isolated"
            };
            assert_eq!(text.contains(word), said, "{text}");
        }
    }
}

#[test]
fn an_impact_report_says_which_body_struck_which() {
    let mut scene = isolated_scene(true);
    let pluto = *scene
        .body_names
        .iter()
        .find(|(_, name)| name.as_str() == "Pluto")
        .expect("Pluton")
        .0;
    let envelope = |id: u64, projectile: u64| EventEnvelope {
        id: EventId(id),
        seq: id,
        epoch_tdb_s: 0.0,
        kind: EventKind("impact".to_owned()),
        schema_version: 1,
        origin: EventOrigin::Simulation,
        payload: json!({"target": STAR.0, "projectile": projectile}),
    };
    // Pluton a quitté le monde ; 1 << 20 : première masse-test du catalogue.
    let gone: Vec<_> = scene
        .objects
        .iter()
        .filter(|o| o.id != pluto)
        .cloned()
        .collect();
    scene.objects = ObjectStore::empty()
        .with_objects(gone, &scene.categories)
        .expect("objets");
    scene.events.log = EventLog::from_envelopes(vec![envelope(1, pluto.0), envelope(2, 1 << 20)])
        .expect("journal");
    let title = MessageKey::from_static("event-report-impact");
    let report = Report {
        title,
        items: Vec::new(),
        warnings: Vec::new(),
    };
    let view = scene.view(None, None, true);
    let plain = |id: u64, lang| {
        impact_report::model(EventId(id), &report, &view, &catalog(lang))
            .parties
            .expect("parties")
            .replace(['\u{2068}', '\u{2069}'], "")
    };
    assert_eq!(plain(1, Lang::Fr), "Projectile : Pluton, cible : Alpha");
    assert_eq!(plain(1, Lang::En), "Projectile: Pluto, target: Alpha");
    assert_eq!(
        plain(2, Lang::Fr),
        "Projectile : Astéroïde du catalogue, cible : Alpha"
    );
}
