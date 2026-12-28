//! La file réelle du bandeau, et le trajet complet d'un vrai monde jusqu'au tableau affiché.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui_winit::egui;
use pandora_content::events::{create, impact, remove};
use pandora_data::initial::FIRST_RUNTIME_OBJECT_ID;
use pandora_data::testmasses::FIRST_TESTMASS_OBJECT_ID;
use pandora_events::{EventEnvelope, EventKind, EventOrigin, Report, SystemCause, SystemReport};
use pandora_i18n::{Catalog, Lang};
use pandora_model::galactic::solar_system_origin;
use pandora_model::{EventId, MessageKey, ObjectStore, Region};
use pandora_navigation::CameraModeRequest;
use pandora_ui::{EventLimits, EventStatusesView, NoticeSeverity, ScaleMode, UiView};
use pandora_world::host::spawn;
use pandora_world::{HostCommand, SnapshotPolicy, SolarBuild, World, WorldConfig};
use serde_json::{Value, json};

use super::*;
use crate::product_events::tdb_of_text;
use crate::product_ui::utc_of;

struct Data {
    root: pandora_data::DataRoot,
    set: Arc<pandora_data::DataSet>,
}

fn data() -> Data {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = pandora_data::locate_root(Some(&dir), Path::new(".")).expect("racine");
    let set = Arc::new(pandora_data::load(&root).expect("données"));
    Data { root, set }
}

/// Ce qu'une image lit du monde.
struct Shown {
    objects: ObjectStore,
    regions: Vec<Region>,
    log: EventLog,
    t_tdb_s: f64,
}

/// Une image sans fenêtre ; rend les textes peints.
fn frame(
    ctx: &egui::Context,
    ui: &mut Ui,
    data: &Data,
    world: &Shown,
    notices: &[HostNoticeView],
) -> String {
    let categories = pandora_content::builtin().expect("registres").categories;
    let (masses, moons, bodies) = (
        pandora_ui::planet_masses(&data.set),
        pandora_ui::moon_names(&data.set),
        pandora_ui::body_names(&data.set),
    );
    let (statuses, limits, coverages) = (
        EventStatusesView::default(),
        EventLimits::default(),
        pandora_ui::MapCoverages::new(),
    );
    let view = UiView {
        objects: &world.objects,
        regions: &world.regions,
        sources: &data.set.sources,
        categories: &categories,
        t_tdb_s: world.t_tdb_s,
        warp_s_per_s: 1.0,
        paused: false,
        scale_mode: ScaleMode::Real,
        camera_mode: CameraModeRequest::Orbit,
        selected: None,
        selected_state: None,
        selected_star: None,
        notices,
        credits_markdown: "",
        earliest_tdb_s: 0.0,
        clamped: false,
        range_end: false,
        replay_fraction: None,
        selected_state_exact: true,
        utc_of,
        g_m3_per_kg_s2: 6.674_30e-11,
        planet_masses: &masses,
        moon_names: &moons,
        body_names: &bodies,
        event_log: &world.log,
        event_statuses: &statuses,
        event_limits: &limits,
        spawn_presets: &[],
        tdb_of_text,
        file: pandora_ui::FileView::default(),
        camera_arrived: None,
        marker_anchors: &[],
        map_coverages: &coverages,
        unmapped_anchors: &[],
    };
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1920.0, 1080.0),
        )),
        ..Default::default()
    };
    let mut output = ctx.run_ui(input, |root| {
        let inner = root.ctx().clone();
        let _ = ui.frame(&inner, &view);
    });
    output.textures_delta.clear();
    let mut texts = Vec::new();
    for clipped in &output.shapes {
        painted(&clipped.shape, &mut texts);
    }
    texts.join("\n").replace(['\u{2068}', '\u{2069}'], "")
}

fn painted(shape: &egui::Shape, out: &mut Vec<String>) {
    match shape {
        egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| painted(s, out)),
        egui::Shape::Text(text) => out.push(text.galley.text().to_owned()),
        _ => {}
    }
}

fn envelope(id: u64, kind: &str, payload: Value) -> EventEnvelope {
    EventEnvelope {
        id: EventId(id),
        seq: id,
        epoch_tdb_s: 1.0,
        kind: EventKind(kind.to_owned()),
        schema_version: 1,
        origin: EventOrigin::User,
        payload,
    }
}

fn report_view(id: u64, title: &'static str, system: bool) -> HostNoticeView {
    let title = MessageKey::from_static(title);
    let table = system.then(|| {
        Arc::new(SystemReport {
            cause: SystemCause::StarAdded,
            subjects: Vec::new(),
            from_tdb_s: 0.0,
            to_tdb_s: 1.0,
            bodies: Vec::new(),
            counted: BTreeMap::new(),
        })
    });
    HostNoticeView {
        key: title.clone(),
        args: Vec::new(),
        severity: NoticeSeverity::Info,
        report: Some(Report {
            title,
            items: Vec::new(),
            warnings: Vec::new(),
            system: table,
        }),
        event: Some(EventId(id)),
    }
}

fn applied(id: u64) -> HostNoticeView {
    notice_view(HostNotice::EventApplied(EventId(id))).expect("notice")
}

/// Un impact du catalogue et ses deux notices.
fn catalog_impacts(ids: std::ops::Range<u64>) -> (Vec<EventEnvelope>, Vec<HostNoticeView>) {
    let events = ids
        .clone()
        .map(|i| {
            envelope(
                i,
                impact::KIND,
                json!({"target": 0, "projectile": FIRST_TESTMASS_OBJECT_ID + i}),
            )
        })
        .collect();
    let notices = ids
        .flat_map(|i| [report_view(i, "event-report-impact", false), applied(i)])
        .collect();
    (events, notices)
}

