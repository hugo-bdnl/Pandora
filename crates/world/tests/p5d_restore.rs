//! Lot P5d, étape S1 (ADR-0021, « Préalables P5d », preuve 2) : restaurer un snapshot dont le propagateur n'a pas le
//! type du propagateur vivant (N-corps, analytique, figé).
//!
//! | Test | Critère (plan-p5d.md § S1) |
//! |---|---|
//! | `nbody_restore_on_the_live_region_or_on_an_instance_is_bit_identical` | 1 (N-corps, 1, 2, 3 et 6 fils, pas comptés) |
//! | `analytic_and_frozen_restore_on_the_live_region_or_on_an_instance_is_bit_identical` | 1 (analytique, figé) |
//! | `a_snapshot_restores_across_every_pair_of_levels_and_replays_the_direct_run` | 2 (monde composé, 6 paires de types) |
//! | `a_refused_recent_snapshot_falls_back_to_the_anchor_across_a_level_change` | 3 (repli sur l'ancre) |
//! | `a_refused_instance_leaves_every_region_untouched` | 2 (tout ou rien) |
//! | `exact_states_at_is_the_exact_cut_and_close_to_the_dense_output` | 4 |
//! | `a_region_born_at_te_stays_unreadable_before_te_through_snapshots_and_outside_the_hash` | `readable_from` (plan § S1) |
//!
//! Critère 5 (aucun hachage attendu des tests existants ne change) : la suite entière de `pandora-world` passe sans
//! modification d'un attendu.

mod support;

use std::sync::{Arc, Mutex};

use pandora_events::Change;
use pandora_model::galactic::solar_system_origin;
use pandora_model::{
    CategoryId, Fidelity, ModelId, ObjectId, ObjectStore, Region, RegionId, StateVector,
};
use pandora_sim::constants::{AU_M, DAY_S, DEFAULT_EPS, GM_SUN_M3_PER_S2, JULIAN_YEAR_S};
use pandora_sim::{Contact, ForceKernel, ForceModel, Ias15, Ias15Config, SimError};
use pandora_world::region::nbody::default_step_params;
use pandora_world::region::{
    AnalyticRegion, FrozenRegion, NBodyRegion, NBodySnapshot, PropagatorSnapshot, RebuildContext,
    RegionPropagator,
};
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::world::{RegionBody, RegionBuild, RegionSlot, World, WorldConfig};
use pandora_world::{SnapshotClass, WorldError};
use sha2::{Digest, Sha256};
use support::{object, registry, state};

const T0_TDB_S: f64 = 0.0;
const SPECKS: usize = 60;
const GM_EARTH: f64 = 3.986_004_418e14;
const GM_MARS: f64 = 4.282_837e13;
/// TOL-37 (`docs/physics/tolerances.md`) : sortie dense d'une masse-test contre la coupe exacte.
const TOL_37_M: f64 = 1.0;
const ALL_LEVELS: [Fidelity; 3] = [Fidelity::NBody, Fidelity::Analytic, Fidelity::Frozen];

// ---------------------------------------------------------------------------------------------- système de test

fn circular_speed(gm: f64, r: f64) -> f64 {
    (gm / r).sqrt()
}

/// Soleil (0), Terre (1), Mars (2), puis `SPECKS` masses-tests (ids 10..) sur des orbites liées excentriques,
/// de 1,7 à 2,9 au : angles par rotation répétée d'un angle rationnel (pas de trigonométrie hors `det_math`).
fn solar_bodies() -> Vec<RegionBody> {
    let body = |id, role, state, gm, radius_m| RegionBody {
        id: ObjectId(id),
        role,
        state,
        gm_m3_per_s2: gm,
        radius_m,
    };
    use pandora_model::DynamicsRole::{Massive, TestMass};
    let mut bodies = vec![
        body(
            0,
            Massive,
            state([0.0; 3], [0.0; 3]),
            GM_SUN_M3_PER_S2,
            6.957e8,
        ),
        body(
            1,
            Massive,
            state(
                [AU_M, 0.0, 0.0],
                [0.0, circular_speed(GM_SUN_M3_PER_S2, AU_M) * 1.01, 0.0],
            ),
            GM_EARTH,
            6.371e6,
        ),
        body(
            2,
            Massive,
            state(
                [0.0, 1.52 * AU_M, 0.0],
                [-circular_speed(GM_SUN_M3_PER_S2, 1.52 * AU_M), 0.0, 0.0],
            ),
            GM_MARS,
            3.3895e6,
        ),
    ];
    let (mut cx, mut cy) = (1.0_f64, 0.0_f64);
    for k in 0..SPECKS {
        let r = (1.7 + 0.02 * k as f64) * AU_M;
        let v = circular_speed(GM_SUN_M3_PER_S2, r) * (1.0 + 0.03 * (k % 7) as f64 / 7.0);
        bodies.push(body(
            10 + k as u64,
            TestMass,
            state([r * cx, r * cy, 0.0], [-v * cy, v * cx, 0.02 * v * cy]),
            0.0,
            0.0,
        ));
        (cx, cy) = (0.8 * cx - 0.6 * cy, 0.6 * cx + 0.8 * cy);
    }
    bodies
}

