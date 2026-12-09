//! Tests internes du codec et de la restauration d'une région à sous-systèmes (lot 1d d'E1.2, revue : M1 et M2).
//!
//! | Test | Contrôle |
//! |---|---|
//! | `a_live_system_rank_out_of_range_is_refused` | rang vivant à 99 : erreur à la restauration, pas de panique |
//! | `a_dissolved_system_rank_out_of_range_is_refused` | rang dissous à 99 : erreur, pas de panique |
//! | `a_dissolved_system_without_members_is_refused_at_decoding` | liste de membres vide : erreur au décodage |
//! | `a_dissolved_member_outside_the_state_is_refused_at_decoding` | indice de membre hors de l'état : erreur au décodage |
//! | `a_member_local_of_an_unknown_system_is_refused_at_decoding` | `Local::Member` d'un système inconnu : erreur au décodage |
//! | `the_orbit_count_must_match_the_system_members` | nombre d'orbites incohérent avec le système : erreur |
//! | `removing_a_moon_of_a_dissolved_system_keeps_the_figure_of_the_others` | M2 : Ganymède garde sa constante de figure après le retrait d'Europe |

use std::cell::RefCell;
use std::path::Path;
use std::sync::Arc;

use pandora_model::galactic::solar_system_origin;
use pandora_sim::codec::ByteReader;
use pandora_sim::constants::{DAY_S, DEFAULT_EPS};
use pandora_sim::{ForceKernel, ForceModel, Ias15, Ias15Config};

use super::replay::ReplayBudget;
use super::subsystems::Dissolved;
use super::{Local, NBodyRegion, NBodySnapshot, default_step_params};
use crate::region::{MassiveEdit, RegionPropagator};
use crate::snapshots::SnapshotPolicy;
use crate::solar_systems::{systems_build, systems_context};
use crate::world::RegionBuild;
use crate::{WorldConfig, solar_initial_conditions};

pub(super) const T0_TDB_S: f64 = 820_497_600.0;

pub(super) fn region_build() -> RegionBuild {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = pandora_data::locate_root(Some(&dir), Path::new(".")).expect("racine des données");
    let ds = pandora_data::load(&root).expect("chargement");
    let init = solar_initial_conditions(&root, &ds, None, T0_TDB_S, 1, &mut |_| {})
        .expect("conditions initiales");
    let ctx = systems_context(&ds)
        .expect("contexte")
        .expect("sous-systèmes");
    let systems = Arc::new(systems_build(&ctx, &init).expect("construction"));
    let registries = pandora_content::builtin().expect("registres livrés");
    let captured: RefCell<Option<RegionBuild>> = RefCell::new(None);
    let _world = crate::World::new_with_factory(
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
            with_systems.flat_planets = Arc::clone(&ctx.flat_planets);
            *captured.borrow_mut() = Some(with_systems.clone());
            crate::world::solar_nbody_region(&with_systems, 1)
        },
    )
    .expect("monde");
    captured.into_inner().expect("entrée capturée")
}