#[test]
fn review3_catalogue_impacts_never_push_a_table_out_of_the_queue() {
    let star = envelope(1, create::KIND, json!({"body": "star", "object": 7}));
    let (mut events, impacts) = catalog_impacts(100..200);
    events.insert(0, star);
    let log = EventLog::from_envelopes(events).expect("journal");
    let mut ui = Ui::new(Catalog::new(Lang::En).expect("catalogue"));
    let mut queue = Vec::new();
    let table = report_view(1, "event-report-spawn", true);
    enqueue(&mut ui, &mut queue, [table.clone(), applied(1)], &log);
    for notice in impacts {
        enqueue(&mut ui, &mut queue, [notice], &log);
    }
    assert_eq!(queue.len(), MAX_NOTICES);
    assert!(queue.contains(&table), "la ligne de l'étoile créée reste");
}

#[test]
fn review3_every_table_of_a_burst_is_kept_however_many_notices_come_with_it() {
    let stars: Vec<u64> = (1..=80).collect();
    let (mut events, mut burst) = catalog_impacts(1_000..1_100);
    for &i in &stars {
        events.push(envelope(
            i,
            create::KIND,
            json!({"body": "star", "object": i}),
        ));
        burst.insert(0, report_view(i, "event-report-spawn", true));
    }
    let log = EventLog::from_envelopes(events).expect("journal");
    let mut ui = Ui::new(Catalog::new(Lang::En).expect("catalogue"));
    let mut queue = Vec::new();
    enqueue(&mut ui, &mut queue, burst, &log);
    let data = data();
    let world = Shown {
        objects: ObjectStore::empty(),
        regions: Vec::new(),
        log,
        t_tdb_s: 10.0,
    };
    frame(&egui::Context::default(), &mut ui, &data, &world, &queue);
    let lost: Vec<u64> = stars
        .into_iter()
        .filter(|&i| !ui.holds_report(EventId(i)))
        .collect();
    assert!(lost.is_empty(), "rapports perdus : {lost:?}");
}

/// Construit le monde du produit, sans masses-tests.
fn solar(data: &Data) -> World {
    let registries = Arc::new(pandora_content::builtin().expect("registres"));
    let build = SolarBuild {
        root: &data.root,
        ds: &data.set,
        test_masses: None,
        origin: solar_system_origin(),
        cfg: WorldConfig {
            snapshot_policy: SnapshotPolicy::default(),
            threads: 2,
        },
    };
    World::new_solar(registries, &build, 0.0, &mut |_| {}).expect("monde")
}

#[test]
fn e2e_a_star_created_then_removed_reaches_the_screen_with_its_table() {
    let data = data();
    let host = spawn(solar(&data), data.root.clone(), Arc::clone(&data.set)).expect("hôte");
    let mut ui = Ui::new(Catalog::new(Lang::En).expect("catalogue"));
    let mut advance = AdvanceHost::default();
    let mut queue = Vec::new();
    let mut tables: Vec<(EventId, SystemCause)> = Vec::new();
    let mut pump = |ui: &mut Ui, queue: &mut Vec<HostNoticeView>, wanted: usize| {
        let begun = Instant::now();
        while tables.len() < wanted {
            for notice in host.notices() {
                if let HostNotice::Report(id, report) = &notice
                    && let Some(system) = &report.system
                {
                    tables.push((*id, system.cause));
                }
                let log = host.events().log;
                route(ui, &mut advance, queue, &log, Vec::new(), &notice);
            }
            assert!(
                begun.elapsed() < Duration::from_secs(60),
                "{tables:?} {queue:?}"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        tables.clone()
    };
    let submit = |kind: &str, payload: Value| {
        host.send(HostCommand::SubmitNow {
            kind: EventKind(kind.to_owned()),
            payload,
        })
        .expect("envoi");
    };
    host.send(HostCommand::SetWarp(3600.0)).expect("envoi");
    submit(
        create::KIND,
        json!({ "object": FIRST_RUNTIME_OBJECT_ID, "region": 0, "name": "Nova", "body": "star",
            "mass_solar": 0.5, "trajectory": { "frame": "barycentric",
            "state": { "position_m": [3.0e14, 0.0, 0.0], "velocity_m_per_s": [0.0, 500.0, 0.0] } } }),
    );
    pump(&mut ui, &mut queue, 1);
    submit(remove::KIND, json!({ "object": FIRST_RUNTIME_OBJECT_ID }));
    let got = pump(&mut ui, &mut queue, 2);
    assert_eq!(
        got.iter().map(|t| t.1).collect::<Vec<_>>(),
        [SystemCause::StarAdded, SystemCause::StarRemoved]
    );

    let world = Shown {
        objects: host.objects(),
        regions: Vec::new(),
        log: host.events().log,
        // Après les deux événements : la date affichée les a atteints.
        t_tdb_s: 1.0e7,
    };
    let ctx = egui::Context::default();
    let banner = frame(&ctx, &mut ui, &data, &world, &queue);
    let banner = format!("{banner}\n{}", frame(&ctx, &mut ui, &data, &world, &queue));
    assert!(banner.contains("Star created: Nova."), "{banner}");
    assert!(banner.contains("Star removed: Nova."), "{banner}");
    pandora_ui::panels::events::request_report(&ctx, got[1].0);
    // La fenêtre prend sa taille en quelques images.
    for _ in 0..8 {
        frame(&ctx, &mut ui, &data, &world, &queue);
    }
    let screen = frame(&ctx, &mut ui, &data, &world, &queue);
    assert_eq!(ui.system_table_builds(), 1);
    for text in ["Temperature", "Orbits", "Earth", "removed", "Nova"] {
        assert!(screen.contains(text), "{text} :\n{screen}");
    }
}