fn solar_build() -> RegionBuild {
    RegionBuild {
        non_gravity: Vec::new(),
        flat_planets: Default::default(),
        zonal: None,
        systems: None,
        t0_tdb_s: T0_TDB_S,
        grid_epoch_tdb_s: T0_TDB_S,
        primary: Some(ObjectId(0)),
        bodies: solar_bodies(),
        solar_1pn: true,
        test_mass_categories: vec![CategoryId::new("speck")],
    }
}

fn nbody_region(build: &RegionBuild, shards: usize) -> NBodyRegion<Ias15> {
    NBodyRegion::new(
        build,
        Ias15::new(Ias15Config::default()).expect("intégrateur"),
        ForceModel {
            kernel: ForceKernel::Pairwise,
            solar_1pn: build.solar_1pn,
        },
        default_step_params(build.grid_epoch_tdb_s, DEFAULT_EPS),
        shards,
    )
    .expect("région N-corps")
}

/// Un propagateur du niveau demandé sur les mêmes corps (mêmes états à `t0`).
fn region_of(level: Fidelity, build: &RegionBuild, shards: usize) -> Box<dyn RegionPropagator> {
    let states: Vec<StateVector> = build.bodies.iter().map(|b| b.state).collect();
    match level {
        Fidelity::NBody => Box::new(nbody_region(build, shards)),
        Fidelity::Analytic => {
            let gm = build.bodies.iter().map(|b| b.gm_m3_per_s2).collect();
            Box::new(
                AnalyticRegion::with_masses(build.t0_tdb_s, 0, gm, states).expect("analytique"),
            )
        }
        Fidelity::Frozen => Box::new(FrozenRegion::new(build.t0_tdb_s, states).expect("figé")),
    }
}

fn digest(p: &dyn RegionPropagator) -> [u8; 32] {
    let mut h = Sha256::new();
    p.hash_into(&mut h);
    h.finalize().into()
}

fn context(shards: usize) -> RebuildContext {
    RebuildContext {
        flat_planets: Default::default(),
        shards,
        test_mass_categories: vec![CategoryId::new("speck")],
        oblate: Default::default(),
        local_ids: Vec::new(),
        debris: Default::default(),
        systems: None,
    }
}

fn day(days: f64) -> f64 {
    T0_TDB_S + days * DAY_S
}

fn one_year_later(t: f64) -> f64 {
    t + JULIAN_YEAR_S
}

// ---------------------------------------------------------------------------------------------------- critère 1

