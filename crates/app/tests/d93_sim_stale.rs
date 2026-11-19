//! D93 : la colonne `sim_stale` de `frames.csv` vaut 1 quand l'image affiche un instant différent de l'instant voulu.
//! Hôte réel (14 corps, sans masses-tests). Le câblage du produit (`product::read_host_frame`, appelé par `fetch_frame`)
//! est exercé tel quel, sans fenêtre ni GPU ; seule la ligne du CSV est construite ici, comme `shell::redraw` la
//! construit à partir de `SourceFrame::stale`.

mod support;

use pandora_app::metrics::{FrameRow, csv_header, frames_csv};
use pandora_app::product::read_host_frame;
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

    // Le monde rattrape l'instant voulu (en pause, sans avance) : première image exacte, colonne à 0.
    let begun = std::time::Instant::now();
    let read = loop {
        let read = read_host_frame(&host);
        if read.published {
            break read;
        }
        assert!(begun.elapsed().as_secs() < 10, "le monde ne rattrape pas");
        std::thread::sleep(std::time::Duration::from_millis(1));
    };
    assert_eq!(read.frame_state.t_tdb_s, read.wanted_tdb_s);
    assert!(!read.stale);
    let csv = frames_csv(&[row_of(&read.frame_state, read.stale, read.clamped)]);
    assert_eq!(cell(&csv, "sim_stale"), "0");

    // Avance de l'horloge hors de l'hôte impossible en pause : on interroge l'hôte après le monde, comme le fait
    // `read_host_frame` quand la présentation devance la production (publication à l'instant du monde).
    let mut frame = FrameState {
        t_tdb_s: 0.0,
        objects: Vec::new(),
        test_mass_positions: Vec::new(),
        fidelity_by_region: Vec::new(),
    };
    let wanted = read.wanted_tdb_s + 1.0e6;
    assert!(!host.latest_into(wanted, &mut frame));
    assert_eq!(frame.t_tdb_s, read.wanted_tdb_s);
    assert!(pandora_app::metrics::is_stale(wanted, frame.t_tdb_s));
    let late = frames_csv(&[row_of(&frame, true, false)]);
    assert_eq!(cell(&late, "sim_stale"), "1");
    assert_eq!(cell(&late, "sim_clamped"), "0");

    host.stop().expect("arrêt");
}
