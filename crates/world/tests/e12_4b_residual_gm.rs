//! Lot 4b d'E1.2 : GM du point B du global = GM système de DE440 (`lunes-et-aplatissement.md` § 4.2 et § 7, `TOL-60` (c), `TOL-69`),
//! lu sur la région du produit (cinq sous-systèmes à `T0_TDB_S`).
//!
//! | Test | Contrôle |
//! |---|---|
//! | `the_global_gm_of_each_barycentre_is_the_de440_system_gm` | GM du corps B dans l'état massif = `GM_k` de `bodies.json`, à l'égalité f64 |
//! | `the_residual_of_each_system_matches_the_table` | `GM_B^glob - μ_S` (somme des GM du sous-système) = table du § 4.2 à 1e-6 km³/s² |
//! | `an_event_on_a_member_keeps_the_residual_constant` | `SetGm` d'une lune de Jupiter : B porte `μ_S' + δ_B` |
//! | `the_dissolution_drops_the_residual_and_nothing_else` | `Σ GM` du global baisse de `δ_B` à la dissolution (`TOL-69` amendé) |

mod e12_1d_common;

use e12_1d_common::IO;
use e12_1d_common::T0_TDB_S;
use e12_1d_common::region::{concrete_region, product_region_build};
use pandora_sim::constants::DAY_S;
use pandora_sim::{Ias15, Integrator};
use pandora_world::region::{MassiveEdit, NBodyRegion, RegionPropagator};
use serde_json::Value;

/// `δ_B` du § 4.2, km³/s², dans l'ordre des systèmes de la région (Jupiter, Saturne, Uranus, Neptune, Pluton).
const DELTA_B_KM3_S2: [f64; 5] = [2.258_557, 122.484_659, -4.287_594, -4.540_345, 0.072_738_5];
/// Numéros Horizons des barycentres, même ordre.
const BARYCENTRES: [&str; 5] = ["5", "6", "7", "8", "9"];
/// 1e-6 km³/s².
const TABLE_TOL_M3_S2: f64 = 1.0e3;

fn t(days: f64) -> f64 {
    T0_TDB_S + days * DAY_S
}

/// GM système de DE440 (m³/s²) lu dans le JSON brut de `bodies.json`.
fn de440_system_gm(horizons_id: &str) -> f64 {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/bodies/bodies.json");
    let json: Value =
        serde_json::from_str(&std::fs::read_to_string(path).expect("bodies.json")).expect("JSON");
    json["bodies"]
        .as_array()
        .expect("bodies")
        .iter()
        .find(|b| b["system_barycentre"] == true && b["horizons_id"] == horizons_id)
        .and_then(|b| b["gm_m3_per_s2"]["value"].as_f64())
        .expect("GM du barycentre")
}

fn region_at_event() -> (pandora_world::world::RegionBuild, NBodyRegion<Ias15>) {
    let build = product_region_build();
    let mut region = concrete_region(&build);
    region.advance_to(t(5.0)).expect("avance");
    region.exact_states_at(t(5.0)).expect("coupe exacte");
    (build, region)
}

/// `(GM du corps B, somme des GM du sous-système)` de chaque système vivant, dans l'ordre des rangs.
fn gms(region: &NBodyRegion<Ias15>) -> Vec<(f64, f64)> {
    let bodies = region.massive().state().bodies;
    region
        .subsystem_integrators()
        .iter()
        .map(|s| {
            (
                bodies[s.barycentre()].gm_m3_per_s2,
                s.gm().iter().sum::<f64>(),
            )
        })
        .collect()
}

#[test]
fn the_global_gm_of_each_barycentre_is_the_de440_system_gm() {
    let (_, region) = region_at_event();
    let all = gms(&region);
    assert_eq!(all.len(), 5);
    for ((gm_b, _), id) in all.iter().zip(BARYCENTRES) {
        assert_eq!(
            gm_b.to_bits(),
            de440_system_gm(id).to_bits(),
            "barycentre {id} : GM global"
        );
    }
}

#[test]
fn the_residual_of_each_system_matches_the_table() {
    let (_, region) = region_at_event();
    for (((gm_b, mu_s), want_km3), id) in gms(&region).iter().zip(DELTA_B_KM3_S2).zip(BARYCENTRES) {
        let got = gm_b - mu_s;
        assert!(
            (got - want_km3 * 1.0e9).abs() < TABLE_TOL_M3_S2,
            "barycentre {id} : δ_B = {} km³/s², attendu {want_km3}",
            got / 1.0e9
        );
    }
}

#[test]
fn an_event_on_a_member_keeps_the_residual_constant() {
    let (build, mut region) = region_at_event();
    let before = gms(&region)[0];
    let delta = before.0 - before.1;
    let io = build.bodies.iter().position(|b| b.id == IO).expect("Io");
    let gm_io = region.subsystem_integrators()[0].gm()[1];
    RegionPropagator::apply_massive(
        &mut region,
        t(5.0),
        &[MassiveEdit::SetGm {
            local: io,
            gm_m3_per_s2: 2.0 * gm_io,
        }],
    )
    .expect("événement sur Io");
    let (gm_b, mu_s) = gms(&region)[0];
    assert!(
        (mu_s - before.1 - gm_io).abs() < 1.0e3,
        "μ_S' = μ_S + GM d'Io : {mu_s}"
    );
    // `δ_B` constant : au plus l'arrondi des deux sommes (quelques ulp de 1,3e17 m³/s²).
    assert!(
        ((gm_b - mu_s) - delta).abs() < 1.0e2,
        "δ_B après l'événement : {} contre {delta}",
        gm_b - mu_s
    );
}

#[test]
fn the_dissolution_drops_the_residual_and_nothing_else() {
    let (_, mut region) = region_at_event();
    let before: f64 = region
        .massive()
        .state()
        .bodies
        .iter()
        .map(|b| b.gm_m3_per_s2)
        .sum();
    // Saturne : rang 1, δ_B = +122,48 km³/s².
    region.dissolve_systems(t(5.0), &[1]).expect("dissolution");
    let after: f64 = region
        .massive()
        .state()
        .bodies
        .iter()
        .map(|b| b.gm_m3_per_s2)
        .sum();
    let dropped = (before - after) / 1.0e9;
    assert!(
        (dropped - DELTA_B_KM3_S2[1]).abs() < 1.0e-3,
        "Σ GM baisse de {dropped} km³/s², attendu {}",
        DELTA_B_KM3_S2[1]
    );
}
