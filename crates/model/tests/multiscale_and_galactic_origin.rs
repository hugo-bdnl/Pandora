//! Lot P7, CA-50 (volet noyau) : critère d'ENF-21 de part et d'autre d'une frontière de cellule à 0, 10²¹ et 10²⁶ m,
//! et position galactique du Soleil issue d'A1 (`docs/physics/constantes.md` § Soleil dans la Galaxie).
//!
//! Tolérance : 1 mm sur la distance relative de deux objets séparés de 10 km (critère d'ENF-21,
//! `docs/00-cadrage/exigences.md`). Les positions sont construites en (cellule, décalage) : un `f64` absolu à 10²⁶ m
//! a un pas de 1,7 × 10¹⁰ m et ne peut pas porter le millimètre (c'est la raison d'être de `UniversePos`).

use pandora_coords::glam::DVec3;
use pandora_coords::{CELL_SIZE_M, UniversePos};
use pandora_model::galactic::{
    SOLAR_SYSTEM_GALACTIC_POSITION_M, SUN_SGR_A_DISTANCE_M, solar_system_origin,
};
use pandora_model::{Fidelity, Region, RegionId};

const TOLERANCE_M: f64 = 1.0e-3;
const HALF_CELL_M: f64 = CELL_SIZE_M / 2.0;
/// Distances à l'origine de l'énoncé d'ENF-21.
const DISTANCES_FROM_ORIGIN_M: [f64; 3] = [0.0, 1.0e21, 1.0e26];

fn cell_at(distance_m: f64) -> i64 {
    (distance_m / CELL_SIZE_M).round() as i64
}

/// Écart entre la distance obtenue et la distance voulue, en mètres.
fn separation_error_m(a: UniversePos, delta_m: DVec3) -> f64 {
    let b = a.try_add(delta_m).unwrap();
    let got = UniversePos::delta_m(a, b);
    (got - delta_m).abs().max_element()
}

#[test]
fn two_objects_10_km_apart_straddling_a_cell_boundary_keep_millimetre_accuracy() {
    let offsets_below_boundary_m = [
        HALF_CELL_M - 5000.0,
        HALF_CELL_M - 5_000.123_456,
        HALF_CELL_M - 5_000.987_654_321,
    ];
    let delta_m = DVec3::new(6000.0, 8000.0, 0.0); // |delta| = 10 km
    let mut worst = 0.0_f64;
    for distance in DISTANCES_FROM_ORIGIN_M {
        let c = cell_at(distance);
        for off in offsets_below_boundary_m {
            let a = UniversePos {
                cell: [c, c, c],
                offset_m: DVec3::new(off, off, off),
            };
            let b = a.try_add(delta_m).unwrap();
            assert_eq!(b.cell[0], c + 1, "frontière franchie sur x à {distance} m");
            assert_eq!(b.cell[1], c + 1, "frontière franchie sur y à {distance} m");
            assert_eq!(b.cell[2], c);
            worst = worst.max(separation_error_m(a, delta_m));
        }
    }
    println!("CA-50 (model) : pire erreur de distance relative = {worst:e} m");
    assert!(
        worst <= TOLERANCE_M,
        "erreur de distance relative {worst} m > {TOLERANCE_M} m"
    );
}

#[test]
fn the_same_holds_across_the_lower_boundary_and_along_every_axis() {
    let mut worst = 0.0_f64;
    for distance in DISTANCES_FROM_ORIGIN_M {
        for sign in [1.0_f64, -1.0] {
            let c = cell_at(sign * distance);
            let start = -sign * (HALF_CELL_M - 5000.321);
            for (axis, delta) in [
                DVec3::new(-sign * 10_000.0, 0.0, 0.0),
                DVec3::new(0.0, -sign * 10_000.0, 0.0),
                DVec3::new(0.0, 0.0, -sign * 10_000.0),
                DVec3::new(
                    -sign * 5_773.502_691_896,
                    -sign * 5_773.502_691_896,
                    -sign * 5_773.502_691_896,
                ),
            ]
            .into_iter()
            .enumerate()
            {
                // Départ à 5 km de la frontière de la cellule, du côté qui sera franchi.
                let a = UniversePos {
                    cell: [c, c, c],
                    offset_m: DVec3::splat(start),
                };
                let b = a.try_add(delta).unwrap();
                assert_ne!(
                    b.cell, a.cell,
                    "frontière franchie, axe {axis}, distance {distance} m"
                );
                worst = worst.max(separation_error_m(a, delta));
            }
        }
    }
    println!("CA-50 (model) : pire erreur de distance relative = {worst:e} m");
    assert!(
        worst <= TOLERANCE_M,
        "erreur de distance relative {worst} m > {TOLERANCE_M} m"
    );
}

#[test]
fn region_places_a_local_position_in_the_universe_without_losing_the_millimetre() {
    // Une région à 10²⁶ m : deux objets locaux à 10 km l'un de l'autre.
    let origin = UniversePos {
        cell: [cell_at(1.0e26), 0, 0],
        offset_m: DVec3::new(HALF_CELL_M - 4000.0, 0.0, 0.0),
    };
    let region = Region {
        id: RegionId(1),
        name: "fictive".into(),
        origin,
        fidelity: Fidelity::Frozen,
        primary: None,
    };
    let a = region.universe_position([0.0, 0.0, 0.0]).unwrap();
    let b = region.universe_position([6000.0, 8000.0, 0.0]).unwrap();
    assert_eq!(a, origin);
    let d = UniversePos::delta_m(a, b);
    assert!((d - DVec3::new(6000.0, 8000.0, 0.0)).abs().max_element() <= TOLERANCE_M);
    assert!(region.universe_position([f64::NAN, 0.0, 0.0]).is_err());
}

#[test]
fn solar_system_origin_is_the_a1_position_in_a_frame_centred_on_sgr_a_star() {
    let origin = solar_system_origin();
    let got = UniversePos::delta_m(UniversePos::ORIGIN, origin);
    // Valeurs de constantes.md : r_SSB = −R0 û, 7 chiffres significatifs.
    let expected = DVec3::from_array(SOLAR_SYSTEM_GALACTIC_POSITION_M);
    assert!((got - expected).length() / expected.length() < 1.0e-15);
    assert!((got.length() - SUN_SGR_A_DISTANCE_M).abs() / SUN_SGR_A_DISTANCE_M < 1.0e-6);
    // Ordres de grandeur de constantes.md : (1,395 615 ; 2,228 718 ; 1,238 216) × 10^(19 ; 20 ; 20) m.
    assert!((got.x - 1.395_615e19).abs() < 1.0e13);
    assert!((got.y - 2.228_718e20).abs() < 1.0e14);
    assert!((got.z - 1.238_216e20).abs() < 1.0e14);
    // Le système solaire est à plus de 10^20 m de l'origine : des milliards de cellules, jamais un f64 de position.
    assert!(origin.cell.iter().all(|&c| c > 1_000_000));
}

#[test]
fn the_galactic_position_cites_its_sources() {
    let cite = pandora_model::galactic::SOLAR_SYSTEM_ORIGIN_SOURCE;
    for needle in [
        "GRAVITY",
        "2021",
        "A&A 647:A59",
        "Reid",
        "2004",
        "ApJ 616:872",
    ] {
        assert!(cite.contains(needle), "citation sans `{needle}` : {cite}");
    }
}
