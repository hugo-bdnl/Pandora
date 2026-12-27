//! Lot A1.3 d'E2.2a : lecture au tout début d'un bloc gardé à date lointaine (revue d'A1.1, `SAMPLE_SLACK_S`).

mod p8b_common;

use p8b_common::*;
use pandora_sim::constants::DAY_S;
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::{FrameState, World};

/// 2^34 s, et le pas d'un `f64` juste dessous (2^-19 s).
const T_2_POW_34: f64 = (1_u64 << 34) as f64;
const ULP_BELOW_S: f64 = 1.0 / (1_u64 << 19) as f64;

/// L'origine de grille est sous 2^34 s (an 2544) avec un dernier bit impair ; les blocs gardés sont au-dessus, où le pas
/// d'un `f64` double : `origine + début` s'arrondit alors de 1,9 µs, plus que la tolérance fixe de 1 µs.
#[test]
fn the_oldest_retained_instant_is_readable_far_from_j2000() {
    let env = Env::load();
    for odd in [1.0, 3.0] {
        let epoch = T_2_POW_34 - 20.0 * DAY_S + odd * ULP_BELOW_S;
        let mut world = World::new_solar_relabelled(
            registries(),
            &env.build(1, SnapshotPolicy::default()),
            t0(),
            epoch,
        )
        .expect("monde daté");
        world.advance_to(epoch + 200.0 * DAY_S).expect("avance");
        let earliest = world.earliest_readable_tdb_s().expect("borne");
        assert!(earliest > T_2_POW_34, "le scénario franchit 2^34");
        let mut out = FrameState {
            t_tdb_s: 0.0,
            objects: Vec::new(),
            test_mass_positions: Vec::new(),
            fidelity_by_region: Vec::new(),
        };
        // `publish` ne fait qu'omettre les objets illisibles : on exige qu'aucun ne le soit.
        let omitted = world.publish_reporting(earliest, &mut out).expect("image");
        assert!(omitted.is_empty(), "origine impaire {odd} : {omitted:?}");
    }
}
