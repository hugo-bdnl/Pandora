//! Mondes à sous-systèmes dont les conditions initiales d'un système sont modifiées : sondes du couplage à sens unique et
//! des ruptures de hiérarchie.

use std::sync::Arc;

use pandora_data::testmasses::{TestMassSet, load_index_of};
use pandora_model::galactic::solar_system_origin;
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::solar_systems::{SystemsBuild, SystemsContext, systems_build, systems_context};
use pandora_world::{World, WorldConfig};

use super::{IO, JUPITER, T0_TDB_S, real};

/// Monde du produit dont `tweak` modifie les conditions initiales des sous-systèmes avant la construction.
pub fn world_with_tweaked_systems(
    tweak: impl FnOnce(&mut SystemsBuild, &SystemsContext),
    threads: usize,
) -> World {
    tweaked_world(tweak, threads, false)
}

/// Comme [`world_with_tweaked_systems`] avec le jeu COMPLET de 10 000 masses-tests (jamais de repli sur l'échantillon).
pub fn world_with_tweaked_systems_and_masses(
    tweak: impl FnOnce(&mut SystemsBuild, &SystemsContext),
    threads: usize,
) -> World {
    tweaked_world(tweak, threads, true)
}

fn tweaked_world(
    tweak: impl FnOnce(&mut SystemsBuild, &SystemsContext),
    threads: usize,
    test_masses: bool,
) -> World {
    let (root, ds) = real();
    let index = test_masses.then(|| {
        load_index_of(&root, &ds.sources, TestMassSet::Full)
            .expect("jeu complet data/testmasses/full/ requis : jamais de repli sur l'échantillon")
    });
    let init = pandora_world::solar_initial_conditions(
        &root,
        &ds,
        index.as_ref(),
        T0_TDB_S,
        threads,
        &mut |_| {},
    )
    .expect("conditions initiales");
    let ctx = systems_context(&ds)
        .expect("contexte")
        .expect("sous-systèmes");
    let mut build = systems_build(&ctx, &init).expect("construction");
    tweak(&mut build, &ctx);
    let build = Arc::new(build);
    let registries = Arc::new(pandora_content::builtin().expect("registres livrés"));
    let world = World::new_with_factory(
        registries.categories.clone(),
        init,
        solar_system_origin(),
        WorldConfig {
            snapshot_policy: SnapshotPolicy::default(),
            threads,
        },
        move |region| {
            let mut with_systems = region.clone();
            with_systems.systems = Some(Arc::clone(&build));
            pandora_world::world::solar_nbody_region(&with_systems, threads)
        },
    )
    .expect("monde");
    world.with_registries(registries).with_systems_context(ctx)
}

/// Rang du membre d'Io dans le système de Jupiter (planète = 0).
fn io_member(ctx: &SystemsContext) -> (usize, usize) {
    let jupiter = ctx
        .defs
        .iter()
        .position(|d| d.planet == JUPITER)
        .expect("système de Jupiter");
    let io = ctx.defs[jupiter]
        .members
        .iter()
        .position(|m| *m == IO)
        .expect("Io")
        + 1;
    (jupiter, io)
}

/// Déplace l'état relatif initial d'Io de `shift_m` selon x : le global ne lit jamais les sous-systèmes, il ne doit pas
/// changer d'un bit.
pub fn world_with_shifted_io(shift_m: f64, threads: usize) -> World {
    world_with_tweaked_systems(
        |build, ctx| {
            let (jupiter, io) = io_member(ctx);
            for sb in &mut build.systems {
                if sb.system == jupiter {
                    sb.rho[io].position_m[0] += shift_m;
                }
            }
        },
        threads,
    )
}

/// Multiplie la vitesse relative initiale d'Io par `factor` (> sqrt 2 : non liée, rupture `Unbound`).
pub fn world_with_fast_io(factor: f64, threads: usize) -> World {
    world_with_tweaked_systems(
        |build, ctx| {
            let (jupiter, io) = io_member(ctx);
            for sb in &mut build.systems {
                if sb.system == jupiter {
                    for c in &mut sb.rho[io].velocity_m_per_s {
                        *c *= factor;
                    }
                }
            }
        },
        threads,
    )
}

/// Comme [`world_with_fast_io`] avec les 10 000 masses-tests.
pub fn world_with_fast_io_and_masses(factor: f64, threads: usize) -> World {
    world_with_tweaked_systems_and_masses(
        |build, ctx| {
            let (jupiter, io) = io_member(ctx);
            for sb in &mut build.systems {
                if sb.system == jupiter {
                    for c in &mut sb.rho[io].velocity_m_per_s {
                        *c *= factor;
                    }
                }
            }
        },
        threads,
    )
}
