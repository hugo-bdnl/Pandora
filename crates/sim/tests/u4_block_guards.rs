//! Revue U4, point 1 (côté `sim`) : un `dt_max` lu d'un fichier ne doit jamais faire boucler la propagation par blocs.
//!
//! | Test | Critère |
//! |---|---|
//! | `only_the_values_the_product_writes_are_dt_max_values` | `is_test_mass_dt_max_s` : vrai pour `32 j / 2^k`, `0 <= k <= 15`, faux pour tout le reste (nul, négatif, non fini, 1e-290, 1 s, 24 j, 64 j, `32 j / 2^16`) |
//! | `test_mass_dt_max_s_only_returns_accepted_values` | tout `dt_max` que le produit calcule (systèmes liés de périodes variées) est accepté par le contrôle |
//! | `a_dt_max_absorbed_by_rounding_is_an_error_not_a_loop` | `dt_max` = 1e-290 devant un état commun de 1e9 s : `advance_validated_to` rend `Invalid` au lieu de tourner sans fin |

use pandora_sim::codec::StateCodec;
use pandora_sim::constants::{DAY_S, TEST_MASS_DT_MAX_S};
use pandora_sim::{
    BodyState, SimError, StepParams, TestMassConfig, TestMassPropagator, TestMassSet,
    TestMassSnapshot, is_test_mass_dt_max_s, test_mass_dt_max_s,
};

#[test]
fn only_the_values_the_product_writes_are_dt_max_values() {
    for k in 0..=15 {
        let value = TEST_MASS_DT_MAX_S / f64::from(1_u32 << k);
        assert!(is_test_mass_dt_max_s(value), "32 j / 2^{k}");
    }
    for value in [
        0.0,
        -0.0,
        -TEST_MASS_DT_MAX_S,
        f64::NAN,
        f64::INFINITY,
        1.0e-290,
        1.0,
        24.0 * DAY_S,
        64.0 * DAY_S,
        TEST_MASS_DT_MAX_S / 65_536.0,
        TEST_MASS_DT_MAX_S * (1.0 + f64::EPSILON),
        TEST_MASS_DT_MAX_S / 3.0,
    ] {
        assert!(!is_test_mass_dt_max_s(value), "{value}");
    }
}

fn body(gm: f64, position: [f64; 3], velocity: [f64; 3]) -> BodyState {
    BodyState {
        gm_m3_per_s2: gm,
        radius_m: 0.0,
        position_m: position,
        velocity_m_per_s: velocity,
    }
}

#[test]
fn test_mass_dt_max_s_only_returns_accepted_values() {
    let gm_sun = 1.327_124_400_41e20;
    let gm_earth = 3.986_004_355_07e14;
    let (au, v_earth) = (1.495_978_707e11, 29_784.0);
    for (earth_gm, moon_gm, moon_a) in [
        (gm_earth, 4.9e12, 3.844e8),
        (gm_earth * 80.0, 4.9e12 * 80.0, 3.0e7),
        (gm_earth, 1.0e6, 6.6e6),
    ] {
        let bodies = vec![
            body(gm_sun, [0.0; 3], [0.0; 3]),
            body(earth_gm, [au, 0.0, 0.0], [0.0, v_earth, 0.0]),
            body(
                moon_gm,
                [au + moon_a, 0.0, 0.0],
                [0.0, v_earth + (earth_gm / moon_a).sqrt(), 0.0],
            ),
        ];
        let dt = test_mass_dt_max_s(&bodies, Some(0));
        assert!(is_test_mass_dt_max_s(dt), "dt_max {dt} s");
    }
}

fn params(dt_max_s: f64) -> StepParams {
    StepParams {
        dt_max_massive_s: 3.15e7,
        dt_max_test_mass_s: dt_max_s,
        epsilon: 1.0e-9,
        safety_factor: 0.25,
        corrector_threshold: 1.0e-16,
        corrector_max_iterations: 12,
        level_max: 31,
        limiter_eta: 0.5,
        grid_origin_tdb_s: 0.0,
    }
}

#[test]
fn a_dt_max_absorbed_by_rounding_is_an_error_not_a_loop() {
    let config = TestMassConfig::new(vec![1.327e20], vec![0.0], Some(0), false, params(1.0e-290));
    let mut p = TestMassPropagator::new(TestMassSet::empty(), config).expect("propagateur");
    // État commun à 1e9 s : octets 8 à 16 du snapshot (`grid_origin`, `t_common_rel`, `dt_max`, `epsilon`).
    let mut bytes = p.snapshot().to_bytes();
    bytes[8..16].copy_from_slice(&1.0e9_f64.to_le_bytes());
    p.restore(&TestMassSnapshot::from_bytes(&bytes).expect("snapshot"));
    match p.advance_validated_to(2.0e9) {
        Err(SimError::Invalid(why)) => println!("refus : {why}"),
        other => panic!("refus attendu : {other:?}"),
    }
}
