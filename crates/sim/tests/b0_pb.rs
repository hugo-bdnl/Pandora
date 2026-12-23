//! Banc B0 (lot 0d), règle P-B des masses-tests (ADR-0029 § 5) : sans système ou loin des systèmes, les bits
//! d'E1.1 ; sous `R_PB`, la somme sur les membres est celle d'un bloc (mêmes corps, même ordre) ; le zonal agit ;
//! résultat indépendant du nombre de fragments (D4).

use pandora_sim::StepPolynomial;
use pandora_sim::constants::{
    CORRECTOR_MAX_ITERATIONS, CORRECTOR_THRESHOLD, DAY_S, ENCOUNTER_ETA, JULIAN_YEAR_S,
    STEP_SAFETY_FACTOR, TEST_MASS_DT_MAX_S, TEST_MASS_LEVEL_MAX,
};
use pandora_sim::integrator::StepParams;
use pandora_sim::subsystem::PoleModel;
use pandora_sim::testmass::{PbConfig, PbSystem};
use pandora_sim::{TestMassConfig, TestMassPropagator, TestMassSet};

const AU: f64 = 149_597_870_700.0;
const MU_SUN: f64 = 1.3271244004127947e20;
const MU_PLANET: f64 = 1.266865319003704e17;
const MU_MOON: f64 = 5.96e12;
const J2: f64 = 1.46965063e-2;
const SPAN_S: f64 = 3.0 * TEST_MASS_DT_MAX_S;

fn params() -> StepParams {
    StepParams {
        dt_max_massive_s: JULIAN_YEAR_S,
        dt_max_test_mass_s: TEST_MASS_DT_MAX_S,
        epsilon: 1e-9,
        safety_factor: STEP_SAFETY_FACTOR,
        corrector_threshold: CORRECTOR_THRESHOLD,
        corrector_max_iterations: CORRECTOR_MAX_ITERATIONS,
        level_max: TEST_MASS_LEVEL_MAX,
        limiter_eta: ENCOUNTER_ETA,
        grid_origin_tdb_s: 0.0,
    }
}

/// Polynôme statique (accélérations et coefficients nuls) de corps aux positions `positions`.
fn static_poly(positions: &[[f64; 3]]) -> StepPolynomial {
    let mut p = StepPolynomial::zeroed(3 * positions.len());
    p.t0_tdb_s = 0.0;
    p.dt_s = 2.0 * SPAN_S;
    p.t1_tdb_s = 2.0 * SPAN_S;
    for (j, x) in positions.iter().enumerate() {
        p.position_m[3 * j..3 * j + 3].copy_from_slice(x);
    }
    p
}

/// Positions des membres (planète effective et lune) relatives au barycentre B.
const RHO: [[f64; 3]; 2] = [[-1.0e5, 2.0e4, 0.0], [4.2e8, 0.0, 1.0e6]];
const B: [f64; 3] = [5.2 * AU, 0.0, 0.0];

fn system(j2: f64) -> PbSystem {
    PbSystem {
        barycentre: 1,
        r_pb_m: 0.5 * AU,
        member_gm_m3_per_s2: vec![MU_PLANET, MU_MOON],
        residual_gm_m3_per_s2: 0.0,
        mu_planet_alone_m3_per_s2: MU_PLANET,
        r_ref_m: 71_492_000.0,
        j2,
        j4: 0.0,
        pole: PoleModel::JUPITER.to_iau_pole(),
        member_orbits: Vec::new(),
        d_floor_m: 0.0,
        folded_quadrupole_m5_per_s2: 0.0,
        r_far_m: 0.0,
    }
}

/// Masses-tests : trois près de B (sous `R_PB`), deux loin (plus de `R_PB`), vitesses relatives faibles.
fn particles() -> (Vec<[f64; 3]>, Vec<[f64; 3]>) {
    let near = [
        [B[0] + 0.30 * AU, 0.0, 0.0],
        [B[0], 0.25 * AU, 1.0e9],
        [B[0] - 0.2 * AU, -0.2 * AU, 0.0],
    ];
    let far = [[B[0] + 1.5 * AU, 0.0, 0.0], [B[0], -1.2 * AU, 0.0]];
    // Couronne du raccord : `R_PB` = 0,5 au, `R_out` = 0,625 au.
    let ring = [[B[0] + 0.56 * AU, 0.0, 5.0e8]];
    let xs: Vec<[f64; 3]> = near.iter().chain(&far).chain(&ring).copied().collect();
    let vs = (0..xs.len())
        .map(|k| [10.0 * k as f64, 100.0, -50.0 + k as f64])
        .collect();
    (xs, vs)
}

/// Propagateur P-B : global `[Soleil, B]`, anneau annexe des membres.
fn pb_propagator(j2: f64, with_pb: bool, shards: usize) -> TestMassPropagator {
    pb_propagator_members(j2, with_pb, shards, &RHO)
}

