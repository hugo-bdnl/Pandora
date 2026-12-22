//! Lot 4c d'E1.2 (CA-158, ENF-26) : `--load-scene` charge 300 corps massifs et 10^4 masses-tests dans le vrai monde du produit,
//! les publie, les fait avancer ; sans lui rien ne change (le constructeur de production n'est pas touché par l'option).

mod support;

use std::sync::Arc;

use pandora_app::load_scene::{self, MASSIVE_COUNT, TEST_MASS_COUNT};
use pandora_model::galactic::solar_system_origin;
use pandora_sim::constants::DAY_S;
use pandora_world::{SnapshotPolicy, SolarBuild, World, WorldConfig};
use support::Fixture;

fn build(fx: &Fixture, threads: usize) -> SolarBuild<'_> {
    SolarBuild {
        root: &fx.root,
        ds: &fx.data,
        test_masses: None,
        origin: solar_system_origin(),
        cfg: WorldConfig {
            snapshot_policy: SnapshotPolicy::default(),
            threads,
        },
    }
}

fn load_world(fx: &Fixture) -> World {
    let t0 = load_scene::T0_TDB_S;
    let e11 = pandora_data::load_e11_scene(&fx.root).expect("scène d'E1.1");
    let scene = load_scene::for_dataset(&fx.root, &e11, t0).expect("scène de charge");
    let mut build = build(fx, 2);
    build.ds = &e11;
    World::new_solar_with_extras(
        Arc::clone(&fx.registries),
        &build,
        t0,
        &mut |_| {},
        scene.extras,
    )
    .expect("monde de charge")
}

#[test]
fn the_hook_loads_300_massive_bodies_and_10k_test_masses_and_publishes_them() {
    let fx = Fixture::load();
    let mut world = load_world(&fx);
    assert_eq!(
        load_scene::count_in(&world),
        (MASSIVE_COUNT, TEST_MASS_COUNT)
    );
    let t0 = load_scene::T0_TDB_S;
    let first = fx.frame_of(&world, t0);
    assert_eq!(first.objects.len(), MASSIVE_COUNT, "corps massifs publiés");
    assert_eq!(first.test_mass_positions.len(), TEST_MASS_COUNT);
    // La physique avance (30 jours) et les états restent finis.
    world.advance_to(t0 + 30.0 * DAY_S).expect("avance");
    let later = fx.frame_of(&world, t0 + 30.0 * DAY_S);
    assert_eq!(later.objects.len(), MASSIVE_COUNT);
    assert_eq!(later.test_mass_positions.len(), TEST_MASS_COUNT);
    assert!(
        later
            .test_mass_positions
            .iter()
            .all(|p| p.offset_m.is_finite())
    );
}

#[test]
fn the_extras_path_without_extras_is_the_single_block_reference() {
    // Ce test ne prouve PAS que le produit normal est inchangé : les deux côtés passent par `new_solar_inner`. Il prouve que
    // `new_solar_with_extras(.., Vec::new())` redonne `new_solar_single_block` bit à bit (le refactor du constructeur n'a rien ajouté).
    // Le démarrage normal, `World::new_solar`, n'appelle jamais le crochet ; il est couvert par les empreintes figées de
    // `crates/world/tests/d93_publish_state.rs` (`GOLDEN`, monde à sous-systèmes par `new_solar` ; `GOLDEN_BLOCK`, un bloc), qui
    // passent sur ce commit. Ici, `fx.world(false)` reste le monde de 26 corps sans masse-test.
    let fx = Fixture::load();
    let normal = fx.world(false);
    let t0 = support::T0_TDB_S;
    let reference =
        World::new_solar_single_block(Arc::clone(&fx.registries), &build(&fx, 2), t0, &mut |_| {})
            .expect("monde de référence");
    let same = World::new_solar_with_extras(
        Arc::clone(&fx.registries),
        &build(
            &fx,
            std::thread::available_parallelism().map_or(1, usize::from),
        ),
        t0,
        &mut |_| {},
        Vec::new(),
    )
    .expect("monde");
    assert_eq!(reference.state_hash(), same.state_hash());
    assert_eq!(load_scene::count_in(&normal), (26, 0));
}
