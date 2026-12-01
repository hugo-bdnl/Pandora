//! Régions N-corps concrètes du monde du produit (avec ou sans sous-systèmes), pour les tests qui lisent la région elle-même.

use std::cell::RefCell;
use std::sync::Arc;

use pandora_model::galactic::solar_system_origin;
use pandora_sim::constants::DEFAULT_EPS;
use pandora_sim::{ForceKernel, ForceModel, Ias15, Ias15Config};
use pandora_world::region::NBodyRegion;
use pandora_world::region::nbody::default_step_params;
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::solar_systems::{systems_build, systems_context};
use pandora_world::world::RegionBuild;
use pandora_world::{WorldConfig, solar_initial_conditions};

use super::{T0_TDB_S, real};

/// L'entrée de construction de la région du produit à `T0_TDB_S`, avec ses cinq sous-systèmes (`systems` rempli).
pub fn product_region_build() -> RegionBuild {
    let (root, ds) = real();
    let init = solar_initial_conditions(&root, &ds, None, T0_TDB_S, 1, &mut |_| {})
        .expect("conditions initiales");
    let ctx = systems_context(&ds)
        .expect("contexte")
        .expect("sous-systèmes");
    let systems = Arc::new(systems_build(&ctx, &init).expect("construction"));
    let registries = pandora_content::builtin().expect("registres livrés");
    let captured: RefCell<Option<RegionBuild>> = RefCell::new(None);
    let _world = pandora_world::World::new_with_factory(
        registries.categories,
        init,
        solar_system_origin(),
        WorldConfig {
            snapshot_policy: SnapshotPolicy::default(),
            threads: 1,
        },
        |region| {
            let mut with_systems = region.clone();
            with_systems.systems = Some(Arc::clone(&systems));
            *captured.borrow_mut() = Some(with_systems.clone());
            pandora_world::world::solar_nbody_region(&with_systems, 1)
        },
    )
    .expect("monde");
    captured.into_inner().expect("entrée capturée")
}

/// La région N-corps concrète de `build`, construite comme `solar_nbody_region`.
pub fn concrete_region(build: &RegionBuild) -> NBodyRegion<Ias15> {
    let integrator = Ias15::new(Ias15Config {
        encounter_limiter: true,
        ..Ias15Config::default()
    })
    .expect("intégrateur");
    let forces = ForceModel {
        kernel: ForceKernel::Pairwise,
        solar_1pn: build.solar_1pn,
    };
    let params = default_step_params(build.grid_epoch_tdb_s, DEFAULT_EPS);
    NBodyRegion::new(build, integrator, forces, params, 1).expect("région")
}