/// Comme [`pb_propagator`], avec les positions `rho` des membres dans l'anneau annexe.
fn pb_propagator_members(
    j2: f64,
    with_pb: bool,
    shards: usize,
    rho: &[[f64; 3]],
) -> TestMassPropagator {
    let mut cfg = TestMassConfig::new(
        vec![MU_SUN, MU_PLANET + MU_MOON],
        vec![6.957e8, 6.9911e7],
        Some(0),
        false,
        params(),
    );
    cfg.shards = shards;
    if with_pb {
        cfg.pb = Some(PbConfig {
            systems: vec![system(j2)],
            ..PbConfig::default()
        });
    }
    let (xs, vs) = particles();
    let mut prop =
        TestMassPropagator::new(TestMassSet::from_states(&xs, &vs).unwrap(), cfg).unwrap();
    prop.push_polynomial(&static_poly(&[[0.0; 3], B])).unwrap();
    if with_pb {
        prop.push_member_polynomial(0, &static_poly(rho)).unwrap();
    }
    prop
}

/// Propagateur « bloc » : les membres sont des corps du global `[Soleil, planète, lune]`.
fn block_propagator() -> TestMassPropagator {
    let abs: Vec<[f64; 3]> = RHO
        .iter()
        .map(|r| [B[0] + r[0], B[1] + r[1], B[2] + r[2]])
        .collect();
    let cfg = TestMassConfig::new(
        vec![MU_SUN, MU_PLANET, MU_MOON],
        vec![6.957e8, 6.9911e7, 1.8e6],
        Some(0),
        false,
        params(),
    );
    let (xs, vs) = particles();
    let mut prop =
        TestMassPropagator::new(TestMassSet::from_states(&xs, &vs).unwrap(), cfg).unwrap();
    prop.push_polynomial(&static_poly(&[[0.0; 3], abs[0], abs[1]]))
        .unwrap();
    prop
}

fn run(mut prop: TestMassPropagator) -> Vec<[f64; 3]> {
    prop.advance_validated_to(SPAN_S).unwrap();
    (0..prop.len()).map(|i| prop.validated_state(i).0).collect()
}

fn bits(p: &[[f64; 3]]) -> Vec<u64> {
    p.iter().flatten().map(|v| v.to_bits()).collect()
}

#[test]
fn far_particles_follow_e1_1_bit_for_bit_whatever_the_p_b_configuration() {
    let with = run(pb_propagator(J2, true, 1));
    // Sans P-B (E1.1) : le barycentre voit seul ; les deux dernières particules ne voient jamais les membres.
    let without = run(pb_propagator(J2, false, 1));
    assert_eq!(bits(&with[3..5]), bits(&without[3..5]));
    // La couronne du raccord ressent déjà les membres (poids intermédiaire).
    assert_ne!(bits(&with[5..]), bits(&without[5..]));
    // Les particules proches, elles, voient les membres : leur trajectoire diffère.
    assert_ne!(bits(&with[..3]), bits(&without[..3]));
}

#[test]
fn members_under_r_pb_sum_like_a_block_with_the_same_bodies() {
    // J2 = 0 : la seule différence avec le bloc serait le barycentre ; ici le bloc a les mêmes corps dans le même ordre
    // (Soleil, planète, lune) : les bits sont ceux du bloc pour les particules sous R_PB.
    let pb = run(pb_propagator(0.0, true, 1));
    let block = run(block_propagator());
    assert_eq!(bits(&pb[..3]), bits(&block[..3]));
}

