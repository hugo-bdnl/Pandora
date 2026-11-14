//! Le panneau d'objet lit un état exact à 1 s/s quand l'hôte tourne comme dans le produit. Sans la relecture
//! (`read_with_patience`), `state_of` ne rendait que 4 états sur 300 : le fil de simulation tient le verrou.
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use pandora_app::product_ui::{STATE_PATIENCE, read_with_patience};
use pandora_model::ObjectId;
use pandora_model::galactic::solar_system_origin;
use pandora_world::{FrameState, SnapshotPolicy, SolarBuild, World, WorldConfig, spawn};

const T0: f64 = 820_497_600.0;

#[test]
fn at_one_second_per_second_the_selected_state_is_exact() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = pandora_data::locate_root(Some(&dir), Path::new(".")).expect("racine");
    let data = Arc::new(pandora_data::load(&root).expect("données"));
    let index = pandora_data::testmasses::load_index(&root, &data.sources).expect("index");
    let registries = Arc::new(pandora_content::builtin().expect("registres"));
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let build = SolarBuild {
        root: &root,
        ds: &data,
        test_masses: Some(Arc::new(index)),
        origin: solar_system_origin(),
        cfg: WorldConfig {
            snapshot_policy: SnapshotPolicy::default(),
            threads,
        },
    };
    let world = World::new_solar(registries, &build, T0, &mut |_| {}).expect("monde");
    let host = spawn(world, root, Arc::clone(&data)).expect("hôte");
    let earth = ObjectId(3);
    let (mut exact, mut cached, mut missing, frames) = (0, 0, 0, 300);
    let mut frame = FrameState {
        t_tdb_s: 0.0,
        objects: Vec::new(),
        test_mass_positions: Vec::new(),
        fidelity_by_region: Vec::new(),
    };
    for _ in 0..frames {
        let begun = Instant::now();
        let (t, _) = host.present_tdb_s();
        host.latest_into(t, &mut frame);
        // Travail de l'image (caméra, interface) entre la lecture et `state_of`.
        std::thread::sleep(Duration::from_millis(3));
        let read = read_with_patience(STATE_PATIENCE, || host.state_of(earth, frame.t_tdb_s));
        match read {
            Some((_, true)) => exact += 1,
            Some((_, false)) => cached += 1,
            None => missing += 1,
        }
        std::thread::sleep(Duration::from_millis(16).saturating_sub(begun.elapsed()));
    }
    eprintln!("exact {exact}, inexact {cached}, verrou tenu {missing} sur {frames}");
    host.stop().expect("arrêt");
    assert!(exact * 10 >= frames * 9, "{exact}/{frames} exacts");
}
