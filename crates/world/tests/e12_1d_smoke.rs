//! Lot 1d d'E1.2 : premier contrôle du monde du produit à sous-systèmes contre le bloc unique (sans masse-test).

mod e12_1d_common;

use e12_1d_common::{T0_TDB_S, distance, position, product_world};
use pandora_sim::constants::DAY_S;

#[test]
fn the_subsystem_world_follows_the_single_block_over_30_days() {
    let t = T0_TDB_S + 30.0 * DAY_S;
    let mut sub = product_world(true, false, 1);
    let mut block = product_world(false, false, 1);
    sub.advance_to(t).expect("avance sous-systèmes");
    block.advance_to(t).expect("avance bloc");
    let ids: Vec<_> = sub.objects().iter().map(|o| o.id).collect();
    assert_eq!(ids.len(), 26);
    let mut worst = (0.0_f64, 0_u64);
    for id in ids {
        let d = distance(position(&sub, id, t), position(&block, id, t));
        if d > worst.0 {
            worst = (d, id.0);
        }
    }
    println!(
        "écart max sous-systèmes - bloc après 30 j : {:.3e} m (objet {})",
        worst.0, worst.1
    );
    assert!(worst.0 < 1.0e6, "écart {:.3e} m", worst.0);
}
