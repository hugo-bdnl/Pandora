//! Lot P5b, côté `sim` : changement du champ massif des masses-tests (evenements-corps-massifs.md § 6, § 7, § 8 E2).
//!
//! | Test | Critère |
//! |---|---|
//! | `without_a_primary_the_encounter_limiter_acts_on_every_massive_body` | E2, T13 : compteur de sous-pas (le plus court sous-pas chute avec le limiteur) |
//! | `rebuild_for_field_renews_the_particles_and_replaces_every_table` | § 2 étape 5, § 7 : particules neuves, `x` et `v` bit à bit, tables remplacées |
//! | `rebuild_for_field_refuses_an_unanchored_grid_and_a_bad_field` | refus sans effet |

mod common;
mod p3_harness;

use p3_harness::step_params;
use pandora_sim::constants::{AU_M, DAY_S, ENCOUNTER_ETA, GM_SUN_M3_PER_S2};
use pandora_sim::integrator::{Integrator, step_natural};
use pandora_sim::{
    BodyState, ForceKernel, ForceModel, Ias15, Ias15Config, State, TestMassConfig, TestMassField,
    TestMassPropagator, TestMassSet,
};

const GM_JUPITER: f64 = 1.266_865_34e17;

/// Deux corps massifs (étoile + géante), sans primaire.
fn two_bodies() -> State {
    let a = 5.2 * AU_M;
    let v = ((GM_SUN_M3_PER_S2 + GM_JUPITER) / a).sqrt();
    let body = |gm: f64, x: f64, vy: f64, r: f64| BodyState {
        position_m: [x, 0.0, 0.0],
        velocity_m_per_s: [0.0, vy, 0.0],
        gm_m3_per_s2: gm,
        radius_m: r,
    };
    State {
        t_tdb_s: 0.0,
        bodies: vec![
            body(GM_SUN_M3_PER_S2, 0.0, 0.0, 7.0e8),
            body(GM_JUPITER, a, v, 7.0e7),
        ],
    }
}

/// Production jusqu'à `end` ; rend (propagateur, plus petit sous-pas).
fn run(eta: f64, primary: Option<usize>, end: f64) -> (TestMassPropagator, f64) {
    let state = two_bodies();
    let mut massive = Ias15::new(Ias15Config {
        eps: 1e-9,
        threads: 1,
        ..Ias15Config::default()
    })
    .unwrap();
    massive
        .reset(
            &state,
            ForceModel {
                kernel: ForceKernel::Pairwise,
                solar_1pn: false,
            },
        )
        .unwrap();
    let mut params = step_params(0.0, 1e-9);
    params.limiter_eta = eta;
    let config = TestMassConfig::new(
        state.bodies.iter().map(|b| b.gm_m3_per_s2).collect(),
        state.bodies.iter().map(|b| b.radius_m).collect(),
        primary,
        false,
        params,
    );
    // Une masse-test liée à la géante (périastre ~2,7e9 m, e ~ 0,5) : rencontres répétées.
    let a = 5.2 * AU_M;
    let v = ((GM_SUN_M3_PER_S2 + GM_JUPITER) / a).sqrt();
    let set = TestMassSet::from_states(&[[a, -0.05 * AU_M, 0.0]], &[[3000.0, v, 0.0]]).unwrap();
    let mut prop = TestMassPropagator::new(set, config).unwrap();
    while massive.time_tdb_s() < end + 40.0 * DAY_S {
        step_natural(&mut massive).unwrap();
        prop.push_polynomial(massive.step_polynomial()).unwrap();
    }
    prop.advance_validated_to(end).unwrap();
    let min = prop.stats().min_substep_s;
    (prop, min)
}

#[test]
fn without_a_primary_the_encounter_limiter_acts_on_every_massive_body() {
    let end = 256.0 * DAY_S;
    let (_, with_limiter) = run(1.0e-3, None, end);
    let (_, without_limiter) = run(1.0e9, None, end);
    assert!(
        with_limiter < 0.5 * without_limiter,
        "limiteur actif : {with_limiter} s contre {without_limiter} s"
    );
}

#[test]
fn rebuild_for_field_renews_the_particles_and_replaces_every_table() {
    let (mut prop, _) = run(ENCOUNTER_ETA, Some(0), 64.0 * DAY_S);
    let t_e = prop.validated_time_tdb_s();
    let (x, v) = prop.validated_state(0);
    prop.reanchor(t_e).unwrap();
    let field = TestMassField {
        gm_m3_per_s2: vec![2.0 * GM_SUN_M3_PER_S2],
        radius_m: vec![7.0e8],
        primary: None,
        solar_1pn: false,
    };
    assert!(!prop.has_field(&field));
    prop.rebuild_for_field(field.clone(), 8.0 * DAY_S).unwrap();
    assert!(prop.has_field(&field));
    assert_eq!(prop.config().params.dt_max_test_mass_s, 8.0 * DAY_S);
    assert_eq!(prop.config().params.grid_origin_tdb_s, t_e);
    assert_eq!(prop.ring().bodies(), 1);
    assert!(prop.ring().is_empty());
    let (x2, v2) = prop.validated_state(0);
    assert_eq!(
        (x.map(f64::to_bits), v.map(f64::to_bits)),
        (x2.map(f64::to_bits), v2.map(f64::to_bits))
    );
    // Particule neuve : égale à `ParticleState::new(x, v)`, donc pas suggéré, prédicteur et résidus remis à zéro.
    let renewed = prop.particle_state(0);
    assert_eq!(*renewed, pandora_sim::testmass::ParticleState::new(x, v));
}

#[test]
fn rebuild_for_field_refuses_an_unanchored_grid_and_a_bad_field() {
    let (mut prop, _) = run(ENCOUNTER_ETA, Some(0), 64.0 * DAY_S);
    let good = prop.config().field();
    // Grille non ré-ancrée (temps commun > 0).
    assert!(prop.rebuild_for_field(good.clone(), 8.0 * DAY_S).is_err());
    let t_e = prop.validated_time_tdb_s();
    prop.reanchor(t_e).unwrap();
    let before = prop.config().field();
    for bad in [
        TestMassField {
            gm_m3_per_s2: vec![f64::NAN, 1.0],
            ..good.clone()
        },
        TestMassField {
            primary: Some(5),
            ..good.clone()
        },
        TestMassField {
            primary: None,
            solar_1pn: true,
            ..good.clone()
        },
    ] {
        assert!(prop.rebuild_for_field(bad, 8.0 * DAY_S).is_err());
        assert!(prop.has_field(&before));
    }
    assert!(prop.rebuild_for_field(good.clone(), 0.0).is_err());
    assert!(prop.rebuild_for_field(good, f64::NAN).is_err());
}
