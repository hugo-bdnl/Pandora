//! Lot 1d d'E1.2, D110 / ADR-0029 § 5 : `dt_max` D61 des masses-tests sur l'état GLOBAL de la région à sous-systèmes, avant et
//! après la dissolution d'un système.
//!
//! | Test | Contrôle |
//! |---|---|
//! | `dt_max_is_32_days_with_subsystems_and_falls_to_4_days_when_jupiter_is_dissolved` | avant : 32 j (aucun membre dans le global) ; après la dissolution de Jupiter : 4 j (paire Jupiter-Io entrée dans le global, coût accepté par D110) |

mod e12_1d_common;

use e12_1d_common::T0_TDB_S;
use e12_1d_common::region::{concrete_region, product_region_build};
use pandora_sim::constants::DAY_S;
use pandora_world::region::RegionPropagator;

#[test]
fn dt_max_is_32_days_with_subsystems_and_falls_to_4_days_when_jupiter_is_dissolved() {
    let build = product_region_build();
    let mut region = concrete_region(&build);
    assert_eq!(region.dt_max_s(), 32.0 * DAY_S);
    let t_d = T0_TDB_S + 3.0 * DAY_S;
    region.advance_to(t_d).expect("avance");
    assert_eq!(region.live_subsystems(), 5);
    region.dissolve_subsystem(t_d, 0).expect("dissolution");
    assert_eq!(region.live_subsystems(), 4);
    println!(
        "dt_max après la dissolution de Jupiter : {} s ({} j)",
        region.dt_max_s(),
        region.dt_max_s() / DAY_S
    );
    // L'ADR-0029 § 5 annonce « 4 j » ; c'est la valeur mesurée (la règle D61 sur le global qui contient Io).
    assert_eq!(region.dt_max_s(), 4.0 * DAY_S);
}

/// Information (sans seuil) : `dt_max` après la dissolution de chaque système, un à la fois, pour le rapport du lot.
#[test]
fn dt_max_after_each_single_dissolution_is_reported() {
    let build = product_region_build();
    for rank in 0..5 {
        let mut region = concrete_region(&build);
        let t_d = T0_TDB_S + 3.0 * DAY_S;
        region.advance_to(t_d).expect("avance");
        region.dissolve_subsystem(t_d, rank).expect("dissolution");
        let dt = region.dt_max_s();
        println!(
            "système de rang {rank} dissous : dt_max = {dt} s ({} j)",
            dt / DAY_S
        );
        assert!(dt > 0.0 && dt <= 32.0 * DAY_S);
    }
}
