//! Kepler à deux corps contre la solution analytique (validation.md, « Kepler à deux corps ») :
//! TOL-16 (e = 0, 1000 périodes), TOL-17 (e = 0,9, t = 10,37 P et 1000 P, départ au périastre et à l'apoastre),
//! TOL-18 (réversibilité e = 0,9, 10 périodes aller-retour).
//!
//! Configuration (celle des mesures appariées de validation.md) : a = 1 au, Soleil GM DE440 au repos à l'origine,
//! sonde massive de GM 1 (rapport de masses ~7e-21), plan Rz(0,7) Rx(0,3) Rz(0,4), 1PN désactivé, eps = 1e-9.
//! Deux comparaisons : l'état exact à l'instant d'intégration réel (les pas ne sont jamais raccourcis) contre
//! l'analytique à cet instant, et la sortie dense à l'instant cible contre l'analytique à la cible.

mod common;

use common::*;
use pandora_sim::constants::{AU_M, GM_SUN_M3_PER_S2};
use pandora_sim::{BodyState, Ias15, State};

const TOL_16_KEPLER_CIRCULAR: f64 = 1e-10;
const TOL_17_KEPLER_ECCENTRIC: f64 = 1e-8;
const TOL_18_REVERSIBILITY: f64 = 1e-10;
const PROBE_GM_M3_PER_S2: f64 = 1.0;

fn orbit(e: f64, mean_anomaly_at_epoch: f64) -> KeplerOrbit {
    KeplerOrbit {
        mu: GM_SUN_M3_PER_S2 + PROBE_GM_M3_PER_S2,
        a: AU_M,
        e,
        mean_anomaly_at_epoch,
        rotation: rotation(0.7, 0.3, 0.4),
    }
}

fn body(id: &str, gm: f64, position_m: [f64; 3], velocity_m_per_s: [f64; 3]) -> BodyState {
    BodyState {
        id: id.into(),
        name: id.into(),
        gm_m3_per_s2: gm,
        radius_m: 1.0,
        position_m,
        velocity_m_per_s,
    }
}

fn start_state(o: &KeplerOrbit, t0: f64) -> State {
    let (p, v) = o.state(0.0);
    State {
        t_tdb_s: t0,
        primary_index: 0,
        bodies: vec![
            body("sun", GM_SUN_M3_PER_S2, [0.0; 3], [0.0; 3]),
            body("probe", PROBE_GM_M3_PER_S2, p, v),
        ],
    }
}

fn relative(p: &[[f64; 3]]) -> [f64; 3] {
    [p[1][0] - p[0][0], p[1][1] - p[0][1], p[1][2] - p[0][2]]
}

fn relative_state(s: &State) -> [f64; 3] {
    let (a, b) = (&s.bodies[0], &s.bodies[1]);
    [0, 1, 2].map(|c| b.position_m[c] - a.position_m[c])
}

/// (erreur exacte, erreur dense) en unités de a, après avoir avancé par pas naturels au-delà de `target`.
fn errors_at(it: &mut Ias15, o: &KeplerOrbit, t0: f64, target: f64) -> (f64, f64) {
    let (dense, _) = dense_at(it, target, 2);
    let exact = it.state().expect("état");
    let reference_exact = o.state(exact.t_tdb_s - t0).0;
    let reference_dense = o.state(target - t0).0;
    (
        dist(relative_state(&exact), reference_exact) / o.a,
        dist(relative(&dense), reference_dense) / o.a,
    )
}

const T0: f64 = 820_497_600.0;

#[test]
fn tol_16_circular_1000_periods() {
    let o = orbit(0.0, 0.0);
    let target = T0 + 1000.0 * o.period_s();
    let mut it = started(&start_state(&o, T0), false);
    let (exact, dense) = errors_at(&mut it, &o, T0, target);
    let (p_end, _) = dense_at(&mut it, target, 2);
    let literal = dist(relative(&p_end), o.state(0.0).0) / o.a;
    println!(
        "TOL-16 e=0, 1000 P : exact {exact:.3e}, dense {dense:.3e}, |r(NP)-r(0)|/a {literal:.3e} (seuil {TOL_16_KEPLER_CIRCULAR:e}) ; {} pas",
        it.accepted_step_count().expect("pas")
    );
    assert!(
        exact <= TOL_16_KEPLER_CIRCULAR
            && dense <= TOL_16_KEPLER_CIRCULAR
            && literal <= TOL_16_KEPLER_CIRCULAR
    );
}

