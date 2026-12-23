//! Lot 1b d'E1.2, CA-114 (a) côté `sim` : le J2 appliqué aux masses-tests (D113, lunes § 5.2), par le propagateur de
//! masses-tests (`TestMassPropagator`) sur l'anneau de polynômes d'un massif `Ias15`.
//!
//! | Test | Critère |
//! |---|---|
//! | `test_mass_nodal_precession_matches_the_secular_j2_formula` | `dΩ/dt = -(3/2) n J2 (R/a)² cos i`, masse-test sur orbite circulaire inclinée, 1 % |
//! | `test_mass_and_massive_paths_agree_with_the_same_j2` | une masse-test et un petit corps massif de même état, même J2 : positions à + 100 orbites |
//! | `without_a_field_the_test_mass_path_is_unchanged` | `None` : bit à bit |
//! | `a_test_mass_outside_the_ring_ignores_the_field` | au-delà de `1,25 R_app` : trajectoire identique à celle sans champ, bit à bit |
//! | `zonal_field_must_fit_the_massive_state` | validation d'indice à la construction et à `set_field` |

mod common;
mod p3_harness;

use std::sync::Arc;

use p3_harness::step_params;
use pandora_sim::det_math;
use pandora_sim::forces_zonal::{BLEND_RATIO, application_radius_m};
use pandora_sim::integrator::{Integrator, step_natural};
use pandora_sim::{
    BodyState, ForceKernel, ForceModel, Ias15, Ias15Config, IauPole, State, TestMassConfig,
    TestMassField, TestMassPropagator, TestMassSet, ZonalBody, ZonalBodySpec, ZonalField,
};

const MU: f64 = 3.986004355070227e14;
const R_REF: f64 = 6_378_136.6;
const J2: f64 = 1.08262539e-3;

fn field() -> Arc<ZonalField> {
    let pole = IauPole::new([0.0; 3], [90.0, 0.0, 0.0], vec![], vec![], vec![]).unwrap();
    let body = ZonalBody::new(ZonalBodySpec {
        index: 0,
        mu_alone_m3_per_s2: MU,
        folded_gm_m3_per_s2: 0.0,
        r_ref_m: R_REF,
        j2: J2,
        j4: 0.0,
        members: vec![],
        delta_j2: 0.0,
        delta_j4: 0.0,
        pole,
    })
    .unwrap();
    Arc::new(ZonalField::new(vec![body]).unwrap())
}

fn planet_alone() -> State {
    State {
        t_tdb_s: 0.0,
        bodies: vec![BodyState {
            position_m: [0.0; 3],
            velocity_m_per_s: [0.0; 3],
            gm_m3_per_s2: MU,
            radius_m: R_REF,
        }],
    }
}

fn node(r: [f64; 3], v: [f64; 3]) -> f64 {
    let h = [
        r[1] * v[2] - r[2] * v[1],
        r[2] * v[0] - r[0] * v[2],
        r[0] * v[1] - r[1] * v[0],
    ];
    det_math::atan2(h[0], -h[1])
}

fn leo(a: f64, inc: f64) -> ([f64; 3], [f64; 3]) {
    let v = (MU / a).sqrt();
    (
        [a, 0.0, 0.0],
        [0.0, v * det_math::cos(inc), v * det_math::sin(inc)],
    )
}

