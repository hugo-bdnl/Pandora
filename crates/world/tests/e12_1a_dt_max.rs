//! Lot 1a d'E1.2, revue M2 : `dt_max` D61 des masses-tests sur la scène à 26 corps (ADR-0029 option B, « D61 à 4 j »).
//!
//! | Test | Critère |
//! |---|---|
//! | `the_e11_scene_keeps_the_32_day_dt_max` | scène d'E1.1 (14 corps) : `dt_max` = 32 j à T0 et tous les 10 jours de 2026 (non-régression) |
//! | `the_26_body_dt_max_stays_at_or_above_4_days_over_2026` (ignoré) | 26 corps, chaque jour de 2026 : `dt_max` >= 4 j. **Échoue tant que les membres d'un sous-système ne sont pas exclus du terme primaire** (voir le rapport du lot) |

mod support;

use std::path::{Path, PathBuf};

use pandora_data::{DataRoot, DataSet, load, load_e11_scene, locate_root};
use pandora_model::galactic::solar_system_origin;
use pandora_model::{PropertyKey, keys};
use pandora_sim::constants::DAY_S;
use pandora_sim::{BodyState, test_mass_dt_max_s};
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::{SolarBuild, World, WorldConfig};

/// 2026-01-01 00:00 TDB.
const T0_2026: f64 = 820_497_600.0;

fn root() -> DataRoot {
    let dir: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    locate_root(Some(&dir), Path::new(".")).expect("racine des données")
}

fn build(root: &DataRoot, ds: &DataSet) -> World {
    let solar = SolarBuild {
        root,
        ds,
        test_masses: None,
        origin: solar_system_origin(),
        cfg: WorldConfig {
            snapshot_policy: SnapshotPolicy::default(),
            threads: 1,
        },
    };
    World::new_solar_with_categories(support::product_registry(), &solar, T0_2026, &mut |_| {})
        .expect("monde")
}

/// Les corps massifs du monde (ordre des identifiants, le Soleil en tête) et `dt_max` D61 de leurs masses-tests.
fn dt_max_s(world: &World) -> f64 {
    let bodies: Vec<BodyState> = world
        .objects()
        .iter()
        .map(|o| {
            let state = world.state_of(o.id).expect("état").local;
            let quantity = |key: &str| o.properties[&PropertyKey::new(key)].value_si;
            BodyState {
                position_m: state.position_m,
                velocity_m_per_s: state.velocity_m_per_s,
                gm_m3_per_s2: quantity(keys::GM),
                radius_m: quantity(keys::RADIUS),
            }
        })
        .collect();
    test_mass_dt_max_s(&bodies, Some(0))
}

#[test]
fn the_e11_scene_keeps_the_32_day_dt_max() {
    let root = root();
    let ds = load_e11_scene(&root).expect("scène d'E1.1");
    let mut world = build(&root, &ds);
    for k in 0..37 {
        world
            .advance_to(T0_2026 + 10.0 * k as f64 * DAY_S)
            .expect("avance");
        assert_eq!(dt_max_s(&world), 32.0 * DAY_S, "jour {}", 10 * k);
    }
}

#[test]
#[ignore = "garde-fou M2, à réactiver au lot 1d"]
fn the_26_body_dt_max_stays_at_or_above_4_days_over_2026() {
    let root = root();
    let ds = load(&root).expect("26 corps");
    let mut world = build(&root, &ds);
    let mut min = (f64::INFINITY, 0);
    for day in 0..365 {
        world
            .advance_to(T0_2026 + day as f64 * DAY_S)
            .expect("avance");
        let dt = dt_max_s(&world);
        if dt < min.0 {
            min = (dt, day);
        }
    }
    println!(
        "dt_max minimal sur 2026 à 26 corps : {:.0} s ({:.4} j), jour {}",
        min.0,
        min.0 / DAY_S,
        min.1
    );
    assert!(min.0 >= 4.0 * DAY_S, "{} s", min.0);
}