fn tol_17(mean_anomaly: f64, label: &str) {
    let o = orbit(0.9, mean_anomaly);
    let mut it = started(&start_state(&o, T0), false);
    let (mid_exact, mid_dense) = errors_at(&mut it, &o, T0, T0 + 10.37 * o.period_s());
    let (end_exact, end_dense) = errors_at(&mut it, &o, T0, T0 + 1000.0 * o.period_s());
    let worst = mid_exact.max(mid_dense).max(end_exact).max(end_dense);
    println!(
        "TOL-17 e=0,9 {label} : 10,37 P exact {mid_exact:.3e} dense {mid_dense:.3e} ; 1000 P exact {end_exact:.3e} dense {end_dense:.3e} (seuil {TOL_17_KEPLER_ECCENTRIC:e}) ; {} pas",
        it.accepted_step_count().expect("pas")
    );
    assert!(
        worst <= TOL_17_KEPLER_ECCENTRIC,
        "TOL-17 {label} : {worst:e}"
    );
}

#[test]
fn tol_17_eccentric_from_periapsis() {
    tol_17(0.0, "périastre");
}

#[test]
fn tol_17_eccentric_from_apoapsis() {
    tol_17(std::f64::consts::PI, "apoastre");
}

#[test]
fn tol_17_after_step_to_the_exact_time() {
    // `step_to` (dernier pas raccourci) : position à 10,37 P exactement contre l'analytique.
    let o = orbit(0.9, 0.0);
    let target = T0 + 10.37 * o.period_s();
    let mut it = started(&start_state(&o, T0), false);
    it.step_to(target).expect("step_to");
    let s = it.state().expect("état");
    assert_eq!(s.t_tdb_s, target);
    let err = dist(relative_state(&s), o.state(target - T0).0) / o.a;
    println!("TOL-17 via step_to, 10,37 P : {err:.3e} (seuil {TOL_17_KEPLER_ECCENTRIC:e})");
    assert!(err <= TOL_17_KEPLER_ECCENTRIC);
}

#[test]
fn tol_18_reversibility_10_periods() {
    let o = orbit(0.9, 0.0);
    let mut forward = started(&start_state(&o, T0), false);
    forward
        .advance_past(T0 + 10.0 * o.period_s())
        .expect("avance");
    // État de retournement = état EXACT à l'instant d'intégration réel ; le retour dure autant.
    let turn = forward.state().expect("état");
    let duration = turn.t_tdb_s - T0;
    let mut reversed = turn.clone();
    for b in &mut reversed.bodies {
        b.velocity_m_per_s = b.velocity_m_per_s.map(|v| -v);
    }
    let mut back = started(&reversed, false);
    let t_back = turn.t_tdb_s + duration;
    let (dense, _) = dense_at(&mut back, t_back, 2);
    let err = dist(relative(&dense), o.state(0.0).0) / o.a;
    println!(
        "TOL-18 e=0,9 aller-retour 10 P : |r - r0|/a {err:.3e} (seuil {TOL_18_REVERSIBILITY:e}) ; {} + {} pas",
        forward.accepted_step_count().expect("pas"),
        back.accepted_step_count().expect("pas")
    );
    assert!(err <= TOL_18_REVERSIBILITY);
}

#[test]
fn step_counts_per_orbit_match_validation_md() {
    // validation.md : ~36 pas par orbite circulaire et ~97 pour e = 0,9 à ε = 1e-9 (REBOUND, ± 25 %).
    for (e, expected) in [(0.0, 36.0), (0.9, 97.0)] {
        let o = orbit(e, 0.0);
        let mut it = started(&start_state(&o, T0), false);
        it.advance_past(T0 + 2.0 * o.period_s()).expect("avance");
        let n0 = it.accepted_step_count().expect("pas");
        it.advance_past(T0 + 22.0 * o.period_s()).expect("avance");
        let per_orbit = (it.accepted_step_count().expect("pas") - n0) as f64 / 20.0;
        println!("pas par orbite e={e} : {per_orbit:.2} (attendu ~{expected})");
        assert!(per_orbit > 0.75 * expected && per_orbit < 1.25 * expected);
    }
}