/// Propage `states` (masses-tests) jusqu'à `t_end` sur le massif `planet_alone` ; `zonal` : champ de la configuration.
fn run(
    zonal: Option<Arc<ZonalField>>,
    states: &[([f64; 3], [f64; 3])],
    t_end: f64,
) -> (Vec<[f64; 3]>, Vec<[f64; 3]>) {
    let state = planet_alone();
    let mut massive = Ias15::new(Ias15Config::default()).unwrap();
    massive
        .reset(
            &state,
            ForceModel {
                kernel: ForceKernel::Pairwise,
                solar_1pn: false,
            },
        )
        .unwrap();
    let mut config = TestMassConfig::new(
        vec![MU],
        vec![R_REF],
        None,
        false,
        step_params(0.0, pandora_sim::constants::DEFAULT_EPS),
    );
    config.zonal = zonal;
    let positions: Vec<_> = states.iter().map(|s| s.0).collect();
    let velocities: Vec<_> = states.iter().map(|s| s.1).collect();
    let set = TestMassSet::from_states(&positions, &velocities).unwrap();
    let mut prop = TestMassPropagator::new(set, config).unwrap();
    // Le massif seul est immobile : ses pas naturels sont longs ; l'anneau doit couvrir le bloc de `t_end`.
    let need = prop.coverage_needed_tdb_s(t_end);
    while massive.time_tdb_s() < need {
        step_natural(&mut massive).unwrap();
        prop.push_polynomial(massive.step_polynomial()).unwrap();
    }
    prop.propagate_exact_to(t_end).unwrap();
    let n = states.len();
    let (mut x, mut v) = (vec![[0.0; 3]; n], vec![[0.0; 3]; n]);
    prop.sample_state_into(t_end, &mut x, &mut v).unwrap();
    (x, v)
}

#[test]
fn test_mass_nodal_precession_matches_the_secular_j2_formula() {
    let (a, inc) = (7.0e6_f64, 60.0_f64.to_radians());
    let n = (MU / (a * a * a)).sqrt();
    let end = 100.0 * 2.0 * std::f64::consts::PI / n;
    let (r0, v0) = leo(a, inc);
    let (x, v) = run(Some(field()), &[(r0, v0)], end);
    let drift = node(x[0], v[0]) - node(r0, v0);
    let predicted = -1.5 * n * J2 * (R_REF / a) * (R_REF / a) * det_math::cos(inc) * end;
    let err = (drift / predicted - 1.0).abs();
    eprintln!(
        "CA-114 (a), sim : précession de la masse-test {drift:e} rad, formule {predicted:e}, écart relatif {err:e}"
    );
    assert!(err < 1.0e-2, "écart {err}");
    // Contrôle du banc : sans champ, le plan est conservé.
    let (x, v) = run(None, &[(r0, v0)], end);
    assert!((node(x[0], v[0]) - node(r0, v0)).abs() < 1.0e-6);
}

#[test]
fn test_mass_and_massive_paths_agree_with_the_same_j2() {
    let (a, inc) = (7.0e6_f64, 60.0_f64.to_radians());
    let n = (MU / (a * a * a)).sqrt();
    let end = 100.0 * 2.0 * std::f64::consts::PI / n;
    let (r0, v0) = leo(a, inc);
    let (x, _) = run(Some(field()), &[(r0, v0)], end);
    // Petit corps massif de même état (GM 1e-3 m³/s² : réaction sur la planète négligeable, 1e-17 relatif).
    let initial = State {
        t_tdb_s: 0.0,
        bodies: vec![
            planet_alone().bodies[0].clone(),
            BodyState {
                position_m: r0,
                velocity_m_per_s: v0,
                gm_m3_per_s2: 1.0e-3,
                radius_m: 0.0,
            },
        ],
    };
    let mut ias = Ias15::new(Ias15Config::default()).unwrap();
    ias.set_zonal(Some(field())).unwrap();
    ias.reset(
        &initial,
        ForceModel {
            kernel: ForceKernel::Pairwise,
            solar_1pn: false,
        },
    )
    .unwrap();
    ias.step_to(end).unwrap();
    let s = &ias.state().bodies[1];
    let d = (0..3)
        .map(|c| (s.position_m[c] - x[0][c]) * (s.position_m[c] - x[0][c]))
        .sum::<f64>()
        .sqrt();
    eprintln!("écart masse-test / massif à + 100 orbites : {d:e} m (rayon orbital {a:e} m)");
    assert!(d < 1.0, "écart {d} m");
}

#[test]
fn without_a_field_the_test_mass_path_is_unchanged() {
    let (r0, v0) = leo(7.0e6, 0.5);
    let end = 3.0e4;
    let none = run(None, &[(r0, v0)], end);
    // Champ vide : aucune accélération ajoutée, même bits.
    let empty = run(Some(Arc::new(ZonalField::default())), &[(r0, v0)], end);
    assert_eq!(none.0[0].map(f64::to_bits), empty.0[0].map(f64::to_bits));
}

