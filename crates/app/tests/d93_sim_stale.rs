//! D93 : la colonne `sim_stale` de `frames.csv` vaut 1 quand l'image affiche un instant différent de l'instant voulu.
//! Hôte réel (14 corps, sans masses-tests). Le câblage du produit (`product::read_host_frame` et `request_next_frame`, appelés par `next`)
//! est exercé tel quel, sans fenêtre ni GPU ; seule la ligne du CSV est construite ici, comme `shell::redraw` la
//! construit à partir de `SourceFrame::stale`.

mod support;

use pandora_app::metrics::{FrameRow, csv_header, frames_csv};
use pandora_app::product::{read_host_frame, request_next_frame};
use pandora_world::{FrameState, HostCommand};
use support::Fixture;

fn row_of(frame: &FrameState, stale: bool, clamped: bool) -> FrameRow {
    FrameRow {
        frame: 0,
        t_wall_s: 0.0,
        cpu_frame_ms: 1.0,
        cpu_wait_ms: 0.0,
        cpu_submit_ms: 0.5,
        gpu: None,
        sim_t_tdb_s: frame.t_tdb_s,
        sim_clamped: clamped,
        sim_stale: stale,
        cam_altitude_m: 0.0,
    }
}

/// Valeur de la colonne `column` dans la première ligne de données.
fn cell(csv: &str, column: &str) -> String {
    let at = csv_header()
        .split(',')
        .position(|name| name == column)
        .expect("colonne");
    csv.lines()
        .nth(1)
        .expect("ligne")
        .split(',')
        .nth(at)
        .expect("champ")
        .to_owned()
}

#[test]
fn the_product_reading_of_the_host_sets_sim_stale_and_the_csv_column() {
    let fixture = Fixture::load();
    let host = fixture.host(false);
    host.send(HostCommand::Pause(true)).expect("pause");
    // Laisse l'hôte traiter l'ordre : horloge figée à T0.
    while !host.clock().is_paused() {
        std::thread::sleep(std::time::Duration::from_millis(1));
    }

    // Pipeline d'une image : demande puis récupération, comme `next` (la première image se rabat sur le synchrone).
    let mut frame = FrameState {
        t_tdb_s: 0.0,
        objects: Vec::new(),
        test_mass_positions: Vec::new(),
        fidelity_by_region: Vec::new(),
    };
    let begun = std::time::Instant::now();
    let read = loop {
        let read = read_host_frame(&host, &mut frame);
        request_next_frame(&host);
        if read.published {
            break read;
        }
        assert!(begun.elapsed().as_secs() < 10, "le monde ne rattrape pas");
        std::thread::sleep(std::time::Duration::from_millis(1));
    };
    assert_eq!(frame.t_tdb_s, read.wanted_tdb_s);
    assert!(!read.stale);
    let csv = frames_csv(&[row_of(&frame, read.stale, read.clamped)]);
    assert_eq!(cell(&csv, "sim_stale"), "0");

    // Image suivante identique (pause) : tampon réutilisé, toujours exacte, colonne à 0.
    let again = read_host_frame(&host, &mut frame);
    assert!(!again.stale);
    assert_eq!(frame.t_tdb_s, again.wanted_tdb_s);

    // Cas `sim_stale = 1` : la demande devance le monde (instant voulu postérieur à ce que le monde a produit, en
    // pause) ; `take_frame` rend l'image du monde courant, `exact` faux, l'instant affiché diffère du voulu.
    // L'instant du monde n'est PAS l'instant figé de l'horloge : avant la pause, le fil de simulation a pu produire son
    // avance (`LEAD_S`), et l'a fait ou non selon l'ordonnancement. En pause il ne produit plus (`produce`, avance
    // nulle) et la pause est déjà prise en compte (boucle ci-dessus, même fil que `produce`) : `time_tdb_s` est stable.
    request_next_frame(&host);
    let _ = read_host_frame(&host, &mut frame);
    let world_tdb_s = host.time_tdb_s();
    assert!(world_tdb_s >= read.wanted_tdb_s);
    let ahead = world_tdb_s + 1.0e6;
    host.request_frame(ahead, false);
    let stale = read_host_frame(&host, &mut frame);
    assert!(!stale.published);
    assert!(stale.stale);
    assert_eq!(stale.wanted_tdb_s, ahead);
    assert_eq!(frame.t_tdb_s, world_tdb_s);
    assert_ne!(frame.t_tdb_s, stale.wanted_tdb_s);
    let late = frames_csv(&[row_of(&frame, stale.stale, stale.clamped)]);
    assert_eq!(cell(&late, "sim_stale"), "1");
    assert_eq!(cell(&late, "sim_clamped"), "0");

    // `sim_clamped` suit la demande : l'instant borné par l'hôte est reporté tel quel.
    host.request_frame(ahead, true);
    let clamped = read_host_frame(&host, &mut frame);
    assert!(clamped.clamped);
    let row = frames_csv(&[row_of(&frame, clamped.stale, clamped.clamped)]);
    assert_eq!(cell(&row, "sim_clamped"), "1");

    host.stop().expect("arrêt");
}
