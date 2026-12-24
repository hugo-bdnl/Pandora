//! Menu « Créer » (remarque de l'owner sur E2.1) : quatre entrées de même niveau, type déjà choisi pour l'astéroïde et
//! le météore, choix du type réservé au tir visé depuis la fiche d'un corps ; débit dans une unité lisible.

mod kit;
#[allow(dead_code)]
mod support;

use egui_kittest::kittest::Queryable;
use pandora_events::{EventEnvelope, EventKind, EventLog, EventOrigin};
use pandora_i18n::Lang;
use pandora_model::EventId;
use pandora_ui::SpawnKindView;
use pandora_ui::creator::texts::{actual_speed, slowdown};
use pandora_ui::panels::event_form::spawn::{self, SmallBody, SpawnState, TrajectoryChoice};
use pandora_ui::panels::events::journal::{Entry, JournalIndex, row_text};
use serde_json::json;
use support::{Scene, catalog};

const MENU: [(Lang, [&str; 4]); 2] = [
    (
        Lang::En,
        [
            "Create a star",
            "Create a planet",
            "Create an asteroid",
            "Create a meteor",
        ],
    ),
    (
        Lang::Fr,
        [
            "Créer une étoile",
            "Créer une planète",
            "Créer un astéroïde",
            "Créer un météore",
        ],
    ),
];

#[test]
fn the_create_menu_has_four_entries_of_the_same_level_in_order() {
    for (lang, labels) in MENU {
        let catalog = catalog(lang);
        let mut harness = egui_kittest::Harness::new_ui(move |ui| {
            pandora_ui::panels::event_form::chooser(ui, &catalog);
        });
        harness.run();
        let tops: Vec<f32> = labels
            .iter()
            .map(|label| harness.get_by_label(label).rect().top())
            .collect();
        assert!(tops.windows(2).all(|w| w[0] < w[1]), "{lang:?} {tops:?}");
        for gone in ["Create a body", "Créer un corps"] {
            assert!(harness.query_by_label(gone).is_none(), "{gone}");
        }
    }
}

/// Nombre d'éléments à l'écran qui portent le nom d'un des types : d'autres panneaux en emploient.
fn kind_labels(h: &egui_kittest::Harness<'_, kit::App>) -> Vec<usize> {
    ["Meteor", "Asteroid", "Planet", "Star"]
        .map(|kind| h.query_all_by_label(kind).count())
        .to_vec()
}

#[test]
fn asteroid_and_meteor_open_with_the_kind_chosen_and_no_kind_row() {
    let scene = Scene::reference();
    for (label, name) in [
        ("Create an asteroid", "Asteroid"),
        ("Create a meteor", "Meteor"),
    ] {
        let mut h = kit::harness(&scene, None, |_| {});
        h.get_by_label("Events").click();
        h.run();
        let before = kind_labels(&h);
        h.get_by_label(label).click();
        h.run_steps(3);
        // Le menu laisse la place au formulaire, dont le titre nomme le type ; il revient après l'annulation.
        let title = if name == "Asteroid" {
            "New asteroid"
        } else {
            "New meteor"
        };
        assert!(h.query_by_label(title).is_some(), "{label}");
        assert!(h.query_by_label(label).is_none(), "{label}");
        assert!(h.query_by_label("Create a star").is_none(), "{label}");
        assert!(h.query_by_label("Type").is_none(), "{label}");
        assert_eq!(kind_labels(&h), before, "{label} : aucune rangée de types");
        assert!(
            h.query_all_by_value(name).next().is_some(),
            "nom par défaut {name}"
        );
        for trajectory in ["Free", "Relative to a body", "Aimed at a body"] {
            assert!(
                h.query_all_by_label(trajectory).count() >= 1,
                "{trajectory}"
            );
            assert!(h.query_by_label("Trajectory").is_some());
        }
        h.get_by_label("Cancel").click();
        h.run_steps(3);
        assert!(h.query_by_label("Create a star").is_some(), "{label}");
    }
}

#[test]
fn each_small_body_form_is_preset_and_titled_by_its_kind() {
    let scene = Scene::reference();
    let view = scene.view(None, None, true);
    let c = catalog(Lang::Fr);
    for (body, kind, title) in [
        (
            SmallBody::Asteroid,
            SpawnKindView::Asteroid,
            "Nouvel astéroïde",
        ),
        (SmallBody::Meteor, SpawnKindView::Meteor, "Nouveau météore"),
    ] {
        let state = SpawnState::small(&view, None, body);
        let model = spawn::model(&state, &view, &c);
        assert_eq!(state.kind, kind);
        assert_eq!(state.trajectory, TrajectoryChoice::Free);
        assert_eq!(model.title, title);
        assert!(model.kinds.is_empty());
        assert_eq!(model.trajectories.len(), 3);
    }
}