#[test]
fn a_test_mass_outside_the_ring_ignores_the_field() {
    let r_app = application_radius_m(MU, J2, R_REF);
    let a = 1.4 * r_app;
    assert!(a > BLEND_RATIO * r_app);
    let (r0, v0) = leo(a, 0.7);
    let end = 2.0e6;
    let with = run(Some(field()), &[(r0, v0)], end);
    let without = run(None, &[(r0, v0)], end);
    assert_eq!(with.0[0].map(f64::to_bits), without.0[0].map(f64::to_bits));
    assert_eq!(with.1[0].map(f64::to_bits), without.1[0].map(f64::to_bits));
}

#[test]
fn zonal_field_must_fit_the_massive_state() {
    let pole = IauPole::new([0.0; 3], [90.0, 0.0, 0.0], vec![], vec![], vec![]).unwrap();
    let body = ZonalBody::new(ZonalBodySpec {
        index: 2,
        mu_alone_m3_per_s2: MU,
        folded_gm_m3_per_s2: 0.0,
        r_ref_m: R_REF,
        j2: J2,
        j4: 0.0,
        members: vec![],
        delta_j2: 0.0,
        delta_j4: 0.0,
        pole,
    })
    .unwrap();
    let z = Arc::new(ZonalField::new(vec![body]).unwrap());
    let mut config = TestMassConfig::new(
        vec![MU],
        vec![R_REF],
        None,
        false,
        step_params(0.0, pandora_sim::constants::DEFAULT_EPS),
    );
    config.zonal = Some(z.clone());
    assert!(TestMassPropagator::new(TestMassSet::empty(), config.clone()).is_err());
    config.zonal = None;
    let mut prop = TestMassPropagator::new(TestMassSet::empty(), config).unwrap();
    assert!(prop.set_zonal(Some(z)).is_err());
    assert!(prop.zonal().is_none());
    // Après un `set_field` vers 3 corps, l'indice 2 est admis.
    prop.set_field(TestMassField {
        gm_m3_per_s2: vec![MU, 1.0, 1.0],
        radius_m: vec![R_REF, 1.0, 1.0],
        primary: None,
        solar_1pn: false,
    })
    .unwrap();
}

/// Lot 1b, relevé de revue : `PbConfig` porte déjà le J2 des corps aplatis (`force_with_members`) ; poser `zonal` en même temps
/// le compterait deux fois. La combinaison est refusée (le cumul propre vient en 1c / 1d), chacune seule reste admise.
#[test]
fn zonal_together_with_a_pb_config_is_refused() {
    use pandora_sim::subsystem::PoleModel;
    use pandora_sim::testmass::{PbConfig, PbSystem};
    let pb = PbConfig {
        systems: vec![PbSystem {
            barycentre: 0,
            r_pb_m: 2.0e8,
            member_gm_m3_per_s2: vec![MU, 1.0e12],
            residual_gm_m3_per_s2: 0.0,
            mu_planet_alone_m3_per_s2: MU,
            r_ref_m: R_REF,
            j2: J2,
            j4: 0.0,
            pole: PoleModel::JUPITER.to_iau_pole(),
            member_orbits: vec![],
            d_floor_m: 0.0,
            folded_quadrupole_m5_per_s2: 0.0,
            r_far_m: 0.0,
        }],
        ..PbConfig::default()
    };
    let mut config = TestMassConfig::new(
        vec![MU, 1.0e12],
        vec![R_REF, 1.0],
        None,
        false,
        step_params(0.0, pandora_sim::constants::DEFAULT_EPS),
    );
    config.pb = Some(pb);
    assert!(TestMassPropagator::new(TestMassSet::empty(), config.clone()).is_ok());
    config.zonal = Some(field_for_two_bodies());
    let err = TestMassPropagator::new(TestMassSet::empty(), config).err();
    assert!(err.is_some_and(|e| e.to_string().contains("J2 compté deux fois")));
}

fn field_for_two_bodies() -> Arc<ZonalField> {
    field()
}
