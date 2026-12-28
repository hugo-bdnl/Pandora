//! E2.1, lot 3b (CA-208, D68) : un astéroïde ou un météore créé se cherche, porte un nom à l'écran et se rejoint depuis sa
//! notification ; les masses-tests réelles (ou de charge) restent hors de la recherche et des libellés.

#[allow(dead_code)]
mod support;

use std::collections::BTreeMap;

use pandora_events::{EventEnvelope, EventKind, EventLog, EventOrigin, Report};
use pandora_i18n::Lang;
use pandora_model::{
    CategoryId, EventId, MessageKey, Object, ObjectId, PropertyKey, Provenance, Quantity, RegionId,
    SourceId, Unit,
};
use pandora_ui::creator::{CreatorKind, Linked};
use pandora_ui::format::radius_text;
use pandora_ui::marker_labels::items_of;
use pandora_ui::names::search_entries;
use pandora_ui::panels::event_form::creator::refusal::Rule;
use pandora_ui::panels::impact_report::model as model_of;
use pandora_ui::panels::inspector;
use pandora_ui::panels::notices::rows;
use pandora_ui::{HostNoticeView, MarkerAnchor, NoticeSeverity, Ui, UiCommand};
use serde_json::json;
use support::{Scene, catalog};

const CREATED: ObjectId = ObjectId(1 << 32);
const REAL: ObjectId = ObjectId(900_001);
const LOAD: ObjectId = ObjectId(900_002);

fn test_mass(
    id: ObjectId,
    name: &str,
    horizons_id: Option<&str>,
    provenance: Provenance,
) -> Object {
    Object {
        id,
        category: CategoryId::new("test_mass"),
        name: name.to_owned(),
        horizons_id: horizons_id.map(str::to_owned),
        region: RegionId(0),
        provenance: provenance.clone(),
        state_provenance: provenance,
        properties: BTreeMap::from([(
            PropertyKey::new("radius"),
            Quantity {
                value_si: 500.0,
                unit: Unit::M,
                provenance: Provenance::Created { event: EventId(1) },
            },
        )]),
    }
}

fn scene() -> Scene {
    let mut scene = Scene::reference();
    let created = Provenance::Created { event: EventId(1) };
    let real = Provenance::Real {
        source: SourceId(1),
    };
    let generated = Provenance::Generated {
        generator: "load".to_owned(),
        version: 1,
        seed: 1,
    };
    let added = [
        test_mass(CREATED, "Caillou", None, created),
        test_mass(REAL, "Itokawa", Some("25143;"), real),
        test_mass(LOAD, "Load test mass 00001", None, generated),
    ];
    let all: Vec<Object> = scene.objects.iter().cloned().chain(added).collect();
    scene.objects = pandora_model::ObjectStore::empty()
        .with_objects(all, &scene.categories)
        .expect("objets");
    scene
}

fn creation_log(kind: &str) -> EventLog {
    EventLog::from_envelopes(vec![EventEnvelope {
        id: EventId(1),
        seq: 1,
        epoch_tdb_s: 0.0,
        kind: EventKind("spawn-body".to_owned()),
        schema_version: 1,
        origin: EventOrigin::User,
        payload: json!({"object": CREATED.0, "kind": kind, "name": "Caillou"}),
    }])
    .expect("journal")
}

fn creation_notice() -> HostNoticeView {
    let title = MessageKey::from_static("event-report-spawn");
    HostNoticeView {
        key: title.clone(),
        args: Vec::new(),
        severity: NoticeSeverity::Info,
        report: Some(Report {
            title,
            items: Vec::new(),
            warnings: Vec::new(),
            system: None,
        }),
        event: Some(EventId(1)),
    }
}

#[test]
fn ca208_search_finds_a_created_test_mass_and_no_other() {
    let scene = scene();
    for lang in [Lang::En, Lang::Fr] {
        let entries = search_entries(&scene.objects, &scene.categories, &catalog(lang));
        let ids: Vec<ObjectId> = entries.iter().map(|e| e.id).collect();
        assert!(ids.contains(&CREATED), "{lang:?}");
        assert!(!ids.contains(&REAL) && !ids.contains(&LOAD), "{lang:?}");
    }
}

#[test]
fn ca208_a_created_test_mass_has_a_named_marker_and_no_other() {
    let scene = scene();
    let anchors: Vec<MarkerAnchor> = [CREATED, REAL, LOAD]
        .into_iter()
        .map(|id| MarkerAnchor {
            id,
            px: [100.0, 100.0],
        })
        .collect();
    let mut view = scene.view(None, None, true);
    view.marker_anchors = &anchors;
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1920.0, 1080.0));
    let items = items_of(&view, &catalog(Lang::Fr), 1.0, screen);
    let named: Vec<(ObjectId, &str)> = items.iter().map(|i| (i.id, i.name.as_str())).collect();
    assert_eq!(named, [(CREATED, "Caillou")]);
}