#[test]
fn the_planet_zonal_term_acts_under_r_pb_and_scales_with_j2() {
    let none = run(pb_propagator(0.0, true, 1));
    let one = run(pb_propagator(J2, true, 1));
    let two = run(pb_propagator(2.0 * J2, true, 1));
    let dev = |a: &[[f64; 3]], b: &[[f64; 3]]| {
        let d = [a[0][0] - b[0][0], a[0][1] - b[0][1], a[0][2] - b[0][2]];
        (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
    };
    let (d1, d2) = (dev(&one, &none), dev(&two, &none));
    assert!(d1 > 0.0, "le zonal n'agit pas");
    assert!((d2 / d1 - 2.0).abs() < 0.05, "{d1} {d2}");
    // Une particule hors de R_PB ne ressent jamais le zonal.
    assert_eq!(bits(&one[3..5]), bits(&none[3..5]));
    const { assert!(SPAN_S / DAY_S > 90.0) };
}

#[test]
fn the_p_b_result_does_not_depend_on_the_shard_count() {
    let reference = bits(&run(pb_propagator(J2, true, 1)));
    for shards in [2, 3, 6] {
        assert_eq!(
            bits(&run(pb_propagator(J2, true, shards))),
            reference,
            "{shards}"
        );
    }
}

#[test]
fn a_p_b_configuration_with_a_bad_barycentre_index_is_refused() {
    let mut cfg = TestMassConfig::new(
        vec![MU_SUN, MU_PLANET],
        vec![0.0, 0.0],
        Some(0),
        false,
        params(),
    );
    let mut bad = system(J2);
    bad.barycentre = 7;
    cfg.pb = Some(PbConfig {
        systems: vec![bad],
        ..PbConfig::default()
    });
    assert!(TestMassPropagator::new(TestMassSet::empty(), cfg).is_err());
}

/// Positions des membres modifiés (la lune ailleurs) : un autre résultat que `RHO`.
const RHO_MOVED: [[f64; 3]; 2] = [[-1.0e5, 2.0e4, 0.0], [-3.0e8, 2.0e8, 1.0e6]];

#[test]
fn restore_to_an_earlier_instant_drops_the_member_rings_so_modified_members_are_read() {
    let mut prop = pb_propagator(J2, true, 1);
    let snapshot = prop.snapshot();
    prop.advance_validated_to(SPAN_S).unwrap();
    prop.restore(&snapshot);
    // Reprise à l'instant antérieur : les deux côtés repoussent des polynômes qui commencent au début de l'anneau.
    prop.push_polynomial(&static_poly(&[[0.0; 3], B])).unwrap();
    prop.push_member_polynomial(0, &static_poly(&RHO_MOVED))
        .expect("l'anneau annexe doit être vidé par restore");
    prop.advance_validated_to(SPAN_S).unwrap();
    let after: Vec<[f64; 3]> = (0..prop.len()).map(|i| prop.validated_state(i).0).collect();
    let fresh = run(pb_propagator_members(J2, true, 1, &RHO_MOVED));
    assert_eq!(bits(&after), bits(&fresh));
    assert_ne!(bits(&after), bits(&run(pb_propagator(J2, true, 1))));
}

#[test]
fn truncating_the_ring_drops_the_member_rings_from_the_same_instant() {
    let mut prop = pb_propagator(J2, true, 1);
    assert_eq!(prop.member_ring_end_tdb_s(0), Some(2.0 * SPAN_S));
    prop.truncate_ring_from(0.0);
    assert_eq!(prop.member_ring_end_tdb_s(0), None);
    prop.push_member_polynomial(0, &static_poly(&RHO_MOVED))
        .expect("l'anneau annexe tronqué accepte un pas qui commence à l'instant de coupe");
}

#[test]
fn set_field_refuses_a_field_the_p_b_rule_no_longer_fits_and_changes_nothing() {
    let mut prop = pb_propagator(J2, true, 1);
    // Un retrait : le barycentre 1 n'existe plus dans un champ à un seul corps.
    let field = pandora_sim::testmass::TestMassField {
        gm_m3_per_s2: vec![MU_SUN],
        radius_m: vec![6.957e8],
        primary: Some(0),
        solar_1pn: false,
    };
    assert!(prop.set_field(field).is_err());
    assert_eq!(prop.config().gm_m3_per_s2.len(), 2);
    assert_eq!(prop.ring().len(), 1);
    // Un champ de même taille reste accepté.
    assert!(prop.set_field(prop.config().field()).is_ok());
}

#[test]
fn a_member_entry_shared_from_a_subsystem_ring_is_read_like_a_copy_and_not_duplicated() {
    use pandora_sim::testmass::PolynomialRing;
    use std::sync::Arc;
    // Anneau d'un sous-système : une entrée (les coquilles du côté sous-système ne sont jamais lues).
    let mut sub = PolynomialRing::new(2);
    sub.push(&static_poly(&RHO_MOVED), vec![[0.0; 3]; 2])
        .unwrap();
    let entry = sub.shared_entry(0).expect("entrée").clone();
    let mut shared = pb_propagator_members(J2, true, 1, &RHO);
    shared.truncate_ring_from(0.0);
    shared
        .push_polynomial(&static_poly(&[[0.0; 3], B]))
        .unwrap();
    shared.push_member_entry(0, &entry).unwrap();
    // Même entrée, pas une copie : le propagateur et l'anneau du sous-système la partagent.
    assert!(Arc::ptr_eq(
        shared.ring().attached(0).unwrap().shared_entry(0).unwrap(),
        &entry
    ));
    // Même résultat qu'avec la copie du polynôme (bits).
    let mut copied = pb_propagator_members(J2, true, 1, &RHO);
    copied.truncate_ring_from(0.0);
    copied
        .push_polynomial(&static_poly(&[[0.0; 3], B]))
        .unwrap();
    copied
        .push_member_polynomial(0, &static_poly(&RHO_MOVED))
        .unwrap();
    let a = run(shared);
    let b = run(copied);
    assert_eq!(bits(&a), bits(&b));
}
