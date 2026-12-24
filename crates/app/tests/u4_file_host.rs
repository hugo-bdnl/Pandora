//! U4c (plan U4 § 4) : la chaîne de fichiers du produit sur un hôte réel, sans fenêtre : le flux (`FileFlow`) fait
//! le travail de la boîte native (réponse injectée), l'ordre part à l'hôte comme `ProductSource` l'envoie, la vue est
//! restaurée par les fonctions de `product_camera` qu'il appelle.
//!
//! | Test | Critère du plan |
//! |---|---|
//! | `save_game_then_load_restores_the_world_and_the_view` | c1, c7 |
//! | `export_then_import_scenario_restores_the_world_and_the_view` | c1b |
//! | `a_refused_load_or_import_leaves_everything_intact` | c2 |
//! | `a_file_without_a_view_keeps_the_camera` | c6 |

mod support;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use pandora_app::file_dialog::{DialogKind, FileKind, PendingDialog};
use pandora_app::product_camera::{initial_rig, nav_targets, restored_rig, view_state_of};
use pandora_app::product_file::{FileFlow, FileOrder, replaces_world, scenario_config};
use pandora_i18n::{Arg, Catalog, Lang};
use pandora_navigation::{CameraMode, CameraRig, NavInput};
use pandora_world::{FrameState, HostCommand, HostHandle, HostNotice};
use support::{EARTH, Fixture, MOON};

const TIMEOUT: Duration = Duration::from_secs(180);

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("pandora-u4c-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("user")).expect("dossier");
    dir
}

/// Hôte du produit : échantillon de masses-tests, configuration de fichiers installée, en pause et stabilisé.
fn start(fx: &Fixture) -> HostHandle {
    let host = fx.host(true);
    host.set_scenario_config(scenario_config());
    host.send(HostCommand::Pause(true)).expect("pause");
    settle(&host);
    host
}

/// Hachage d'un monde témoin, sans événement, amené exactement à `date`. Pas celui de l'hôte : son monde a pu calculer un
/// peu en avance avant la pause, alors que les fichiers portent la date présentée.
fn hash_at(fx: &Fixture, date: f64) -> [u8; 32] {
    let mut twin = fx.world(true);
    twin.advance_to(date).expect("témoin");
    twin.state_hash()
}

fn settle(host: &HostHandle) {
    let begun = Instant::now();
    let mut last = f64::NAN;
    loop {
        assert!(begun.elapsed() < TIMEOUT, "l'hôte ne se stabilise pas");
        std::thread::sleep(Duration::from_millis(30));
        let time = host.time_tdb_s();
        if host.clock().is_paused() && time == last {
            return;
        }
        last = time;
    }
}

