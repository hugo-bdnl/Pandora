//! CA-138 volet produit, sur un hôte réel démarré juste avant la fin de la simulation (12077, ADR-0033 § 2), et lu par `read_host_frame` comme le
//! produit le lit : la fin de plage se lit sur la date PUBLIÉE (`product::at_range_end`), l'horloge est mise en pause par
//! l'hôte lui-même (`Worker::produce`, aucune commande), et un retour arrière, un chargement ou une reprise ne laissent
//! aucune pause résiduelle. Aucune attente murale fixe : chaque attente est une condition sondée avec délai maximal.

mod support;

use std::time::{Duration, Instant};

use pandora_app::product::{at_range_end, read_host_frame, request_next_frame};
use pandora_world::time::SIM_MAX_TDB_S;
use pandora_world::{FrameState, HostCommand, HostHandle, HostNotice};
use support::Fixture;

const TIMEOUT: Duration = Duration::from_secs(120);

fn until(what: &str, mut condition: impl FnMut() -> bool) {
    let begun = Instant::now();
    while !condition() {
        assert!(
            begun.elapsed() < TIMEOUT,
            "condition jamais atteinte : {what}"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn empty() -> FrameState {
    FrameState {
        t_tdb_s: 0.0,
        objects: Vec::new(),
        test_mass_positions: Vec::new(),
        fidelity_by_region: Vec::new(),
    }
}

/// Une image du produit : lecture de l'image demandée, puis demande de la suivante.
fn pump(host: &HostHandle, frame: &mut FrameState) {
    let _ = read_host_frame(host, frame);
    request_next_frame(host);
}

/// Hôte parti `span_s` secondes avant la borne, vitesse `span_s` s/s (la borne est atteinte en ~1 s réelle).
fn start(fx: &Fixture, span_s: f64) -> HostHandle {
    let host = fx.host_far(SIM_MAX_TDB_S - span_s);
    host.send(HostCommand::SetWarp(span_s)).expect("vitesse");
    host
}

fn run_to_the_end(host: &HostHandle, frame: &mut FrameState) {
    until("image publiée à la borne", || {
        pump(host, frame);
        at_range_end(frame.t_tdb_s)
    });
}

fn game_notice(host: &HostHandle, saved: bool) {
    until("notice de partie", || {
        host.notices().iter().any(|n| match n {
            HostNotice::GameSaved(_) => saved,
            HostNotice::GameLoaded(_) => !saved,
            HostNotice::Rejected { key, .. } => panic!("refus : {key:?}"),
            _ => false,
        })
    });
}

fn save(host: &HostHandle, path: &std::path::Path) {
    host.send(HostCommand::SaveGame {
        path: path.to_path_buf(),
        view: None,
    })
    .expect("enregistre");
    game_notice(host, true);
}

fn load(host: &HostHandle, path: &std::path::Path) {
    host.send(HostCommand::LoadGame(path.to_path_buf()))
        .expect("charge");
    game_notice(host, false);
}

fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("pandora-e12-3d-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dossier");
    dir
}

#[test]
fn the_published_date_reaches_the_bound_and_the_host_pauses_the_clock() {
    let fx = Fixture::load();
    let host = start(&fx, 1.0e6);
    let mut frame = empty();
    run_to_the_end(&host, &mut frame);
    assert_eq!(frame.t_tdb_s, SIM_MAX_TDB_S);
    until("horloge en pause (par l'hôte)", || {
        host.clock().is_paused()
    });
    // Stable : aucune image suivante ne bouge ni ne relance.
    for _ in 0..20 {
        pump(&host, &mut frame);
        assert_eq!(frame.t_tdb_s, SIM_MAX_TDB_S);
        assert!(host.clock().is_paused());
    }
    // Reprendre sur place : l'hôte repose aussitôt la pause, la date publiée reste à la borne.
    host.send(HostCommand::Pause(false)).expect("reprise");
    until("pause reposée", || {
        pump(&host, &mut frame);
        assert!(at_range_end(frame.t_tdb_s), "clignotement de la date");
        host.clock().is_paused()
    });
    host.stop().expect("arrêt");
}

#[test]
fn a_wanted_date_at_the_bound_with_a_late_world_is_not_the_end_of_the_range() {
    let fx = Fixture::load();
    // Monde à ~11 jours de la borne, instant voulu borné à la borne : l'image publiée est celle du monde (en retard).
    let host = fx.host_far(SIM_MAX_TDB_S - 1.0e6);
    host.send(HostCommand::Pause(true)).expect("pause");
    until("horloge en pause", || host.clock().is_paused());
    let mut frame = empty();
    host.request_frame(SIM_MAX_TDB_S, true);
    let read = read_host_frame(&host, &mut frame);
    assert!(read.clamped && read.stale && !read.published);
    assert!(frame.t_tdb_s < SIM_MAX_TDB_S);
    assert!(
        !at_range_end(frame.t_tdb_s),
        "fin de plage lue sur l'instant voulu"
    );
    // L'hôte ne met rien en pause ni ne repose l'horloge : le monde n'a pas atteint la borne.
    assert!(host.time_tdb_s() < SIM_MAX_TDB_S);
    host.send(HostCommand::Pause(false)).expect("marche");
    until("l'horloge repart", || !host.clock().is_paused());
    assert!(host.present_tdb_s().0 < SIM_MAX_TDB_S);
    host.stop().expect("arrêt");
}

#[test]
fn a_rewind_from_the_bound_then_a_resume_advances_without_a_residual_pause() {
    let fx = Fixture::load();
    let host = start(&fx, 1.0e6);
    let mut frame = empty();
    run_to_the_end(&host, &mut frame);
    until("horloge en pause", || host.clock().is_paused());
    let back = SIM_MAX_TDB_S - 1000.0;
    host.send(HostCommand::Rewind(back)).expect("retour");
    until("date publiée avant la borne", || {
        pump(&host, &mut frame);
        !at_range_end(frame.t_tdb_s)
    });
    assert!(host.clock().is_paused(), "le retour garde la pause");
    host.send(HostCommand::SetWarp(10.0)).expect("vitesse");
    host.send(HostCommand::Pause(false)).expect("reprise");
    until("la date avance après la reprise", || {
        pump(&host, &mut frame);
        frame.t_tdb_s > back + 2.0
    });
    assert!(!host.clock().is_paused(), "pause résiduelle");
    assert!(!at_range_end(frame.t_tdb_s));
    host.stop().expect("arrêt");
}

#[test]
fn loading_a_game_across_the_bound_leaves_no_residual_pause() {
    let fx = Fixture::load();
    let dir = scratch("across");
    let host = start(&fx, 1.0e7);
    let mut frame = empty();
    // Partie enregistrée en marche, avant la borne.
    let early = dir.join("early.pandora-save");
    save(&host, &early);
    run_to_the_end(&host, &mut frame);
    until("horloge en pause", || host.clock().is_paused());
    load(&host, &early);
    pump(&host, &mut frame);
    assert!(
        !host.clock().is_paused(),
        "pause résiduelle après le chargement"
    );
    // L'horloge repart, rejoint la borne et s'y arrête une seule fois.
    run_to_the_end(&host, &mut frame);
    until("horloge en pause", || host.clock().is_paused());
    host.stop().expect("arrêt");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_game_saved_at_the_bound_and_reloaded_shows_the_end_of_the_range() {
    let fx = Fixture::load();
    let dir = scratch("reload");
    let host = start(&fx, 1.0e6);
    let mut frame = empty();
    run_to_the_end(&host, &mut frame);
    until("horloge en pause", || host.clock().is_paused());
    let at_the_end = dir.join("end.pandora-save");
    save(&host, &at_the_end);
    host.send(HostCommand::Rewind(SIM_MAX_TDB_S - 1000.0))
        .expect("retour");
    until("date publiée avant la borne", || {
        pump(&host, &mut frame);
        !at_range_end(frame.t_tdb_s)
    });
    load(&host, &at_the_end);
    until("fin de plage après le chargement", || {
        pump(&host, &mut frame);
        at_range_end(frame.t_tdb_s)
    });
    assert_eq!(frame.t_tdb_s, SIM_MAX_TDB_S);
    assert!(host.clock().is_paused());
    host.stop().expect("arrêt");
    let _ = std::fs::remove_dir_all(&dir);
}
