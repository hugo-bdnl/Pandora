//! Lot 1b d'E1.2 : coût du terme zonal (J2 / J4) dans la région massive à 26 corps en un seul bloc, avec et sans.
//! Mesure, pas un critère (le seuil d'ENF-05 est hors d'atteinte jusqu'à 1c et 1d : l'état de repli en un bloc est transitoire) :
//! `#[ignore]`, lancée à la demande, machine au repos.
//!
//! `cargo nextest run -p pandora-world --locked --release --run-ignored only -E 'binary(e12_1b_cost)' --no-capture`
//!
//! Mêmes données et même scène que `e12_1a_cost.rs` : 26 corps réels à T0 = 2026-01-01, un an julien, un seul fil. La variante
//! « sans J2 » vide la liste des corps aplatis avant la construction ; « avec J2 » est le produit (8 corps aplatis). Les deux
//! variantes alternent à chaque tour ; on rapporte la médiane des tours.

mod support;

use std::path::{Path, PathBuf};
use std::time::Instant;

use pandora_data::{DataRoot, DataSet, InitialConditions, initial_conditions, load, locate_root};
use pandora_model::galactic::solar_system_origin;
use pandora_sim::constants::JULIAN_YEAR_S;
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::world::{World, WorldConfig, solar_nbody_region};

const T0_2026: f64 = 820_497_600.0;
const ROUNDS: usize = 5;

fn real() -> (DataRoot, DataSet) {
    let dir: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = locate_root(Some(&dir), Path::new(".")).expect("racine des données");
    let ds = load(&root).expect("chargement");
    (root, ds)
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
#[ignore = "mesure du coût à la demande, machine au repos"]
fn one_year_of_26_bodies_with_and_without_the_zonal_term() {
    let (root, ds) = real();
    let with = initial_conditions(&root, &ds, T0_2026).unwrap();
    assert_eq!(with.oblate.len(), 8);
    let mut without = with.clone();
    without.oblate.clear();
    let (mut t_with, mut t_without) = (Vec::new(), Vec::new());
    for round in 0..ROUNDS {
        let a = seconds_for_one_year(world(without.clone()));
        let b = seconds_for_one_year(world(with.clone()));
        println!(
            "tour {round} : sans J2 {a:.3} s/an ({:.2} an/s) ; avec J2 {b:.3} s/an ({:.2} an/s) ; rapport {:.3}",
            1.0 / a,
            1.0 / b,
            b / a
        );
        t_without.push(a);
        t_with.push(b);
    }
    let median = |v: &mut Vec<f64>| {
        v.sort_by(f64::total_cmp);
        v[v.len() / 2]
    };
    let (a, b) = (median(&mut t_without), median(&mut t_with));
    println!(
        "médianes : sans J2 {a:.3} s/an ({:.2} an/s), avec J2 {b:.3} s/an ({:.2} an/s), surcoût {:+.1} %",
        1.0 / a,
        1.0 / b,
        100.0 * (b / a - 1.0)
    );
}
