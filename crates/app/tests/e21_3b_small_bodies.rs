//! E2.1, lot 3b (CA-208) : un astéroïde créé, trop léger pour attirer les autres, sur un hôte réel avec les masses-tests du
//! jeu : publié avec son disque, cherchable, rejoint et suivi en vol ; après suppression, la caméra ne saute pas.

mod support;

use std::path::Path;
use std::time::{Duration, Instant};

use pandora_app::bridge::{ShapeTable, bridge};
use pandora_app::dispatch::{DispatchState, TimeContext, dispatch};
use pandora_app::product_camera::nav_targets;
use pandora_app::product_file::scenario_config;
use pandora_i18n::{Catalog, Lang};
use pandora_model::ObjectId;
use pandora_navigation::{CameraMode, CameraModeRequest, CameraRig, KeyState, NavInput};
use pandora_render::markers::apparent_diameter_px;
use pandora_ui::UiCommand;
use pandora_ui::names::search_entries;
use pandora_world::{FrameState, HostCommand, HostHandle, HostNotice};
use support::{EARTH, Fixture};

const TIMEOUT: Duration = Duration::from_secs(60);
const ROCK: ObjectId = ObjectId(1 << 32);
const RADIUS_M: f64 = 500.0;

fn until(what: &str, mut condition: impl FnMut() -> bool) {
    let begun = Instant::now();
    while begun.elapsed() < TIMEOUT {
        if condition() {
            return;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    panic!("condition jamais atteinte : {what}");
}

fn route(host: &HostHandle, command: UiCommand) {
    let time = TimeContext {
        present_tdb_s: host.present_tdb_s().0,
        earliest_tdb_s: host.earliest_tdb_s(),
    };
    let done = dispatch(&DispatchState::default(), command, Path::new("user"), &time);
    assert!(done.notices.is_empty(), "{:?}", done.notices);
    for order in done.host {
        host.send(order).expect("ordre");
    }
}

/// Image à la date présentée ; `None` tant que la vue publiée ne la couvre pas (rejeu en cours).
fn try_frame(host: &HostHandle) -> Option<FrameState> {
    let mut frame = FrameState {
        t_tdb_s: 0.0,
        objects: Vec::new(),
        test_mass_positions: Vec::new(),
        fidelity_by_region: Vec::new(),
    };
    host.view()?
        .publish(host.present_tdb_s().0, &mut frame)
        .ok()?;
    Some(frame)
}

fn frame(host: &HostHandle) -> FrameState {
    try_frame(host).expect("image")
}

fn published(host: &HostHandle) -> Option<bool> {
    try_frame(host).map(|f| f.objects.iter().any(|o| o.id == ROCK))
}

fn searchable(fx: &Fixture, host: &HostHandle) -> Vec<ObjectId> {
    let catalog = Catalog::new(Lang::Fr).expect("catalogue");
    search_entries(&host.objects(), &fx.registries.categories, &catalog)
        .iter()
        .map(|e| e.id)
        .collect()
}

fn step(rig: CameraRig, frame: &FrameState) -> CameraRig {
    let input = NavInput {
        drag_px: [0.0; 2],
        pan_px: [0.0; 2],
        scroll: 0.0,
        keys: KeyState::default(),
        click_px: None,
        viewport_px: [1920, 1080],
        cancel: false,
    };
    rig.update(&input, &nav_targets(frame, 1.0).0, &[], 0.1).0
}

#[test]
fn ca208_a_created_light_asteroid_is_found_drawn_reached_and_followed() {
    let fx = Fixture::load();
    let host = fx.host(true);
    host.set_scenario_config(scenario_config());
    host.send(HostCommand::Pause(false)).expect("reprise");
    until("le monde calcule en avance", || {
        !host.clock().is_paused() && host.time_tdb_s() > host.present_tdb_s().0 + 0.05
    });
    host.send(HostCommand::Pause(true)).expect("pause");
    until("pause", || host.clock().is_paused());
    let listed_before = searchable(&fx, &host);
    let payload = serde_json::json!({
        "object": ROCK.0, "kind": "asteroid", "name": "Caillou", "region": 0,
        "mass_kg": 1.0e12, "radius_m": RADIUS_M,
        "trajectory": {"frame": "relative", "reference": EARTH.0, "state": {
            "position_m": [1.0e8, 0.0, 0.0], "velocity_m_per_s": [0.0, 1000.0, 0.0]}},
    });
    route(
        &host,
        UiCommand::SubmitNow {
            kind: "spawn-body".to_owned(),
            payload,
        },
    );
    until("astéroïde publié", || published(&host) == Some(true));

    // Recherche : lui seul s'ajoute, aucune des masses-tests du jeu.
    let listed = searchable(&fx, &host);
    assert_eq!(listed.len(), listed_before.len() + 1);
    assert!(listed.contains(&ROCK));
    assert!(
        host.objects().iter().count() > listed.len(),
        "masses-tests réelles hors liste"
    );

    // De près : un disque à sa taille réelle ; la fiche a son état.
    let image = frame(&host);
    let drawn = bridge(&image, &ShapeTable::default());
    let body = drawn
        .bodies
        .iter()
        .find(|b| b.key == ROCK.0)
        .expect("disque");
    assert_eq!(body.radius_m, RADIUS_M);
    assert!(host.state_of(ROCK, image.t_tdb_s).is_some());

    // Vol puis suivi, sans toucher à l'état physique.
    let hash = host.state_hash();
    let start = pandora_app::product_camera::initial_rig(&image, 1.0).expect("vue de départ");
    let mut rig = step(start, &image).fly_to(ROCK);
    for _ in 0..600 {
        rig = step(rig, &image);
        if !matches!(rig.mode(), CameraMode::FlyTo { .. }) {
            break;
        }
    }
    rig = step(rig.with_mode(CameraModeRequest::Follow), &image);
    assert_eq!(rig.mode(), CameraMode::Follow { target: ROCK });
    assert_eq!(host.state_hash(), hash);
    // À l'arrivée, le disque se voit : plus de 100 px de haut en 1080p, donc plus de marqueur.
    let px = apparent_diameter_px(&rig.view(), body.position, RADIUS_M, 1080);
    assert!(px > 100.0, "{px} px");

    // Retour arrière avant la création : pas encore là, ni dessiné ; rejoué au retour, il revient.
    let created_t = frame(&host).t_tdb_s;
    host.send(HostCommand::Rewind(host.earliest_tdb_s()))
        .expect("retour");
    until("avant la création", || published(&host) == Some(false));
    assert!(!searchable(&fx, &host).contains(&ROCK));
    host.send(HostCommand::Pause(false)).expect("reprise");
    until("rejoué", || {
        host.present_tdb_s().0 > created_t && published(&host) == Some(true)
    });
    host.send(HostCommand::Pause(true)).expect("pause");
    until("pause", || host.clock().is_paused());
    assert!(searchable(&fx, &host).contains(&ROCK));

    // Rechargement de la partie : toujours trouvé et dessiné.
    let path = std::env::temp_dir().join(format!(
        "pandora-e21-3b-{}.pandora-save",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&path);
    host.send(HostCommand::SaveGame {
        path: path.clone(),
        view: None,
    })
    .expect("enregistrer");
    until("partie enregistrée", || {
        host.notices()
            .iter()
            .any(|n| matches!(n, HostNotice::GameSaved(_)))
    });
    host.send(HostCommand::LoadGame(path.clone()))
        .expect("charger");
    until("partie chargée", || {
        host.notices()
            .iter()
            .any(|n| matches!(n, HostNotice::GameLoaded(_)))
    });
    let _ = std::fs::remove_file(&path);
    until("astéroïde publié après rechargement", || {
        published(&host) == Some(true)
    });
    assert!(searchable(&fx, &host).contains(&ROCK));

    // Suppression : plus trouvé, plus dessiné ; la caméra reste où elle est et devient libre.
    let pose = rig.view();
    route(
        &host,
        UiCommand::SubmitNow {
            kind: "remove-body".to_owned(),
            payload: serde_json::json!({"object": ROCK.0}),
        },
    );
    until("astéroïde retiré", || published(&host) == Some(false));
    assert!(!searchable(&fx, &host).contains(&ROCK));
    let image = frame(&host);
    assert!(
        bridge(&image, &ShapeTable::default())
            .bodies
            .iter()
            .all(|b| b.key != ROCK.0)
    );
    let rig = step(rig, &image);
    assert_eq!(rig.mode(), CameraMode::Free);
    assert_eq!(rig.view().position, pose.position);
}