pub(super) fn concrete_region(build: &RegionBuild) -> NBodyRegion<Ias15> {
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

/// La région du produit à `T0 + 1 j` et son snapshot.
pub(super) fn region_and_snapshot(
    build: &RegionBuild,
    dissolve_jupiter: bool,
) -> (NBodyRegion<Ias15>, NBodySnapshot<Ias15>) {
    let mut region = concrete_region(build);
    region.advance_to(T0_TDB_S + DAY_S).expect("avance");
    if dissolve_jupiter {
        region
            .dissolve_subsystem(T0_TDB_S + DAY_S, 0)
            .expect("dissolution");
    }
    let snapshot = RegionPropagator::snapshot(&region);
    let snapshot: &NBodySnapshot<Ias15> =
        snapshot.as_any().downcast_ref().expect("snapshot N-corps");
    (
        region,
        encode_decode(snapshot).expect("décodage du snapshot sain"),
    )
}

pub(super) fn encode_decode(
    snapshot: &NBodySnapshot<Ias15>,
) -> Result<NBodySnapshot<Ias15>, pandora_sim::SimError> {
    let mut bytes = Vec::new();
    snapshot.encode_ias15(&mut bytes);
    NBodySnapshot::<Ias15>::decode_ias15(
        &mut ByteReader::new(&bytes),
        &ReplayBudget::for_file_load(),
    )
}

/// Restaure `snapshot` dans une région neuve ; `Err` (jamais une panique) attendu des fichiers incohérents.
fn restore_into_fresh(
    build: &RegionBuild,
    snapshot: &NBodySnapshot<Ias15>,
) -> Result<(), crate::WorldError> {
    let mut fresh = concrete_region(build);
    RegionPropagator::restore(&mut fresh, snapshot)
}

#[test]
fn the_unmodified_snapshots_round_trip() {
    let build = region_build();
    for dissolved in [false, true] {
        let (_, snapshot) = region_and_snapshot(&build, dissolved);
        let decoded = encode_decode(&snapshot).expect("décodage");
        restore_into_fresh(&build, &decoded).expect("restauration");
    }
}

#[test]
fn a_live_system_rank_out_of_range_is_refused() {
    let build = region_build();
    let (_, mut snapshot) = region_and_snapshot(&build, false);
    snapshot.systems.as_mut().expect("systèmes").live[0].system = 99;
    // Soit le décodage, soit la restauration refuse : jamais une panique.
    if let Ok(decoded) = encode_decode(&snapshot) {
        assert!(restore_into_fresh(&build, &decoded).is_err());
    }
}

#[test]
fn a_dissolved_system_rank_out_of_range_is_refused() {
    let build = region_build();
    let (_, mut snapshot) = region_and_snapshot(&build, true);
    snapshot.systems.as_mut().expect("systèmes").dissolved[0].system = 99;
    if let Ok(decoded) = encode_decode(&snapshot) {
        assert!(restore_into_fresh(&build, &decoded).is_err());
    }
}

#[test]
fn a_dissolved_system_without_members_is_refused_at_decoding() {
    let build = region_build();
    let (_, mut snapshot) = region_and_snapshot(&build, true);
    snapshot.systems.as_mut().expect("systèmes").dissolved[0].members = Vec::new();
    assert!(encode_decode(&snapshot).is_err());
}

#[test]
fn a_dissolved_member_outside_the_state_is_refused_at_decoding() {
    let build = region_build();
    let (_, mut snapshot) = region_and_snapshot(&build, true);
    let dissolved = &mut snapshot.systems.as_mut().expect("systèmes").dissolved[0];
    *dissolved.members.last_mut().expect("membre") = 10_000;
    assert!(encode_decode(&snapshot).is_err());
}

#[test]
fn a_member_local_of_an_unknown_system_is_refused_at_decoding() {
    let build = region_build();
    let (_, mut snapshot) = region_and_snapshot(&build, false);
    let slot = snapshot
        .locals
        .iter()
        .position(|l| matches!(l, Local::Member { .. }))
        .expect("un membre");
    snapshot.locals[slot] = Local::Member {
        system: 99,
        member: 1,
    };
    assert!(encode_decode(&snapshot).is_err());
}

#[test]
fn the_orbit_count_must_match_the_system_members() {
    let build = region_build();
    let (_, mut snapshot) = region_and_snapshot(&build, false);
    snapshot.systems.as_mut().expect("systèmes").live[0]
        .orbits
        .pop();
    if let Ok(decoded) = encode_decode(&snapshot) {
        assert!(restore_into_fresh(&build, &decoded).is_err());
    }
}

/// M2 : le retrait d'une lune d'un système dissous ne décale pas les constantes de figure des autres.
#[test]
fn removing_a_moon_of_a_dissolved_system_keeps_the_figure_of_the_others() {
    let build = region_build();
    let (mut region, _) = region_and_snapshot(&build, true);
    let (system, members): (usize, Vec<usize>) = {
        let subs = region.subs.as_ref().expect("sous-systèmes");
        let d: &Dissolved = &subs.dissolved[0];
        (d.system, d.members.clone())
    };
    let model = region
        .subs
        .as_ref()
        .expect("sous-systèmes")
        .def(system)
        .model();
    let k = model.figure_k_m2.clone();
    assert_ne!(
        k[2].to_bits(),
        k[3].to_bits(),
        "Europe et Ganymède ont des constantes différentes : le test discrimine ({k:?})"
    );
    // Retrait d'Europe (rang 2 : Io 1, Europe 2, Ganymède 3, Callisto 4).
    let europe = region
        .locals
        .iter()
        .position(|l| *l == Local::Massive(members[2]))
        .expect("Europe");
    region
        .apply_massive(T0_TDB_S + DAY_S, &[MassiveEdit::Remove { local: europe }])
        .expect("retrait");
    let blocks = region
        .block_systems(&region.massive_template)
        .expect("systèmes dissous");
    assert_eq!(
        blocks.len(),
        1,
        "le système reste un système (Io, Ganymède, Callisto)"
    );
    assert_eq!(blocks[0].members.len(), 4);
    // Le modèle construit directement sans Europe : Io, Ganymède, Callisto.
    let mut direct = (*model).clone();
    direct.figure_k_m2 = vec![k[0], k[1], k[3], k[4]];
    // Mêmes accélérations de figure sur une configuration quelconque (les 4 membres aux indices 0 à 3).
    let gm = [1.0e17, 5.9e12, 1.5e12, 8.9e12];
    let pos = [
        0.0, 0.0, 0.0, 4.2e8, 1.0e6, 2.0e6, 1.07e9, -3.0e6, 5.0e6, 1.88e9, 2.0e6, -4.0e6,
    ];
    let vel = [
        0.0, 0.0, 0.0, 0.0, 1.7e4, 0.0, 0.0, 1.3e4, 0.0, 0.0, 8.2e3, 0.0,
    ];
    let idx = [0, 1, 2, 3];
    let mut from_region = [0.0_f64; 12];
    let mut from_direct = [0.0_f64; 12];
    blocks[0]
        .model
        .add_figure_and_1pn_terms(&idx, &gm, &pos, &vel, &mut from_region);
    direct.add_figure_and_1pn_terms(&idx, &gm, &pos, &vel, &mut from_direct);
    let bits = |a: &[f64; 12]| a.map(f64::to_bits);
    assert_eq!(
        bits(&from_region),
        bits(&from_direct),
        "figure de Ganymède après le retrait d'Europe = modèle sans Europe construit directement"
    );

    // Les rangs d'origine survivent à un aller-retour par le codec : la région restaurée applique les mêmes constantes.
    let snapshot = RegionPropagator::snapshot(&region);
    let snapshot: &NBodySnapshot<Ias15> =
        snapshot.as_any().downcast_ref().expect("snapshot N-corps");
    let decoded = encode_decode(snapshot).expect("décodage");
    let ranks = decoded.systems.as_ref().expect("systèmes").dissolved[0]
        .ranks
        .clone();
    assert_eq!(
        ranks,
        vec![0, 1, 3, 4],
        "Io, Ganymède, Callisto gardent leur rang d'origine"
    );
    let mut fresh = concrete_region(&build);
    RegionPropagator::restore(&mut fresh, &decoded).expect("restauration");
    let restored = fresh
        .block_systems(&fresh.massive_template)
        .expect("systèmes dissous");
    assert_eq!(restored[0].model.figure_k_m2, blocks[0].model.figure_k_m2);
}

/// Revue m1 : seule la région qui porte le système vivant est visée par la dissolution.
#[test]
fn a_region_reports_only_the_systems_it_still_carries_alive() {
    let build = region_build();
    let mut region = concrete_region(&build);
    assert!((0..5).all(|rank| RegionPropagator::has_live_subsystem(&region, rank)));
    assert!(!RegionPropagator::has_live_subsystem(&region, 99));
    region.advance_to(T0_TDB_S + DAY_S).expect("avance");
    region
        .dissolve_subsystem(T0_TDB_S + DAY_S, 0)
        .expect("dissolution");
    assert!(!RegionPropagator::has_live_subsystem(&region, 0), "dissous");
    assert!(RegionPropagator::has_live_subsystem(&region, 1), "vivant");
    // Une région sans système n'en porte aucun.
    let mut plain = build.clone();
    plain.systems = None;
    let single = concrete_region(&plain);
    assert!(!RegionPropagator::has_live_subsystem(&single, 0));
}
