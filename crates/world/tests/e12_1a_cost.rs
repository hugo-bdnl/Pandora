//! Lot 1a d'E1.2 : coût de la région N-corps à 26 corps en un seul bloc (état transitoire, avant les sous-systèmes 1c et 1d)
//! contre la scène d'E1.1 (14 corps, barycentres). Mesure, pas un critère : `#[ignore]`, lancée à la demande.
//!
//! `cargo nextest run -p pandora-world --locked --run-ignored only -E 'binary(e12_1a_cost)' --no-capture`
//!
//! La scène à 14 corps est reconstruite à partir des mêmes données : les 6 planètes y sont remplacées par leur barycentre
//! DE441 (état de `InitialConditions::systems`, GM de DE440), les 12 lunes retirées ; c'est la scène d'E1.1.

mod support;

use std::path::{Path, PathBuf};
use std::time::Instant;

use pandora_data::{DataRoot, DataSet, InitialConditions, initial_conditions, load, locate_root};
use pandora_model::galactic::solar_system_origin;
use pandora_model::{PropertyKey, Quantity, keys};
use pandora_sim::constants::JULIAN_YEAR_S;
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::world::{World, WorldConfig, solar_nbody_region};

const T0_2026: f64 = 820_497_600.0;

fn real() -> (DataRoot, DataSet) {
    let dir: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = locate_root(Some(&dir), Path::new(".")).expect("racine des données");
    let ds = load(&root).expect("chargement");
    (root, ds)
}

fn e11_scene(ds: &DataSet, mut init: InitialConditions) -> InitialConditions {
    let systems = init.systems.clone();
    init.objects.retain(|(o, _)| o.id.0 < 14);
    for (object, state) in &mut init.objects {
        let Some(system) = systems
            .iter()
            .zip(&ds.systems)
            .find(|(_, d)| d.planet == object.id)
        else {
            continue;
        };
        *state = system.0.barycentre;
        let gm = &system.1.gm_de440_m3_per_s2;
        object.properties.insert(
            PropertyKey::new(keys::GM),
            Quantity {
                value_si: gm.value_si,
                unit: gm.unit,
                provenance: gm.provenance.clone(),
            },
        );
    }
    init.systems.clear();
    init
}

fn world(init: InitialConditions) -> World {
    World::new_with_factory(
        support::product_registry(),
        init,
        solar_system_origin(),
        WorldConfig {
            snapshot_policy: SnapshotPolicy::default(),
            threads: 1,
        },
        |build| solar_nbody_region(build, 1),
    )
    .expect("monde")
}

fn seconds_for_one_year(mut w: World) -> f64 {
    let start = Instant::now();
    w.advance_to(T0_2026 + JULIAN_YEAR_S)
        .expect("avance d'un an");
    start.elapsed().as_secs_f64()
}

#[test]
#[ignore = "mesure du coût à la demande"]
fn one_year_of_26_bodies_in_one_block_against_the_e11_scene() {
    let (root, ds) = real();
    let mut full = initial_conditions(&root, &ds, T0_2026).unwrap();
    // Mesure du lot 1a : sans le terme zonal du lot 1b (voir `e12_1b_cost.rs` pour son coût).
    full.oblate.clear();
    let e11 = e11_scene(&ds, full.clone());
    assert_eq!(e11.objects.len(), 14);
    for round in 0..3 {
        let t14 = seconds_for_one_year(world(e11.clone()));
        let t26 = seconds_for_one_year(world(full.clone()));
        println!(
            "tour {round} : 14 corps {t14:.3} s/an ({:.2} an/s) ; 26 corps en un bloc {t26:.3} s/an ({:.2} an/s) ; rapport {:.1}",
            1.0 / t14,
            1.0 / t26,
            t26 / t14
        );
    }
}
