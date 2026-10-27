//! Lot P7, CA-50 (volet noyau, côté `world`) : (1) la position galactique du Soleil d'A1 recoupée avec ses sources
//! (RA / Dec de Sgr A* et `R0`) ; (2) le critère d'ENF-21 de bout en bout par `World` : deux objets distants de 10 km,
//! de part et d'autre d'une frontière de cellule, dans une région placée à 0, 10²¹ et 10²⁶ m de l'origine, restent à
//! 10 km à 1 mm près dans les positions publiées par `state_of` et `publish`.

mod support;

use pandora_coords::glam::DVec3;
use pandora_coords::{CELL_SIZE_M, UniversePos};
use pandora_model::galactic::{
    SOLAR_SYSTEM_GALACTIC_POSITION_M, SUN_SGR_A_DISTANCE_M, solar_system_origin,
};
use pandora_model::{Fidelity, ObjectId, ObjectStore, Region, RegionId};
use pandora_sim::constants::AU_M;
use pandora_sim::det_math::{cos, sin};
use pandora_world::snapshots::SnapshotPolicy;
use pandora_world::world::{RegionSlot, World, WorldConfig};
use support::{empty_frame, object, registry, state};

const TOLERANCE_M: f64 = 1.0e-3;
const HALF_CELL_M: f64 = CELL_SIZE_M / 2.0;

#[test]
fn galactic_position_matches_its_published_sources() {
    // Direction de Sgr A* (ICRS, J2000), [RB04] note de la Table 1 : α = 17 h 45 min 40,0409 s,
    // δ = −29° 00′ 28,118″ (constantes.md). Position du Soleil dans un repère centré sur Sgr A* : −R0 û.
    let alpha = (17.0 + 45.0 / 60.0 + 40.0409 / 3600.0) * 15.0 * std::f64::consts::PI / 180.0;
    let delta = -(29.0 + 28.118 / 3600.0) * std::f64::consts::PI / 180.0;
    let u = [cos(delta) * cos(alpha), cos(delta) * sin(alpha), sin(delta)];
    // Les 8 chiffres de û donnés par constantes.md.
    for (got, doc) in u.iter().zip([-0.054_657_18, -0.872_843_98, -0.484_928_84]) {
        assert!((got - doc).abs() < 1.0e-8, "{got} contre {doc}");
    }
    // R0 = 8 275 pc ([GRAV21] éq. 38), parsec = (648 000/π) au exact ([B2] note 4).
    let parsec_m = 648_000.0 / std::f64::consts::PI * AU_M;
    let r0 = 8275.0 * parsec_m;
    assert!((r0 - SUN_SGR_A_DISTANCE_M).abs() / r0 < 1.0e-7, "R0 = {r0}");
    // Constantes du dépôt contre −R0 û recalculé : 7 chiffres significatifs de constantes.md.
    for axis in 0..3 {
        let expected = -r0 * u[axis];
        let got = SOLAR_SYSTEM_GALACTIC_POSITION_M[axis];
        assert!(
            (expected - got).abs() / SUN_SGR_A_DISTANCE_M < 1.0e-6,
            "axe {axis} : {expected} contre {got}"
        );
    }
}

/// Monde de deux objets figés à 10 km l'un de l'autre, région placée en `origin`.
fn two_objects_world(origin: UniversePos) -> World {
    let reg = registry();
    let store = ObjectStore::empty()
        .with_object(object(1, "planet", "a", 0, 1.0e14, 1.0), &reg)
        .unwrap()
        .with_object(object(2, "planet", "b", 0, 1.0e14, 1.0), &reg)
        .unwrap();
    let region = Region {
        id: RegionId(0),
        name: "synthetic".into(),
        origin,
        fidelity: Fidelity::Frozen,
        primary: None,
    };
    let propagator = pandora_world::FrozenRegion::new(
        0.0,
        vec![
            state([0.0; 3], [0.0; 3]),
            state([6000.0, 8000.0, 0.0], [0.0; 3]),
        ],
    )
    .unwrap();
    let slot = RegionSlot {
        region,
        propagator: Box::new(propagator),
        locals: vec![ObjectId(1), ObjectId(2)],
    };
    World::from_parts(
        reg,
        store,
        vec![slot],
        0.0,
        WorldConfig {
            snapshot_policy: SnapshotPolicy::default(),
            threads: 1,
        },
    )
    .unwrap()
}

#[test]
fn world_publishes_millimetre_relative_positions_across_cell_boundaries_at_every_scale() {
    let mut worst = 0.0_f64;
    for distance_m in [0.0_f64, 1.0e21, 1.0e26] {
        let c = (distance_m / CELL_SIZE_M).round() as i64;
        // Origine de région à 5 km sous la frontière haute de la cellule `c` sur x et y.
        let origin = UniversePos {
            cell: [c, c, c],
            offset_m: DVec3::new(HALF_CELL_M - 5000.0, HALF_CELL_M - 5_000.123_456, 0.0),
        };
        let world = two_objects_world(origin);
        let a = world.state_of(ObjectId(1)).unwrap();
        let b = world.state_of(ObjectId(2)).unwrap();
        assert_eq!(
            b.position.cell,
            [c + 1, c + 1, c],
            "frontière franchie à {distance_m} m"
        );
        let d = UniversePos::delta_m(a.position, b.position);
        let error = (d - DVec3::new(6000.0, 8000.0, 0.0)).abs().max_element();
        worst = worst.max(error);

        let mut frame = empty_frame();
        world.publish(0.0, &mut frame).unwrap();
        let (pa, pb) = (frame.objects[0].position, frame.objects[1].position);
        assert_eq!((pa, pb), (a.position, b.position));
    }
    println!(
        "CA-50 : pire erreur de distance relative (10 km, frontière de cellule, 0 / 1e21 / 1e26 m) = {worst:e} m"
    );
    assert!(worst <= TOLERANCE_M, "{worst} m");
}

#[test]
fn solar_system_region_sits_at_the_a1_galactic_position() {
    let origin = solar_system_origin();
    let world = two_objects_world(origin);
    let a = world.state_of(ObjectId(1)).unwrap();
    assert_eq!(a.position, origin);
    let from_sgr_a = UniversePos::delta_m(UniversePos::ORIGIN, a.position);
    assert!((from_sgr_a.length() - SUN_SGR_A_DISTANCE_M).abs() / SUN_SGR_A_DISTANCE_M < 1.0e-6);
}
