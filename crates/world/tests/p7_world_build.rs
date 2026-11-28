//! Lot P7 : construction du monde du système solaire depuis des conditions initiales (`World::new_with_factory`) et
//! règles du primaire (`docs/physics/modele-dynamique.md`, règles 1 et 2 du 2026-10-23). Le propagateur N-corps est
//! fourni par le lot P3 ; ici, le constructeur reçoit `RegionBuild` et rend un propagateur de test.

mod support;

use std::cell::RefCell;

use pandora_data::{FIRST_RUNTIME_OBJECT_ID, InitialConditions};
use pandora_model::galactic::solar_system_origin;
use pandora_model::{DynamicsRole, Fidelity, ModelError, ObjectId, RegionId};
use pandora_sim::SimError;
use pandora_world::WorldError;
use pandora_world::region::RegionPropagator;
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::world::{RegionBuild, World, WorldConfig};
use support::{DriftNBody, empty_frame, object, registry, state};

fn cfg() -> WorldConfig {
    WorldConfig {
        snapshot_policy: SnapshotPolicy::default(),
        threads: 1,
    }
}

fn initial(gm_sun: f64) -> InitialConditions {
    InitialConditions {
        t0_tdb_s: 100.0,
        grid_epoch_tdb_s: 50.0,
        objects: vec![
            (
                object(0, "star", "Sun", 0, gm_sun, 6.957e8),
                state([0.0; 3], [0.0; 3]),
            ),
            (
                object(1, "planet", "Earth", 0, 3.986e14, 6.371e6),
                state([1.496e11, 0.0, 0.0], [0.0, 2.978e4, 0.0]),
            ),
            (
                object(2, "speck", "Test mass", 0, 0.0, 0.0),
                state([2.0e11, 0.0, 0.0], [0.0, 2.0e4, 0.0]),
            ),
            (
                object(3, "planet", "Mars", 0, 4.28e13, 3.39e6),
                state([2.28e11, 0.0, 0.0], [0.0, 2.4e4, 0.0]),
            ),
        ],
        systems: Vec::new(),
        oblate: Vec::new(),
        digests: Vec::new(),
    }
}

fn drift_factory(
    seen: &RefCell<Option<RegionBuild>>,
) -> impl FnOnce(&RegionBuild) -> Result<Box<dyn RegionPropagator>, WorldError> + '_ {
    move |build| {
        *seen.borrow_mut() = Some(build.clone());
        let states = build.bodies.iter().map(|b| b.state).collect();
        Ok(Box::new(DriftNBody::new(build.t0_tdb_s, states)) as Box<dyn RegionPropagator>)
    }
}

#[test]
fn the_primary_is_body_zero_and_the_region_is_the_solar_system_at_the_galactic_position() {
    let seen = RefCell::new(None);
    let world = World::new_with_factory(
        registry(),
        initial(1.327e20),
        solar_system_origin(),
        cfg(),
        drift_factory(&seen),
    )
    .unwrap();
    let build = seen.into_inner().unwrap();
    assert_eq!(build.t0_tdb_s, 100.0);
    assert_eq!(build.grid_epoch_tdb_s, 50.0);
    assert_eq!(build.primary, Some(ObjectId(0)));
    assert!(build.solar_1pn);
    assert_eq!(
        build.bodies[0].id,
        ObjectId(0),
        "règle 1 : le primaire est à l'indice 0"
    );
    assert_eq!(build.bodies[0].gm_m3_per_s2, 1.327e20);
    assert_eq!(build.bodies[0].radius_m, 6.957e8);
    let ids: Vec<u64> = build.bodies.iter().map(|b| b.id.0).collect();
    assert_eq!(ids, [0, 1, 2, 3]);
    assert_eq!(build.bodies[2].role, DynamicsRole::TestMass);

    let regions = world.regions();
    assert_eq!(regions.len(), 1);
    assert_eq!(regions[0].id, RegionId(0));
    assert_eq!(regions[0].fidelity, Fidelity::NBody);
    assert_eq!(regions[0].primary, Some(ObjectId(0)));
    assert_eq!(regions[0].origin, solar_system_origin());
    assert_eq!(world.time_tdb_s(), 100.0);

    // Ids d'exécution : aucun id déjà réservé à `data` n'est redistribué.
    assert_eq!(world.objects().next_id(), ObjectId(FIRST_RUNTIME_OBJECT_ID));
    // Panneau : Terre vue du Soleil.
    let earth = world.state_of(ObjectId(1)).unwrap();
    assert_eq!(earth.distance_to_sun_m, Some(1.496e11));
    assert_eq!(
        earth.heliocentric.unwrap().velocity_m_per_s,
        [0.0, 2.978e4, 0.0]
    );
    // Publication : la masse-test va dans `test_mass_positions`, pas dans `objects`.
    let mut frame = empty_frame();
    world.publish(100.0, &mut frame).unwrap();
    assert_eq!(
        frame.objects.iter().map(|o| o.id.0).collect::<Vec<_>>(),
        [0, 1, 3]
    );
    assert_eq!(frame.test_mass_positions.len(), 1);
}