/// Un événement de l'utilisateur appliqué à la date présentée. Comme les tests de U3 : le monde calcule en avance sur
/// la date affichée tant que l'horloge tourne ; la pause vient avant l'ordre, sinon il resterait planifié.
fn submit_user_event(host: &HostHandle) {
    host.send(HostCommand::Pause(false)).expect("marche");
    let begun = Instant::now();
    while host.time_tdb_s() <= host.present_tdb_s().0 + 0.05 {
        assert!(
            begun.elapsed() < TIMEOUT,
            "le monde ne calcule pas en avance"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
    host.send(HostCommand::Pause(true)).expect("pause");
    while !host.clock().is_paused() {
        std::thread::sleep(Duration::from_millis(2));
    }
    host.send(HostCommand::SubmitNow {
        kind: pandora_events::EventKind("modify-body".into()),
        payload: serde_json::json!({
            "object": MOON.0,
            "properties": [{ "key": "mass", "value_si": 7.0e22, "unit": "Kg" }],
        }),
    })
    .expect("événement");
}

/// Notices jusqu'à la première qui n'est pas un `Progress` ; rend aussi le nombre de `Progress` vus.
fn outcome(host: &HostHandle) -> (HostNotice, usize) {
    let begun = Instant::now();
    let mut progress = 0;
    loop {
        assert!(begun.elapsed() < TIMEOUT, "aucune notice");
        for n in host.notices() {
            if matches!(n, HostNotice::Progress { .. }) {
                progress += 1;
            } else if matches!(&n, HostNotice::Notice { key, .. } if key.0 == "world-publish-failed")
            {
                // Bruit d'un hôte sans présentateur (aucune image lue pendant que l'horloge tourne) : ignoré.
            } else {
                return (n, progress);
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Le chemin du produit : une boîte répond `picked`, le flux rend l'ordre, l'hôte le reçoit avec la vue du rig.
fn run_dialog(host: &HostHandle, dialog: DialogKind, picked: &Path, rig: &CameraRig, root: &Path) {
    let flow = FileFlow::Idle.begun(|| PendingDialog::answered(dialog, Some(picked.to_path_buf())));
    let stepped = flow.step(root, |_, _| panic!("aucune confirmation attendue"));
    assert!(stepped.notices.is_empty(), "{:?}", stepped.notices);
    let order = stepped.order.expect("ordre à l'hôte");
    assert!(stepped.flow.view(true).busy);
    host.send(order.command(Some(view_state_of(rig))))
        .expect("ordre");
}

fn frame_of(host: &HostHandle) -> FrameState {
    let (t, _) = host.present_tdb_s();
    let mut frame = FrameState {
        t_tdb_s: t,
        objects: Vec::new(),
        test_mass_positions: Vec::new(),
        fidelity_by_region: Vec::new(),
    };
    host.latest_into(t, &mut frame);
    assert!(!frame.objects.is_empty(), "image publiée vide");
    frame
}

fn neutral() -> NavInput {
    pandora_app::nav_input::InputAccumulator::new()
        .take_frame([1600, 900])
        .0
}

/// Caméra en orbite autour de la Terre, une image faite (comme le produit au démarrage).
fn orbiting_earth(host: &HostHandle) -> CameraRig {
    let frame = frame_of(host);
    let (targets, _) = nav_targets(&frame, 1.0);
    let rig = initial_rig(&frame, 1.0).expect("Terre");
    rig.update(&neutral(), &targets, &[], 0.0).0
}

/// Angle entre deux orientations unitaires, par la norme de la différence des composantes (corde, égale à l'angle à
/// l'ordre 3 près) : `acos` du produit scalaire perd la moitié des chiffres près de 1 (2e-8 rad pour deux quaternions
/// égaux).
fn quat_angle(a: pandora_coords::glam::DQuat, b: pandora_coords::glam::DQuat) -> f64 {
    let d = if a.dot(b) < 0.0 { a + b } else { a - b };
    d.length()
}

fn save_dialog(kind: FileKind) -> DialogKind {
    DialogKind::Save {
        kind,
        suggested: "s".to_owned(),
    }
}

fn cleanup(dir: &Path) {
    let _ = std::fs::remove_dir_all(dir);
}

/// Pose d'une caméra restaurée après la première image : écart à la pose d'origine (m), distance à la Terre (m).
fn restored_error(host: &HostHandle, original: &CameraRig) -> (f64, f64, f64) {
    let view = host.imported_view().expect("vue retenue par l'hôte");
    let frame = frame_of(host);
    let (targets, _) = nav_targets(&frame, 1.0);
    let objects = host.objects();
    let (rig, restored) = restored_rig(original, Some(&view), |id| objects.get(id).is_some());
    assert!(restored);
    let (rig, _) = rig.update(&neutral(), &targets, &[], 0.0);
    assert_eq!(rig.mode(), CameraMode::Orbit { target: EARTH });
    let (a, b) = (rig.view(), original.view());
    let moved = pandora_coords::UniversePos::delta_m(a.position, b.position).length();
    let earth = frame
        .objects
        .iter()
        .find(|o| o.id == EARTH)
        .expect("Terre")
        .position;
    let distance = pandora_coords::UniversePos::delta_m(earth, a.position).length();
    (moved, distance, quat_angle(a.orientation, b.orientation))
}

#[test]
fn save_game_then_load_restores_the_world_and_the_view() {
    let fx = Fixture::load();
    let host = start(&fx);
    let dir = scratch("c1");
    let rig = orbiting_earth(&host);
    let date = host.present_tdb_s().0;
    let hash = hash_at(&fx, date);
    // `a.json` : le flux normalise en `a.pandora-save`.
    run_dialog(
        &host,
        save_dialog(FileKind::Game),
        &dir.join("user").join("a.json"),
        &rig,
        &dir,
    );
    let (saved, _) = outcome(&host);
    let path = dir.join("user").join("a.pandora-save");
    assert!(
        matches!(&saved, HostNotice::GameSaved(p) if *p == path),
        "{saved:?}"
    );
    assert!(path.is_file());
    // Le monde diverge : une semaine plus tard, une autre caméra.
    host.send(HostCommand::SetWarp(86_400.0)).expect("vitesse");
    host.send(HostCommand::Pause(false)).expect("marche");
    let begun = Instant::now();
    while host.present_tdb_s().0 < date + 7.0 * 86_400.0 {
        assert!(begun.elapsed() < TIMEOUT, "l'horloge n'avance pas");
        std::thread::sleep(Duration::from_millis(20));
    }
    host.send(HostCommand::Pause(true)).expect("pause");
    settle(&host);
    assert_ne!(host.state_hash(), hash);
    let elsewhere = rig.with_mode(pandora_navigation::CameraModeRequest::Free);
    // Charger : boîte « Ouvrir », ordre `LoadGame`, notice, vue restaurée.
    run_dialog(
        &host,
        DialogKind::Open {
            kind: FileKind::Game,
        },
        &path,
        &elsewhere,
        &dir,
    );
    let (loaded, progress) = outcome(&host);
    assert!(matches!(&loaded, HostNotice::GameLoaded(_)), "{loaded:?}");
    assert!(replaces_world(&loaded));
    settle(&host);
    assert_eq!(host.state_hash(), hash, "état identique (D7)");
    assert_eq!(host.present_tdb_s().0, date, "même date");
    assert!(
        progress <= 2,
        "{progress} notices de progression : aucun rejeu attendu"
    );
    let (moved, distance, angle) = restored_error(&host, &elsewhere);
    println!(
        "c1 : pose à {moved:e} m ({:e} relatif), orientation à {angle:e} rad, {progress} Progress",
        moved / distance
    );
    assert!(moved < 1.0e-3 && moved / distance < 1.0e-9, "{moved} m");
    assert!(angle < 1.0e-12, "{angle} rad");
    // c7 : la limite d'historique vue par l'interface est celle de l'hôte.
    let mut cache = pandora_app::product_events::EventsCache::ready(&fx.data);
    cache = cache.refreshed(&host, &fx.data, &[loaded]);
    assert_eq!(cache.statuses.history_until, host.history_until());
    host.stop().expect("arrêt");
    cleanup(&dir);
}

#[test]
fn the_history_bound_reaches_the_ui() {
    let fx = Fixture::load();
    let host = start(&fx);
    let dir = scratch("c7");
    let rig = orbiting_earth(&host);
    // Un événement de l'utilisateur au journal, puis une partie : une fois chargée, il est historique.
    submit_user_event(&host);
    let (applied, _) = outcome(&host);
    assert!(
        matches!(applied, HostNotice::EventApplied(_)),
        "{applied:?}"
    );
    // Le temps passe : l'événement est derrière la date enregistrée, donc dans l'historique de la partie.
    let after = host.present_tdb_s().0 + 600.0;
    host.send(HostCommand::SetWarp(3_600.0)).expect("vitesse");
    host.send(HostCommand::Pause(false)).expect("marche");
    let begun = Instant::now();
    while host.present_tdb_s().0 < after {
        assert!(begun.elapsed() < TIMEOUT, "l'horloge n'avance pas");
        let _ = frame_of(&host);
        std::thread::sleep(Duration::from_millis(20));
    }
    host.send(HostCommand::Pause(true)).expect("pause");
    settle(&host);
    let path = dir.join("user").join("h.pandora-save");
    run_dialog(&host, save_dialog(FileKind::Game), &path, &rig, &dir);
    assert!(matches!(outcome(&host).0, HostNotice::GameSaved(_)));
    host.send(HostCommand::LoadGame(path)).expect("charge");
    let (loaded, _) = outcome(&host);
    assert!(matches!(&loaded, HostNotice::GameLoaded(_)), "{loaded:?}");
    let bound = host.history_until();
    assert!(bound.is_some(), "un événement chargé est historique");
    let cache = pandora_app::product_events::EventsCache::ready(&fx.data).refreshed(
        &host,
        &fx.data,
        &[loaded],
    );
    assert_eq!(cache.statuses.history_until, bound);
    host.stop().expect("arrêt");
    cleanup(&dir);
}

#[test]
fn export_then_import_scenario_restores_the_world_and_the_view() {
    let fx = Fixture::load();
    let host = start(&fx);
    let dir = scratch("c1b");
    let rig = orbiting_earth(&host);
    let date = host.present_tdb_s().0;
    let hash = hash_at(&fx, date);
    run_dialog(
        &host,
        save_dialog(FileKind::Scenario),
        &dir.join("user").join("s"),
        &rig,
        &dir,
    );
    let (exported, _) = outcome(&host);
    let path = dir.join("user").join("s.pandora.json");
    assert!(
        matches!(&exported, HostNotice::Exported(p) if *p == path),
        "{exported:?}"
    );
    let elsewhere = rig.with_mode(pandora_navigation::CameraModeRequest::Free);
    run_dialog(
        &host,
        DialogKind::Open {
            kind: FileKind::Scenario,
        },
        &path,
        &elsewhere,
        &dir,
    );
    let (imported, _) = outcome(&host);
    assert!(matches!(&imported, HostNotice::Imported(_)), "{imported:?}");
    assert!(replaces_world(&imported));
    settle(&host);
    assert_eq!(host.present_tdb_s().0, date);
    assert_eq!(host.state_hash(), hash);
    let (moved, distance, angle) = restored_error(&host, &elsewhere);
    println!(
        "c1b : pose à {moved:e} m ({:e} relatif), {angle:e} rad",
        moved / distance
    );
    assert!(moved < 1.0e-3 && moved / distance < 1.0e-9);
    assert!(angle < 1.0e-12);
    host.stop().expect("arrêt");
    cleanup(&dir);
}

/// Écrit une variante abîmée de `good` et rend son chemin.
fn damaged(good: &Path, how: &str, dir: &Path) -> PathBuf {
    let mut bytes = std::fs::read(good).expect("fichier");
    let name = match how {
        "tronque" => {
            bytes.truncate(bytes.len() / 2);
            "tronque"
        }
        "version-99" => {
            if bytes.starts_with(b"PNDRSAVE") {
                bytes[8..12].copy_from_slice(&99_u32.to_le_bytes());
            } else {
                let text = String::from_utf8(bytes).expect("JSON");
                assert!(text.contains("\"version\": 2"), "{}", &text[..200]);
                bytes = text
                    .replacen("\"version\": 2", "\"version\": 99", 1)
                    .into_bytes();
            }
            "version-99"
        }
        "generateur" => {
            let text = String::from_utf8(bytes).expect("JSON");
            assert!(text.contains("\"generators\": []"));
            bytes = text
                .replacen(
                    "\"generators\": []",
                    "\"generators\": [[\"procgen-inconnu\", 1]]",
                    1,
                )
                .into_bytes();
            "generateur"
        }
        other => panic!("{other}"),
    };
    let extension = good.extension().expect("extension").to_string_lossy();
    let path = dir.join(format!("{name}.{extension}"));
    std::fs::write(&path, bytes).expect("écriture");
    path
}

#[test]
fn a_refused_load_or_import_leaves_everything_intact() {
    let fx = Fixture::load();
    let host = start(&fx);
    let dir = scratch("c2");
    let rig = orbiting_earth(&host);
    let game = dir.join("user").join("ok.pandora-save");
    let scenario = dir.join("user").join("ok.pandora.json");
    run_dialog(&host, save_dialog(FileKind::Game), &game, &rig, &dir);
    assert!(matches!(outcome(&host).0, HostNotice::GameSaved(_)));
    run_dialog(
        &host,
        save_dialog(FileKind::Scenario),
        &scenario,
        &rig,
        &dir,
    );
    assert!(matches!(outcome(&host).0, HostNotice::Exported(_)));
    // Un événement de l'utilisateur au journal, pour que « journal intact » ait un sens.
    submit_user_event(&host);
    assert!(matches!(outcome(&host).0, HostNotice::EventApplied(_)));
    settle(&host);

    let mut cases: Vec<(FileKind, PathBuf)> = vec![
        (FileKind::Game, damaged(&game, "tronque", &dir)),
        (FileKind::Game, damaged(&game, "version-99", &dir)),
        (FileKind::Game, dir.join("absent.pandora-save")),
        (FileKind::Scenario, damaged(&scenario, "tronque", &dir)),
        (FileKind::Scenario, damaged(&scenario, "version-99", &dir)),
        (FileKind::Scenario, dir.join("absent.pandora.json")),
    ];
    // Le produit n'a aucun générateur procédural (CA-64) : un fichier qui en cite un est refusé.
    cases.push((FileKind::Scenario, damaged(&scenario, "generateur", &dir)));

    let before = (
        host.state_hash(),
        host.time_tdb_s(),
        host.clock().is_paused(),
        host.clock().warp_s_per_s(),
        host.event_log().len(),
        host.events().applied,
        view_state_of(&rig),
    );
    let catalogs = [
        Catalog::new(Lang::En).expect("en"),
        Catalog::new(Lang::Fr).expect("fr"),
    ];
    for (kind, file) in cases {
        let flow = FileFlow::Idle
            .begun(|| PendingDialog::answered(DialogKind::Open { kind }, Some(file.clone())));
        let order = flow
            .step(&dir, |_, _| panic!("pas de confirmation"))
            .order
            .expect("ordre");
        host.send(order.command(Some(view_state_of(&rig))))
            .expect("ordre");
        let (refused, _) = outcome(&host);
        let HostNotice::Rejected { key, args } = &refused else {
            panic!("{} : attendu un refus, reçu {refused:?}", file.display());
        };
        assert!(!replaces_world(&refused));
        // Une notice traduite dans les deux langues, sans clé nue.
        let args: Vec<(&str, Arg<'_>)> = args
            .iter()
            .map(|(k, v)| (k.as_str(), Arg::Str(v)))
            .collect();
        for catalog in &catalogs {
            let text = catalog.tr(&key.0, &args);
            assert!(
                !text.contains('⟦'),
                "{} : clé {key:?} sans texte",
                file.display()
            );
        }
        println!(
            "c2 : {} -> {}",
            file.file_name().unwrap().to_string_lossy(),
            key.0
        );
        // Le flux revient au repos sur le refus ; rien n'a bougé.
        let working = FileFlow::Working {
            file: "x".to_owned(),
        };
        assert!(working.after(&refused).is_idle());
        settle(&host);
        let after = (
            host.state_hash(),
            host.time_tdb_s(),
            host.clock().is_paused(),
            host.clock().warp_s_per_s(),
            host.event_log().len(),
            host.events().applied,
            view_state_of(&rig),
        );
        assert_eq!(before, after, "{}", file.display());
    }
    host.stop().expect("arrêt");
    cleanup(&dir);
}

#[test]
fn a_file_without_a_view_keeps_the_camera() {
    let fx = Fixture::load();
    let host = start(&fx);
    let rig = orbiting_earth(&host);
    // Démo ou scénario sans vue : l'hôte ne retient aucune vue, la caméra reste telle quelle.
    host.send(HostCommand::Export(
        scratch("c6").join("user").join("sans-vue.pandora.json"),
    ))
    .expect("export sans vue");
    let (exported, _) = outcome(&host);
    let HostNotice::Exported(path) = exported else {
        panic!("{exported:?}");
    };
    host.send(HostCommand::Import(path.clone()))
        .expect("import");
    assert!(matches!(outcome(&host).0, HostNotice::Imported(_)));
    assert_eq!(host.imported_view(), None);
    let (kept, restored) = restored_rig(&rig, host.imported_view().as_ref(), |_| true);
    assert!(!restored);
    assert_eq!(kept.view(), rig.view());
    assert_eq!(kept.mode(), rig.mode());
    let _ = FileOrder::Import(path.clone()).command(None);
    host.stop().expect("arrêt");
    cleanup(path.parent().and_then(Path::parent).expect("dossier"));
}
