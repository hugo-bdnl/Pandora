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
use pandora_model::{ObjectId, PropertyKey, keys};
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

/// Les corps massifs du GLOBAL du monde (D110 : un membre de sous-système n'entre jamais dans la règle D61) et `dt_max` D61 de
/// leurs masses-tests : dans l'ordre des identifiants, le Soleil en tête, chaque planète à lunes membres tient la place de son
/// barycentre (GM = somme du système, état de la planète : le barycentre en est à moins de 10^-4 de la distance au Soleil), et
/// ses lunes n'y sont pas. Sans système (scène d'E1.1) : tous les corps du monde.
fn dt_max_s(world: &World, ds: &DataSet, global_only: bool) -> f64 {
    let members: Vec<ObjectId> = ds
        .systems
        .iter()
        .filter(|_| global_only)
        .flat_map(|s| s.members.iter().copied())
        .collect();
    let system_gm = |planet: ObjectId| {
        ds.systems
            .iter()
            .find(|s| s.planet == planet && !s.members.is_empty())
            .map(|s| {
                std::iter::once(s.planet)
                    .chain(s.members.iter().copied())
                    .map(|id| quantity(world, id, keys::GM))
                    .sum::<f64>()
            })
    };
    let bodies: Vec<BodyState> = world
        .objects()
        .iter()
        .filter(|o| !members.contains(&o.id))
        .map(|o| {
            let state = world.state_of(o.id).expect("état").local;
            BodyState {
                position_m: state.position_m,
                velocity_m_per_s: state.velocity_m_per_s,
                gm_m3_per_s2: system_gm(o.id)
                    .filter(|_| global_only)
                    .unwrap_or_else(|| quantity(world, o.id, keys::GM)),
                radius_m: quantity(world, o.id, keys::RADIUS),
            }
        })
        .collect();
    test_mass_dt_max_s(&bodies, Some(0))
}

fn quantity(world: &World, id: ObjectId, key: &str) -> f64 {
    world.objects().get(id).expect("objet").properties[&PropertyKey::new(key)].value_si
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
        assert_eq!(dt_max_s(&world, &ds, true), 32.0 * DAY_S, "jour {}", 10 * k);
    }
}

/// Seuil : 32 jours, le plafond de la règle D61 (`test_mass_dt_max_s`), celui de la scène d'E1.1. Sur le global à barycentres (14
/// corps, GM de chaque barycentre = somme de son système) la règle ne trouve aucune paire plus serrée que celle d'E1.1 : la
/// mesure sur les 365 jours de 2026 est de 32 j chaque jour, et non 4 j (paire Jupiter-Io) ni 1 350 s (lot 1a, terme du primaire
/// appliqué aux lunes). Le seuil de 4 j d'origine (garde-fou de ADR-0029 option B) reste une borne basse : la mesure le dépasse
/// d'un facteur 8, c'est elle que le test impose (une régression vers un membre dans la règle la ferait tomber sous 32 j).
const GLOBAL_DT_MAX_S: f64 = 32.0 * DAY_S;

#[test]
fn the_26_body_dt_max_stays_at_or_above_4_days_over_2026() {
    let root = root();
    let ds = load(&root).expect("26 corps");
    let mut world = build(&root, &ds);
    let (mut global_min, mut block_min) = ((f64::INFINITY, 0), f64::INFINITY);
    for day in 0..365 {
        world
            .advance_to(T0_2026 + day as f64 * DAY_S)
            .expect("avance");
        let dt = dt_max_s(&world, &ds, true);
        if dt < global_min.0 {
            global_min = (dt, day);
        }
        // Contrôle : la même règle sur les 26 corps (lunes comprises) est celle d'un bloc, bien plus serrée.
        block_min = block_min.min(dt_max_s(&world, &ds, false));
    }
    println!(
        "dt_max D61 sur 2026 : global à barycentres {:.0} s ({:.4} j, jour {}) ; contrôle, règle sur les 26 corps {:.0} s ({:.4} j)",
        global_min.0,
        global_min.0 / DAY_S,
        global_min.1,
        block_min,
        block_min / DAY_S
    );
    assert!(global_min.0 >= 4.0 * DAY_S, "{} s", global_min.0);
    assert_eq!(global_min.0, GLOBAL_DT_MAX_S, "jour {}", global_min.1);
    assert!(
        block_min < GLOBAL_DT_MAX_S,
        "le contrôle doit être plus serré que le global ({block_min} s)"
    );
}