#[test]
fn nbody_restore_on_the_live_region_or_on_an_instance_is_bit_identical() {
    for shards in [1, 2, 3, 6] {
        let build = solar_build();
        let mut live = nbody_region(&build, shards);
        // En milieu de bloc de 32 j : le snapshot est pris à l'état commun du bloc, le rejeu rattrape l'instant.
        live.advance_to(day(100.3)).unwrap();
        let snapshot = live.snapshot();
        let saved: &NBodySnapshot<Ias15> = snapshot.as_any().downcast_ref().unwrap();
        // Le propagateur vivant s'écarte du snapshot (autre instant, anneau et tampons différents).
        live.advance_to(day(170.0)).unwrap();
        live.restore(snapshot.as_ref()).unwrap();
        let mut instance = saved.instantiate_region(&context(shards)).unwrap();
        assert_eq!(
            digest(&live),
            digest(&instance),
            "{shards} fils, après restauration"
        );
        let end = one_year_later(day(100.3));
        live.advance_to(end).unwrap();
        instance.advance_to(end).unwrap();
        assert_eq!(
            digest(&live),
            digest(&instance),
            "{shards} fils, un an plus tard"
        );
        assert_eq!(
            live.massive().accepted_step_count(),
            instance.massive().accepted_step_count(),
            "{shards} fils : pas massifs"
        );
        assert_eq!(
            live.propagator().stats().steps,
            instance.propagator().stats().steps,
            "{shards} fils : sous-pas des masses-tests"
        );
        // Chaque masse-test, bit à bit.
        for local in 0..build.bodies.len() {
            let (a, b) = (
                live.state(local, end).unwrap(),
                instance.state(local, end).unwrap(),
            );
            assert_eq!(a, b, "{shards} fils, objet local {local}");
        }
        // La même instance par la voie du trait (celle du monde).
        let boxed = snapshot.instantiate(&context(shards)).unwrap();
        assert_eq!(boxed.fidelity(), Fidelity::NBody);
    }
}

#[test]
fn analytic_and_frozen_restore_on_the_live_region_or_on_an_instance_is_bit_identical() {
    for level in [Fidelity::Analytic, Fidelity::Frozen] {
        let build = solar_build();
        let mut live = region_of(level, &build, 1);
        live.advance_to(day(100.3)).unwrap();
        let snapshot = live.snapshot();
        assert_eq!(snapshot.fidelity(), Some(level));
        live.advance_to(day(170.0)).unwrap();
        live.restore(snapshot.as_ref()).unwrap();
        let mut instance = snapshot.instantiate(&context(1)).unwrap();
        assert_eq!(instance.fidelity(), level);
        assert_eq!(
            digest(live.as_ref()),
            digest(instance.as_ref()),
            "{level:?}"
        );
        let end = one_year_later(day(100.3));
        live.advance_to(end).unwrap();
        instance.advance_to(end).unwrap();
        assert_eq!(
            digest(live.as_ref()),
            digest(instance.as_ref()),
            "{level:?}, un an plus tard"
        );
        for local in 0..build.bodies.len() {
            assert_eq!(
                live.state(local, end).unwrap(),
                instance.state(local, end).unwrap(),
                "{level:?}, objet local {local}"
            );
        }
    }
}

// ----------------------------------------------------------------------------------- propagateur de test à changer

struct Shared {
    inner: Box<dyn RegionPropagator>,
    /// Vrai : `snapshot` rend un snapshot que `instantiate` refuse (snapshot corrompu).
    poison_snapshots: bool,
}

/// Propagateur de test qui délègue à un propagateur échangeable depuis le test : le monde de `from_parts` ne
/// permet pas, avant `set-fidelity` (S3), de changer le type d'un propagateur vivant.
#[derive(Clone)]
struct Swappable(Arc<Mutex<Shared>>);

impl Swappable {
    fn new(inner: Box<dyn RegionPropagator>, poison_snapshots: bool) -> Self {
        Self(Arc::new(Mutex::new(Shared {
            inner,
            poison_snapshots,
        })))
    }

    fn with<T>(&self, f: impl FnOnce(&mut Shared) -> T) -> T {
        f(&mut self.0.lock().expect("verrou"))
    }

    fn swap(&self, inner: Box<dyn RegionPropagator>) {
        self.with(|s| s.inner = inner);
    }

    fn poison(&self, on: bool) {
        self.with(|s| s.poison_snapshots = on);
    }
}

struct Poisoned(Fidelity);