#[test]
fn ca208_the_creation_notice_uses_the_journal_words_and_goes_to_the_body() {
    let mut scene = scene();
    scene.events.log = creation_log("asteroid");
    let notices = [creation_notice()];
    for (lang, text, button) in [
        (Lang::Fr, "Création : astéroïde", "Aller à l'astre"),
        (Lang::En, "Creation: asteroid", "Go to body"),
    ] {
        let mut view = scene.view(None, None, true);
        view.notices = &notices;
        let model = rows(&view, &[], &catalog(lang));
        assert_eq!(model.len(), 1);
        assert_eq!(model[0].text, text);
        let offer = model[0].goto.as_ref().expect("accès direct");
        assert_eq!(offer.label, button);
        assert_eq!(offer.commands()[0], UiCommand::FlyTo(CREATED));
        let report = notices[0].report.as_ref().expect("rapport");
        assert_eq!(
            model_of(EventId(1), report, &view, &catalog(lang)).title,
            text
        );
    }
}

#[test]
fn ca208_a_destroyed_body_leaves_the_search_the_markers_and_the_notice() {
    let mut scene = scene();
    scene.events.log = creation_log("meteor");
    let kept: Vec<Object> = scene
        .objects
        .iter()
        .filter(|o| o.id != CREATED)
        .cloned()
        .collect();
    scene.objects = pandora_model::ObjectStore::empty()
        .with_objects(kept, &scene.categories)
        .expect("objets");
    let entries = search_entries(&scene.objects, &scene.categories, &catalog(Lang::En));
    assert!(entries.iter().all(|e| e.id != CREATED));
    let notices = [creation_notice()];
    let mut view = scene.view(None, None, true);
    view.notices = &notices;
    let model = rows(&view, &[], &catalog(Lang::En));
    assert!(model[0].goto.is_none());
}

#[test]
fn a_radius_over_the_bound_is_told_in_the_typed_unit() {
    use pandora_ui::panels::event_form::input::radius_in;
    let limits = pandora_ui::EventLimits {
        radius_max_m: 1.0e12,
        ..Default::default()
    };
    let over = format!("{}", limits.radius_max_m);
    let message = radius_in(&over, 1_000.0, &limits)
        .expect_err("hors borne")
        .message(&catalog(Lang::Fr));
    assert!(message.contains("km"), "{message}");
}

#[test]
fn a_small_radius_reads_in_metres_with_three_figures() {
    for (value_m, text) in [
        (5.0, "5,00 m"),
        (10.0, "10,0 m"),
        (242.0, "242 m"),
        (999.6, "1,00 km"),
        (1_500.0, "1,50 km"),
        (6_371_000.0, "6\u{202f}371,0 km"),
    ] {
        assert_eq!(radius_text(value_m, Lang::Fr), text, "{value_m} m");
    }
    let mut scene = scene();
    scene.events.log = creation_log("meteor");
    let model =
        inspector::rows(&scene.view(Some(CREATED), None, true), &catalog(Lang::Fr)).expect("fiche");
    assert_eq!(model.rows[2].value, "500 m");
}

#[test]
fn the_sheet_names_a_test_mass_from_its_creation_event() {
    let mut scene = scene();
    for (log, id, fr, en) in [
        (creation_log("meteor"), CREATED, "Météore", "Meteor"),
        (creation_log("asteroid"), CREATED, "Astéroïde", "Asteroid"),
        (creation_log("asteroid"), REAL, "Petit corps", "Small body"),
    ] {
        scene.events.log = log;
        for (lang, text) in [(Lang::Fr, fr), (Lang::En, en)] {
            let model =
                inspector::rows(&scene.view(Some(id), None, true), &catalog(lang)).expect("fiche");
            assert_eq!(model.category, text, "{lang:?}");
        }
    }
}

#[test]
fn no_shown_text_writes_a_caret_exponent_and_the_minus_glyph_is_there() {
    for lang in ["fr", "en"] {
        let dir = support::workspace_root()
            .join("crates/i18n/locales")
            .join(lang);
        for file in std::fs::read_dir(dir).expect("textes") {
            let path = file.expect("fichier").path();
            let text = std::fs::read_to_string(&path).expect("lecture");
            let carets = text
                .lines()
                .filter(|l| !l.starts_with('#') && l.contains('^'))
                .count();
            assert_eq!(carets, 0, "{}", path.display());
        }
    }
    let scene = Scene::reference();
    let mut app = Ui::new(catalog(Lang::Fr));
    let ctx = egui::Context::default();
    for _ in 0..2 {
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let _ = app.frame(ui.ctx(), &scene.view(None, None, true));
        });
        output.textures_delta.clear();
    }
    let font = egui::FontId::proportional(14.0);
    assert!(ctx.fonts_mut(|f| f.has_glyphs(&font, "10⁻⁸")));
}

#[test]
fn the_creator_radius_bound_is_told_in_the_typed_unit() {
    let c = catalog(Lang::Fr);
    for (kind, unit_m) in [(CreatorKind::Planet, 6.371e6), (CreatorKind::Star, 6.957e8)] {
        let text = Rule::RadiusMax(1.0e12, kind).text(&c);
        let unit = kind.unit(Linked::Radius, &c).0;
        assert!(text.contains(&unit), "{text}");
        assert!(!text.ends_with(" m"), "{text}");
        let max = format!("{:.0}", 1.0e12 / unit_m);
        let shown: String = text.chars().filter(char::is_ascii_digit).collect();
        assert!(shown.starts_with(&max[..3]), "{text} pour {max}");
    }
}