#[test]
fn aiming_at_a_body_keeps_the_four_kinds_and_is_only_an_aimed_launch() {
    let scene = Scene::reference();
    let view = scene.view(None, None, true);
    let c = catalog(Lang::En);
    let state = SpawnState::aimed_at(&view, scene.earth());
    let model = spawn::model(&state, &view, &c);
    let kinds: Vec<SpawnKindView> = model.kinds.iter().map(|(k, _)| *k).collect();
    assert_eq!(
        kinds,
        [
            SpawnKindView::Meteor,
            SpawnKindView::Asteroid,
            SpawnKindView::Planet,
            SpawnKindView::Star
        ]
    );
    // Ni libre ni relative : ce serait « créer une planète » sous un autre nom.
    assert!(model.trajectories.is_empty());
    assert_eq!(model.title, "Launch a body (target: Earth)");

    let mut h = kit::harness(&scene, Some(scene.earth()), |_| {});
    h.get_by_label("Aim at this body…").click();
    h.run();
    assert!(h.query_by_label("Launch a body (target: Earth)").is_some());
    assert!(h.query_by_label("Type").is_some());
    assert!(h.query_by_label("Launch").is_some());
    assert!(h.query_by_label("Create").is_none());
    assert!(h.query_by_label("Trajectory").is_none());
    assert!(h.query_by_label("Relative to a body").is_none());
}

#[test]
fn a_small_rate_is_written_in_days_hours_or_minutes() {
    let c = catalog(Lang::Fr);
    for (years_per_s, rate) in [
        (9.0, "9 an/s"),
        (0.1, "0,1 an/s"),
        (30.0 / 365.25, "30 j/s"),
        (3.2e-4, "2,8 h/s"),
        (1.0e-5, "5,3 min/s"),
        (1.0e-7, "3,2 s/s"),
    ] {
        assert_eq!(
            slowdown(years_per_s, &c),
            format!("Simulation ralentie : environ {rate} au plus")
        );
        assert_eq!(
            actual_speed(years_per_s * 31_557_600.0, &c),
            format!("Vitesse réelle : {rate}")
        );
    }
    let en = catalog(Lang::En);
    assert_eq!(actual_speed(3.0 * 86_400.0, &en), "Actual speed: 3 d/s");
}

#[test]
fn the_menu_asks_what_to_create() {
    use pandora_i18n::keys::ui;
    assert_eq!(
        catalog(Lang::Fr).tr(ui::EVENTS_CREATE_PICK, &[]),
        "Que voulez-vous créer ?"
    );
    assert_eq!(
        catalog(Lang::En).tr(ui::EVENTS_CREATE_PICK, &[]),
        "What do you want to create?"
    );
}

#[test]
fn the_log_names_what_was_created_in_one_vocabulary() {
    let scene = Scene::reference();
    let cases = [
        (
            "spawn-body",
            json!({"kind": "meteor"}),
            "Création : météore",
        ),
        (
            "spawn-body",
            json!({"kind": "asteroid"}),
            "Création : astéroïde",
        ),
        (
            "spawn-body",
            json!({"kind": "planet"}),
            "Création : planète",
        ),
        ("spawn-body", json!({"kind": "star"}), "Création : étoile"),
        (
            "create-body",
            json!({"body": "planet"}),
            "Création : planète",
        ),
        ("create-body", json!({"body": "star"}), "Création : étoile"),
        ("spawn-body", json!({}), "Création"),
        ("create-body", json!({"body": "comet"}), "Création"),
    ];
    let envelopes = cases
        .iter()
        .zip(1_u64..)
        .map(|((kind, payload, _), id)| EventEnvelope {
            id: EventId(id),
            seq: id,
            epoch_tdb_s: id as f64,
            kind: EventKind((*kind).to_owned()),
            origin: EventOrigin::User,
            schema_version: 1,
            payload: payload.clone(),
        })
        .collect();
    let log = EventLog::from_envelopes(envelopes).expect("journal");
    let mut view = scene.view(None, None, true);
    view.event_log = &log;
    let c = catalog(Lang::Fr);
    let index = JournalIndex::default().refreshed(&view, &c);
    let shown: Vec<String> = index
        .entries()
        .iter()
        .map(|entry| match entry {
            Entry::Single(row) => row_text(row, &view, &c).kind,
            Entry::Group(_) => String::new(),
        })
        .collect();
    let wanted: Vec<&str> = cases.iter().map(|(_, _, label)| *label).collect();
    assert_eq!(shown, wanted);
}