impl PropagatorSnapshot for Poisoned {
    fn bytes(&self) -> usize {
        std::mem::size_of::<Fidelity>()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn fidelity(&self) -> Option<Fidelity> {
        Some(self.0)
    }
    fn instantiate(&self, _: &RebuildContext) -> Result<Box<dyn RegionPropagator>, WorldError> {
        Err(WorldError::Sim(SimError::Invalid(
            "snapshot corrompu (test)".into(),
        )))
    }
}

impl RegionPropagator for Swappable {
    fn fidelity(&self) -> Fidelity {
        self.with(|s| s.inner.fidelity())
    }
    fn model(&self) -> ModelId {
        self.with(|s| s.inner.model())
    }
    fn time_tdb_s(&self) -> f64 {
        self.with(|s| s.inner.time_tdb_s())
    }
    fn advance_to(&mut self, t: f64) -> Result<Vec<Contact>, WorldError> {
        self.with(|s| s.inner.advance_to(t))
    }
    fn state(&self, local: usize, t: f64) -> Result<StateVector, WorldError> {
        self.with(|s| s.inner.state(local, t))
    }
    fn apply(&mut self, change: &Change, local: Option<usize>) -> Result<(), WorldError> {
        self.with(|s| s.inner.apply(change, local))
    }
    fn snapshot(&self) -> Box<dyn PropagatorSnapshot> {
        self.with(|s| {
            if s.poison_snapshots {
                Box::new(Poisoned(s.inner.fidelity())) as Box<dyn PropagatorSnapshot>
            } else {
                s.inner.snapshot()
            }
        })
    }
    fn restore(&mut self, snapshot: &dyn PropagatorSnapshot) -> Result<(), WorldError> {
        self.with(|s| s.inner.restore(snapshot))
    }
    fn can_restore(&self, snapshot: &dyn PropagatorSnapshot) -> Result<(), WorldError> {
        self.with(|s| s.inner.can_restore(snapshot))
    }
    fn hash_into(&self, h: &mut Sha256) {
        self.with(|s| s.inner.hash_into(h));
    }
    fn primary_local(&self) -> Option<usize> {
        self.with(|s| s.inner.primary_local())
    }
}

// ----------------------------------------------------------------------------------------------- monde de test

fn config(threads: usize, snapshot_policy: SnapshotPolicy) -> WorldConfig {
    WorldConfig {
        snapshot_policy,
        threads,
    }
}

fn solar_store() -> ObjectStore {
    let reg = registry();
    let mut objects = vec![
        object(0, "star", "Sun", 0, GM_SUN_M3_PER_S2, 6.957e8),
        object(1, "planet", "Earth", 0, GM_EARTH, 6.371e6),
        object(2, "planet", "Mars", 0, GM_MARS, 3.3895e6),
    ];
    objects.extend((0..SPECKS).map(|k| object(10 + k as u64, "speck", "speck", 0, 0.0, 0.0)));
    objects.into_iter().fold(ObjectStore::empty(), |s, o| {
        s.with_object(o, &reg).expect("objet")
    })
}

fn solar_slot(level: Fidelity, propagator: Box<dyn RegionPropagator>) -> RegionSlot {
    RegionSlot {
        region: Region {
            id: RegionId(0),
            name: "solar-system".into(),
            origin: solar_system_origin(),
            fidelity: level,
            primary: Some(ObjectId(0)),
        },
        propagator,
        locals: solar_bodies().iter().map(|b| b.id).collect(),
    }
}

fn solar_world(level: Fidelity, propagator: Box<dyn RegionPropagator>, cfg: WorldConfig) -> World {
    World::from_parts(
        registry(),
        solar_store(),
        vec![solar_slot(level, propagator)],
        T0_TDB_S,
        cfg,
    )
    .expect("monde")
}

/// Monde de référence : le propagateur du niveau `level`, sans aucun changement de type.
fn reference_world(level: Fidelity, threads: usize) -> World {
    solar_world(
        level,
        region_of(level, &solar_build(), threads),
        config(threads, SnapshotPolicy::default()),
    )
}

// ---------------------------------------------------------------------------------------------------- critère 2

#[test]
fn a_snapshot_restores_across_every_pair_of_levels_and_replays_the_direct_run() {
    for snapshot_level in ALL_LEVELS {
        for live_level in ALL_LEVELS.into_iter().filter(|l| *l != snapshot_level) {
            for threads in [1, 2, 3, 6] {
                let label =
                    format!("snapshot {snapshot_level:?}, vivant {live_level:?}, {threads} fils");
                let build = solar_build();
                let swappable = Swappable::new(region_of(snapshot_level, &build, threads), false);
                let mut world = solar_world(
                    snapshot_level,
                    Box::new(swappable.clone()),
                    config(threads, SnapshotPolicy::default()),
                );
                let mut reference = reference_world(snapshot_level, threads);
                world.advance_to(day(40.0)).unwrap();
                // Le propagateur vivant devient d'un autre type, comme après un changement de niveau.
                let mut other = region_of(live_level, &build, threads);
                other.advance_to(day(40.0)).unwrap();
                swappable.swap(other);
                world.advance_to(day(60.0)).unwrap();

                world.rewind_to(day(50.0)).expect(&label);
                reference.advance_to(day(50.0)).unwrap();
                assert_eq!(world.regions()[0].fidelity, snapshot_level, "{label}");
                assert_eq!(
                    world.state_hash(),
                    reference.state_hash(),
                    "{label} : à t = 50 j"
                );

                let end = one_year_later(T0_TDB_S);
                world.advance_to(end).unwrap();
                reference.advance_to(end).unwrap();
                assert_eq!(
                    world.state_hash(),
                    reference.state_hash(),
                    "{label} : un an plus tard"
                );
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------------- critère 3

#[test]
fn a_refused_recent_snapshot_falls_back_to_the_anchor_across_a_level_change() {
    for (snapshot_level, live_level) in [
        (Fidelity::NBody, Fidelity::Analytic),
        (Fidelity::Analytic, Fidelity::Frozen),
        (Fidelity::Frozen, Fidelity::NBody),
    ] {
        let label = format!("snapshot {snapshot_level:?}, vivant {live_level:?}");
        let build = solar_build();
        let swappable = Swappable::new(region_of(snapshot_level, &build, 2), false);
        let mut world = solar_world(
            snapshot_level,
            Box::new(swappable.clone()),
            config(2, SnapshotPolicy::default()),
        );
        let mut reference = reference_world(snapshot_level, 2);
        world.advance_to(day(40.0)).unwrap();
        // Snapshot « récent » à 40 j qu'aucune instance ne saura relire : le repli passe à l'ancre.
        swappable.poison(true);
        world.account_compute(1.0e9);
        swappable.poison(false);
        assert!(
            world
                .snapshot_times_tdb_s()
                .contains(&(SnapshotClass::Recent, day(40.0))),
            "{label} : le snapshot récent existe"
        );
        let mut other = region_of(live_level, &build, 2);
        other.advance_to(day(40.0)).unwrap();
        swappable.swap(other);
        world.advance_to(day(60.0)).unwrap();

        world.rewind_to(day(50.0)).expect(&label);
        reference.advance_to(day(50.0)).unwrap();
        assert_eq!(world.state_hash(), reference.state_hash(), "{label}");
        assert_eq!(world.regions()[0].fidelity, snapshot_level, "{label}");
    }
}

#[test]
fn a_refused_instance_leaves_every_region_untouched() {
    // Région 0 : analytique -> figé (instance valide). Région 1 : figé -> analytique, dont le snapshot est corrompu.
    let build = solar_build();
    let first = Swappable::new(region_of(Fidelity::Analytic, &build, 1), false);
    let pair_states = vec![
        state([0.0; 3], [0.0; 3]),
        state(
            [1.2e11, 0.0, 0.0],
            [0.0, circular_speed(1.2e20, 1.2e11), 0.0],
        ),
    ];
    let second = Swappable::new(
        Box::new(FrozenRegion::new(T0_TDB_S, pair_states.clone()).unwrap()),
        true,
    );
    let reg = registry();
    let store = solar_store()
        .with_object(object(100, "star", "Fictive A", 1, 1.2e20, 7.0e8), &reg)
        .unwrap()
        .with_object(object(101, "planet", "Fictive A b", 1, 3.0e14, 6.0e6), &reg)
        .unwrap();
    let second_slot = RegionSlot {
        region: Region {
            id: RegionId(1),
            name: "fictive".into(),
            origin: solar_system_origin(),
            fidelity: Fidelity::Frozen,
            primary: Some(ObjectId(100)),
        },
        propagator: Box::new(second.clone()),
        locals: vec![ObjectId(100), ObjectId(101)],
    };
    let mut world = World::from_parts(
        registry(),
        store,
        vec![
            solar_slot(Fidelity::Analytic, Box::new(first.clone())),
            second_slot,
        ],
        T0_TDB_S,
        config(1, SnapshotPolicy::default()),
    )
    .unwrap();
    second.poison(false);
    world.advance_to(day(20.0)).unwrap();
    let mut frozen = region_of(Fidelity::Frozen, &build, 1);
    frozen.advance_to(day(20.0)).unwrap();
    first.swap(frozen);
    let mut analytic =
        AnalyticRegion::with_masses(day(20.0), 0, vec![1.2e20, 0.0], pair_states).unwrap();
    analytic.advance_to(day(20.0)).unwrap();
    second.swap(Box::new(analytic));

    let (hash, time) = (world.state_hash(), world.time_tdb_s());
    assert!(
        world.rewind_to(day(10.0)).is_err(),
        "le snapshot corrompu est refusé"
    );
    assert_eq!(world.state_hash(), hash, "aucune région n'a été touchée");
    assert_eq!(world.time_tdb_s(), time);
    assert_eq!(
        first.fidelity(),
        Fidelity::Frozen,
        "la région 0 garde son propagateur vivant"
    );
}

// ---------------------------------------------------------------------------------------------------- critère 4

#[test]
fn exact_states_at_is_the_exact_cut_and_close_to_the_dense_output() {
    let build = solar_build();
    let t_e = day(100.3);
    let (mut region, mut copy) = (nbody_region(&build, 2), nbody_region(&build, 1));
    region.advance_to(t_e).unwrap();
    copy.advance_to(t_e).unwrap();
    let count = build.bodies.len();
    let dense: Vec<StateVector> = (0..count).map(|l| region.state(l, t_e).unwrap()).collect();

    let exact = region.exact_states_at(t_e).unwrap();
    copy.hard_sync(t_e, false).unwrap();
    assert_eq!(exact.len(), count);
    let mut worst_m = 0.0_f64;
    for (local, (e, d)) in exact.iter().zip(&dense).enumerate() {
        assert_eq!(
            *e,
            copy.state(local, t_e).unwrap(),
            "coupe exacte, objet {local}"
        );
        let gap = (0..3)
            .map(|k| (e.position_m[k] - d.position_m[k]) * (e.position_m[k] - d.position_m[k]))
            .sum::<f64>()
            .sqrt();
        worst_m = worst_m.max(gap);
    }
    println!(
        "exact_states_at : écart maximal à la sortie dense = {worst_m:e} m (TOL-37 : {TOL_37_M} m)"
    );
    assert!(worst_m <= TOL_37_M, "écart {worst_m} m");
    // Analytique et figé : lecture directe, sans changement de la région.
    for level in [Fidelity::Analytic, Fidelity::Frozen] {
        let mut other = region_of(level, &build, 1);
        other.advance_to(t_e).unwrap();
        let read = other.exact_states_at(t_e).unwrap();
        for (local, s) in read.iter().enumerate() {
            assert_eq!(
                *s,
                other.state(local, t_e).unwrap(),
                "{level:?}, objet {local}"
            );
        }
    }
}

// ------------------------------------------------------------------------------------- lecture bornée (plan § S1)

#[test]
fn a_region_born_at_te_stays_unreadable_before_te_through_snapshots_and_outside_the_hash() {
    let build = solar_build();
    let t_e = day(30.0);
    let states: Vec<StateVector> = build.bodies.iter().map(|b| b.state).collect();
    let gm: Vec<f64> = build.bodies.iter().map(|b| b.gm_m3_per_s2).collect();
    let plain = AnalyticRegion::with_masses(T0_TDB_S, 0, gm.clone(), states.clone()).unwrap();
    let born = AnalyticRegion::with_masses(T0_TDB_S, 0, gm, states.clone())
        .unwrap()
        .readable_from(t_e);
    assert_eq!(plain.earliest_readable_tdb_s(), None);
    assert_eq!(born.earliest_readable_tdb_s(), Some(t_e));
    assert_eq!(
        digest(&plain),
        digest(&born),
        "hors du hachage : pandora-analytic/2 inchangé"
    );
    let frozen_born = FrozenRegion::new(T0_TDB_S, states)
        .unwrap()
        .readable_from(t_e);
    assert_eq!(frozen_born.earliest_readable_tdb_s(), Some(t_e));
    for region in [&born as &dyn RegionPropagator, &frozen_born] {
        let instance = region.snapshot().instantiate(&context(1)).unwrap();
        assert_eq!(instance.earliest_readable_tdb_s(), Some(t_e));
        let mut live = region_of(region.fidelity(), &build, 1);
        live.restore(region.snapshot().as_ref()).unwrap();
        assert_eq!(live.earliest_readable_tdb_s(), Some(t_e));
    }
}