#[test]
fn a_primary_without_mass_is_refused_before_any_propagator_is_built() {
    let seen = RefCell::new(None);
    let err = World::new_with_factory(
        registry(),
        initial(0.0),
        solar_system_origin(),
        cfg(),
        drift_factory(&seen),
    )
    .err()
    .unwrap();
    assert!(matches!(err, WorldError::Sim(SimError::PrimaryWithoutMass)));
    assert!(seen.into_inner().is_none());
}

#[test]
fn a_primary_with_a_non_finite_gm_is_refused_before_any_propagator_is_built() {
    for gm in [f64::INFINITY, f64::NAN] {
        let seen = RefCell::new(None);
        let err = World::new_with_factory(
            registry(),
            initial(gm),
            solar_system_origin(),
            cfg(),
            drift_factory(&seen),
        )
        .err()
        .unwrap();
        assert!(matches!(err, WorldError::Sim(SimError::PrimaryWithoutMass)));
        assert!(seen.into_inner().is_none());
    }
}

#[test]
fn invalid_initial_conditions_are_refused() {
    let seen = RefCell::new(None);
    // Objet hors de la région du système solaire.
    let mut init = initial(1.327e20);
    init.objects[1].0.region = RegionId(3);
    assert!(
        World::new_with_factory(
            registry(),
            init,
            solar_system_origin(),
            cfg(),
            drift_factory(&seen)
        )
        .is_err()
    );
    // Catégorie inconnue du registre.
    let mut init = initial(1.327e20);
    init.objects[1].0.category = pandora_model::CategoryId::new("unregistered");
    let err = World::new_with_factory(
        registry(),
        init,
        solar_system_origin(),
        cfg(),
        drift_factory(&seen),
    )
    .err()
    .unwrap();
    assert!(matches!(
        err,
        WorldError::Model(ModelError::UnknownCategory(_))
    ));
    // Instant non fini.
    let mut init = initial(1.327e20);
    init.t0_tdb_s = f64::NAN;
    assert!(matches!(
        World::new_with_factory(
            registry(),
            init,
            solar_system_origin(),
            cfg(),
            drift_factory(&seen)
        )
        .err()
        .unwrap(),
        WorldError::OutOfRange(_)
    ));
    // Le constructeur de propagateur échoue : l'erreur remonte.
    let failing = |_: &RegionBuild| -> Result<Box<dyn RegionPropagator>, WorldError> {
        Err(WorldError::Channel)
    };
    assert!(matches!(
        World::new_with_factory(
            registry(),
            initial(1.327e20),
            solar_system_origin(),
            cfg(),
            failing
        )
        .err()
        .unwrap(),
        WorldError::Channel
    ));
}

#[test]
fn a_state_hash_is_reproducible_and_reacts_to_time() {
    let build = || {
        let seen = RefCell::new(None);
        World::new_with_factory(
            registry(),
            initial(1.327e20),
            solar_system_origin(),
            cfg(),
            drift_factory(&seen),
        )
        .unwrap()
    };
    let (mut a, b) = (build(), build());
    assert_eq!(a.state_hash(), b.state_hash());
    a.advance_to(5000.0).unwrap();
    assert_ne!(a.state_hash(), b.state_hash());
    let mut c = build();
    c.advance_to(5000.0).unwrap();
    assert_eq!(
        a.state_hash(),
        c.state_hash(),
        "deux lancements : bit-identiques"
    );
}

#[test]
fn a_primary_that_is_not_the_first_object_is_refused_not_reordered() {
    let seen = RefCell::new(None);
    let mut init = initial(1.327e20);
    init.objects.swap(0, 2); // la masse-test en tête : les corps massifs ne commencent plus par le primaire
    let err = World::new_with_factory(
        registry(),
        init,
        solar_system_origin(),
        cfg(),
        drift_factory(&seen),
    )
    .err()
    .unwrap();
    assert!(matches!(err, WorldError::Sim(SimError::Invalid(_))));
    assert!(seen.into_inner().is_none());
}
